//! The queue's SQLite file. A request is one row holding its JSON, with the columns the queue is
//! searched by. Every change goes through `update`, so two writers never lose each other's.

use super::{Request, State};
use crate::error::{AppError, Result};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

pub struct Store {
    db: Mutex<Connection>,
}

fn broken(e: impl std::fmt::Display) -> AppError {
    AppError::new("requests", format!("The saved requests failed: {e}"))
}

pub fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn read(data: &str) -> Result<Request> {
    serde_json::from_str(data).map_err(broken)
}

impl Store {
    /// Opens the file, and puts a request that was running when the app closed back in line.
    pub fn open(path: &Path) -> Result<Store> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let db = Connection::open(path).map_err(broken)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS requests (id INTEGER PRIMARY KEY AUTOINCREMENT, \
             vault TEXT NOT NULL, state TEXT NOT NULL, queued INTEGER NOT NULL, data TEXT NOT NULL); \
             CREATE TABLE IF NOT EXISTS reviews (request INTEGER PRIMARY KEY, data TEXT NOT NULL); \
             CREATE TABLE IF NOT EXISTS read_parts (request INTEGER NOT NULL, part TEXT NOT NULL, \
             data TEXT NOT NULL, PRIMARY KEY (request, part));",
        )
        .map_err(broken)?;
        let store = Store { db: Mutex::new(db) };
        for id in store.ids_in(State::Running)? {
            store.update(id, |r| {
                r.state = State::Waiting;
                Ok(())
            })?;
        }
        Ok(store)
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.db.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn ids_in(&self, state: State) -> Result<Vec<i64>> {
        let db = self.lock();
        let mut statement = db
            .prepare("SELECT id FROM requests WHERE state = ?1")
            .map_err(broken)?;
        let rows = statement
            .query_map([state.name()], |r| r.get(0))
            .map_err(broken)?;
        rows.collect::<rusqlite::Result<_>>().map_err(broken)
    }

    /// Saves a new request and gives it its id.
    pub fn insert(&self, mut request: Request) -> Result<Request> {
        let mut db = self.lock();
        let tx = db.transaction().map_err(broken)?;
        tx.execute(
            "INSERT INTO requests (vault, state, queued, data) VALUES (?1, ?2, \
             (SELECT COALESCE(MAX(queued), 0) + 1 FROM requests), '')",
            params![request.vault, request.state.name()],
        )
        .map_err(broken)?;
        request.id = tx.last_insert_rowid();
        let data = serde_json::to_string(&request).map_err(broken)?;
        tx.execute(
            "UPDATE requests SET data = ?2 WHERE id = ?1",
            params![request.id, data],
        )
        .map_err(broken)?;
        tx.commit().map_err(broken)?;
        Ok(request)
    }

    pub fn get(&self, id: i64) -> Result<Request> {
        let data: Option<String> = self
            .lock()
            .query_row("SELECT data FROM requests WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()
            .map_err(broken)?;
        read(&data.ok_or_else(|| AppError::not_found("That request no longer exists."))?)
    }

    /// Changes one request. Nothing is saved when `change` fails. A request that becomes waiting
    /// joins the end of the line.
    pub fn update<T>(
        &self,
        id: i64,
        change: impl FnOnce(&mut Request) -> Result<T>,
    ) -> Result<(Request, T)> {
        let db = self.lock();
        let data: Option<String> = db
            .query_row("SELECT data FROM requests WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()
            .map_err(broken)?;
        let mut request =
            read(&data.ok_or_else(|| AppError::not_found("That request no longer exists."))?)?;
        let before = request.state;
        let out = change(&mut request)?;
        request.updated = now();
        let data = serde_json::to_string(&request).map_err(broken)?;
        // An interrupted request keeps its place.
        let rejoins =
            request.state == State::Waiting && !matches!(before, State::Waiting | State::Running);
        db.execute(
            "UPDATE requests SET state = ?2, data = ?3, queued = CASE WHEN ?4 THEN \
             (SELECT COALESCE(MAX(queued), 0) + 1 FROM requests) ELSE queued END WHERE id = ?1",
            params![id, request.state.name(), data, rejoins],
        )
        .map_err(broken)?;
        Ok((request, out))
    }

    fn many(&self, sql: &str, params: impl rusqlite::Params) -> Result<Vec<Request>> {
        let db = self.lock();
        let mut statement = db.prepare(sql).map_err(broken)?;
        let rows = statement
            .query_map(params, |r| r.get::<_, String>(0))
            .map_err(broken)?;
        rows.map(|data| read(&data.map_err(broken)?)).collect()
    }

    /// Gives the requests asked in one folder to another, when the second brain moves. Returns
    /// their ids.
    pub fn move_requests(&self, from: &str, to: &str) -> Result<Vec<i64>> {
        let requests = self.many(
            "SELECT data FROM requests WHERE vault = ?1 COLLATE NOCASE",
            params![from],
        )?;
        let ids: Vec<i64> = requests.iter().map(|r| r.id).collect();
        self.place(requests, to)?;
        Ok(ids)
    }

    /// Puts just these requests into a folder; takes back `move_requests`.
    pub fn place_requests(&self, ids: &[i64], folder: &str) -> Result<()> {
        let requests = ids.iter().map(|id| self.get(*id)).collect::<Result<_>>()?;
        self.place(requests, folder)
    }

    fn place(&self, requests: Vec<Request>, folder: &str) -> Result<()> {
        let mut db = self.lock();
        let tx = db.transaction().map_err(broken)?;
        for mut request in requests {
            request.vault = folder.to_string();
            let data = serde_json::to_string(&request).map_err(broken)?;
            tx.execute(
                "UPDATE requests SET vault = ?2, data = ?3 WHERE id = ?1",
                params![request.id, request.vault, data],
            )
            .map_err(broken)?;
        }
        tx.commit().map_err(broken)
    }

    /// Saves what a request found in a source, for its review.
    pub fn save_review(&self, id: i64, data: &str) -> Result<()> {
        self.lock()
            .execute(
                "INSERT OR REPLACE INTO reviews (request, data) VALUES (?1, ?2)",
                params![id, data],
            )
            .map_err(broken)?;
        Ok(())
    }

    pub fn review(&self, id: i64) -> Result<Option<String>> {
        self.lock()
            .query_row("SELECT data FROM reviews WHERE request = ?1", [id], |r| {
                r.get(0)
            })
            .optional()
            .map_err(broken)
    }

    /// Saves what the model said about one part of a source, so that a stopped reading goes on.
    pub fn save_part(&self, id: i64, part: &str, data: &str) -> Result<()> {
        self.lock()
            .execute(
                "INSERT OR REPLACE INTO read_parts (request, part, data) VALUES (?1, ?2, ?3)",
                params![id, part, data],
            )
            .map_err(broken)?;
        Ok(())
    }

    /// The saved parts of a request, by name.
    pub fn parts(&self, id: i64) -> Result<Vec<(String, String)>> {
        let db = self.lock();
        let mut statement = db
            .prepare("SELECT part, data FROM read_parts WHERE request = ?1")
            .map_err(broken)?;
        let rows = statement
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(broken)?;
        rows.collect::<rusqlite::Result<_>>().map_err(broken)
    }

    pub fn clear_parts(&self, id: i64) -> Result<()> {
        self.lock()
            .execute("DELETE FROM read_parts WHERE request = ?1", [id])
            .map_err(broken)?;
        Ok(())
    }

    /// The requests of one vault, newest first.
    pub fn list(&self, vault: &str, limit: usize) -> Result<Vec<Request>> {
        self.many(
            "SELECT data FROM requests WHERE vault = ?1 COLLATE NOCASE ORDER BY id DESC LIMIT ?2",
            params![vault, i64::try_from(limit).unwrap_or(i64::MAX)],
        )
    }

    /// The request of one vault that has waited longest.
    pub fn waiting(&self, vault: &str) -> Result<Vec<Request>> {
        self.many(
            "SELECT data FROM requests WHERE vault = ?1 COLLATE NOCASE AND state = 'waiting' \
             ORDER BY queued",
            params![vault],
        )
    }
}
