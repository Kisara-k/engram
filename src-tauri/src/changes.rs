//! The one record of every write to the vault and to settings. Writers call `record` (or
//! `record_move`) before touching anything and `retract` when the write then fails. `ChangeLog` is
//! the contract; `JournalLog` keeps the records in the agent-kit journal, one database per vault and
//! one for settings, both in the app's config folder and never in a vault.
//!
//! A `ChangeLog` is called while the vault or settings lock is held, so it must not call back into
//! the engine.

use crate::error::{AppError, Result};
use crate::vault::{self, ItemKind};
use agent_kit::history::{self, ChangeId, Journal, NewChange, RequestId, RequestState, Target};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

/// Label of the row that keeps a note's text as it was found, before a change to text the journal
/// did not hold yet (a note older than the journal, or edited by another program). Such rows are
/// versions of the note, not activity.
pub const FOUND: &str = "Text before the change";

/// Who asked for a write.
#[allow(dead_code)] // The assistant and the connection construct the other two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The user, by hand, in Engram's own window.
    User,
    AppAi,
    Franziska,
}

#[derive(Debug, Clone)]
pub struct ChangeCtx {
    pub request: Option<i64>,
    pub origin: Origin,
    pub label: String,
    pub depends_on: Option<i64>,
}

impl ChangeCtx {
    pub fn user(label: impl Into<String>) -> ChangeCtx {
        ChangeCtx {
            request: None,
            origin: Origin::User,
            label: label.into(),
            depends_on: None,
        }
    }
}

/// One thing before and after a write. `None` means it did not exist, or is removed. A note's text
/// is given whole, a folder that exists is the empty string, a setting is JSON text.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// "note", "folder" or "setting".
    pub kind: String,
    /// Vault-relative path, or the settings field name.
    pub id: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

pub trait ChangeLog: Send + Sync {
    fn record(&self, ctx: &ChangeCtx, change: &Change) -> Result<i64>;
    /// Drops a record whose write did not happen, or was taken back.
    fn retract(&self, id: i64);
    fn record_move(&self, ctx: &ChangeCtx, kind: &str, from: &str, to: &str) -> Result<i64>;
    /// The journals behind this log, for reading and undo. `None` when nothing is kept.
    fn history(&self) -> Option<&JournalLog> {
        None
    }
}

/// Keeps nothing; ids still increase. For tests that do not care about history.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Default)]
pub struct NoLog(AtomicI64);

#[cfg_attr(not(test), allow(dead_code))]
impl NoLog {
    fn next(&self) -> i64 {
        self.0.fetch_add(1, Ordering::Relaxed) + 1
    }
}

impl ChangeLog for NoLog {
    fn record(&self, _ctx: &ChangeCtx, _change: &Change) -> Result<i64> {
        Ok(self.next())
    }

    fn retract(&self, _id: i64) {}

    fn record_move(&self, _ctx: &ChangeCtx, _kind: &str, _from: &str, _to: &str) -> Result<i64> {
        Ok(self.next())
    }
}

impl From<history::Error> for AppError {
    fn from(e: history::Error) -> Self {
        let kind = match e {
            history::Error::Store(_) => "history",
            _ => e.kind(),
        };
        AppError::new(kind, e.to_string())
    }
}

fn journal_origin(origin: Origin) -> history::Origin {
    match origin {
        Origin::User => history::Origin::User,
        Origin::AppAi => history::Origin::AppAi,
        Origin::Franziska => history::Origin::Franziska,
    }
}

/// Outside this module an id of the app journal (settings) is negative, one of the vault journal
/// positive, so that one number names a change or a request.
pub fn is_app(id: i64) -> bool {
    id < 0
}

/// The database of one vault: named by a hash of its canonical path, letter case ignored as
/// Windows does.
fn vault_database(config_dir: &Path, root: &Path) -> PathBuf {
    // Also the same name for a folder that is gone by now.
    let canonical = vault::resolved(root);
    // FNV-1a: the name must stay the same across releases, which std's hashers do not promise.
    let hash = canonical
        .to_string_lossy()
        .to_lowercase()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        });
    config_dir
        .join("vaults")
        .join(format!("{hash:016x}"))
        .join("history.db")
}

/// A journal that was carried from one folder to another, so that it can be put back.
#[derive(Default)]
#[must_use]
pub struct JournalMove {
    /// The renames made, in order.
    renames: Vec<(PathBuf, PathBuf)>,
}

impl JournalMove {
    fn rename(&mut self, from: &Path, to: &Path) -> Result<()> {
        vault::retry(|| std::fs::rename(from, to)).map_err(|e| {
            AppError::new(
                "history",
                format!("The history could not be carried over: {e}"),
            )
        })?;
        self.renames.push((from.to_path_buf(), to.to_path_buf()));
        Ok(())
    }

    pub fn revert(self) {
        for (from, to) in self.renames.into_iter().rev() {
            let _ = vault::retry(|| std::fs::rename(&to, &from));
        }
    }
}

fn fingerprint(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

/// Two texts of a canvas that say the same: an undo writes a merged canvas in the canvas's own
/// formatting, not in the formatting the journal holds.
fn same_canvas(id: &str, a: &str, b: &str) -> bool {
    let parse = |text: &str| serde_json::from_str::<serde_json::Value>(text).ok();
    vault::item_kind(id) == Some(ItemKind::Canvas) && parse(a).is_some_and(|a| Some(a) == parse(b))
}

/// The `ChangeLog` of the running app.
pub struct JournalLog {
    config_dir: PathBuf,
    app: Mutex<Option<Arc<Journal>>>,
    vault: Mutex<Option<Arc<Journal>>>,
    /// Fingerprint of the text the vault journal last held for a note, to spare reading it back.
    known: Mutex<HashMap<String, u64>>,
}

impl JournalLog {
    pub fn new(config_dir: PathBuf) -> JournalLog {
        JournalLog {
            config_dir,
            app: Mutex::default(),
            vault: Mutex::default(),
            known: Mutex::default(),
        }
    }

    /// Opens the journal of a vault; `use_vault` then makes it the current one.
    pub fn load_vault(&self, root: &Path) -> Result<Journal> {
        // A renamed folder carries the history of the notes inside it.
        Ok(Journal::open(&vault_database(&self.config_dir, root))?.with_container("folder", '/'))
    }

    /// Gives the journal of the folder `from` to the folder `to`. A journal `to` already has, from
    /// an earlier use of that folder, is set aside under another name and kept. The current
    /// journal must have been closed with `use_vault(None)`.
    pub fn move_vault(&self, from: &Path, to: &Path) -> Result<JournalMove> {
        let folder = |root| {
            let mut database = vault_database(&self.config_dir, root);
            database.pop();
            database
        };
        let (old, new) = (folder(from), folder(to));
        let mut moved = JournalMove::default();
        if old == new {
            return Ok(moved);
        }
        if new.exists() {
            let mut aside = new.with_extension("earlier");
            let mut n = 2;
            while aside.exists() {
                aside = new.with_extension(format!("earlier-{n}"));
                n += 1;
            }
            moved.rename(&new, &aside)?;
        }
        if old.exists()
            && let Err(e) = moved.rename(&old, &new)
        {
            moved.revert();
            return Err(e);
        }
        Ok(moved)
    }

    /// `None` closes the current vault's journal.
    pub fn use_vault(&self, journal: Option<Journal>) {
        *self.vault.lock().unwrap() = journal.map(Arc::new);
        self.known.lock().unwrap().clear();
    }

    pub fn vault(&self) -> Result<Arc<Journal>> {
        self.vault
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(AppError::no_vault)
    }

    /// The journal of settings changes; it needs no vault.
    pub fn app(&self) -> Result<Arc<Journal>> {
        let mut guard = self.app.lock().unwrap();
        if let Some(journal) = &*guard {
            return Ok(journal.clone());
        }
        let journal = Arc::new(Journal::open(&self.config_dir.join("history.db"))?);
        Ok(guard.insert(journal).clone())
    }

    pub fn journal(&self, app: bool) -> Result<Arc<Journal>> {
        if app { self.app() } else { self.vault() }
    }

    /// Starts the request that groups one action on the vault.
    pub fn begin_request(&self, origin: Origin, text: &str) -> Result<i64> {
        Ok(self.vault()?.begin_request(journal_origin(origin), text)?.0)
    }

    /// Closes a request; a failure here must not fail the action whose changes are already made.
    pub fn end_request(&self, id: i64, failed: Option<&str>) {
        let state = match failed {
            Some(reason) => RequestState::Stopped(reason.to_string()),
            None => RequestState::Done,
        };
        if let Ok(journal) = self.vault() {
            let _ = journal.set_request_state(RequestId(id), state);
        }
    }

    /// Keeps the text about to be changed when the journal does not hold it yet.
    fn keep_found(&self, journal: &Journal, id: &str, text: &str) -> Result<()> {
        if self.known.lock().unwrap().get(id) == Some(&fingerprint(text)) {
            return Ok(());
        }
        let target = Target::new("note", id);
        let held = journal.versions(&target)?.into_iter().next();
        // An erased text is not brought back.
        if held.is_none_or(|v| {
            !v.erased
                && v.content
                    .is_none_or(|held| held != text && !same_canvas(id, &held, text))
        }) {
            journal.record(NewChange {
                request: None,
                // Never the user, so that no autosave extends this row.
                origin: history::Origin::AppAi,
                target,
                before: Some(text.to_string()),
                after: Some(text.to_string()),
                label: FOUND.to_string(),
                depends_on: None,
            })?;
        }
        Ok(())
    }
}

impl ChangeLog for JournalLog {
    fn record(&self, ctx: &ChangeCtx, change: &Change) -> Result<i64> {
        let app = change.kind == "setting";
        let journal = self.journal(app)?;
        let note = change.kind == "note";
        if note && let Some(before) = &change.before {
            self.keep_found(&journal, &change.id, before)?;
        }
        // A request or dependency of the other journal cannot be referred to here.
        let local = |id: Option<i64>| id.filter(|id| is_app(*id) == app).map(i64::abs);
        let id = journal.record(NewChange {
            request: local(ctx.request).map(RequestId),
            origin: journal_origin(ctx.origin),
            target: Target::new(change.kind.clone(), change.id.clone()),
            before: change.before.clone(),
            after: change.after.clone(),
            label: ctx.label.clone(),
            depends_on: local(ctx.depends_on).map(ChangeId),
        })?;
        if note {
            let mut known = self.known.lock().unwrap();
            match &change.after {
                Some(after) => known.insert(change.id.clone(), fingerprint(after)),
                None => known.remove(&change.id),
            };
        }
        Ok(if app { -id.0 } else { id.0 })
    }

    fn retract(&self, id: i64) {
        self.known.lock().unwrap().clear();
        if let Ok(journal) = self.journal(is_app(id)) {
            let _ = journal.retract(ChangeId(id.abs()));
        }
    }

    fn record_move(&self, ctx: &ChangeCtx, kind: &str, from: &str, to: &str) -> Result<i64> {
        self.known.lock().unwrap().clear();
        let id = self.vault()?.record_move(
            ctx.request.filter(|id| !is_app(*id)).map(RequestId),
            journal_origin(ctx.origin),
            &Target::new(kind, from),
            &Target::new(kind, to),
            &ctx.label,
        )?;
        Ok(id.0)
    }

    fn history(&self) -> Option<&JournalLog> {
        Some(self)
    }
}
