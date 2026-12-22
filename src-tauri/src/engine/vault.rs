//! Opening, creating and closing the vault, and following changes made to it on disk.

use super::{Engine, VaultChanged};
use crate::ai::model;
use crate::changes::ChangeCtx;
use crate::error::{AppError, Result};
use crate::index::{Change, Index};
use crate::notes::Workspace;
use crate::settings::Settings;
use crate::vault::{self, Vault};
use crate::watch;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Serialize)]
pub struct VaultInfo {
    root: String,
    name: String,
    notes: usize,
}

#[derive(Debug, Serialize)]
pub struct AppInfo {
    settings: Settings,
    /// Whether the assistant task, which answers and suggests, has a model it can run on.
    ai_ready: bool,
    vault: Option<VaultInfo>,
}

fn vault_info(ws: &Workspace) -> VaultInfo {
    VaultInfo {
        root: ws.vault.root().display().to_string(),
        name: ws.vault.name(),
        notes: ws.index.len(),
    }
}

impl Engine {
    pub fn app_info(&self) -> Result<AppInfo> {
        let settings = self.settings()?;
        Ok(AppInfo {
            ai_ready: self.inner.model.available(model::ASSISTANT).is_ok(),
            vault: self
                .inner
                .workspace
                .lock()
                .unwrap()
                .as_ref()
                .map(vault_info),
            settings,
        })
    }

    /// Reopens the last vault when none is open yet.
    pub async fn app_start(&self) -> Result<AppInfo> {
        let last = self.settings()?.last_vault;
        let open = self.inner.workspace.lock().unwrap().is_some();
        if let Some(path) = last.filter(|_| !open)
            && Path::new(&path).is_dir()
        {
            let ctx = ChangeCtx::user("Open vault");
            let _ = self.open(&ctx, PathBuf::from(path), false).await;
        }
        self.app_info()
    }

    pub async fn vault_open(&self, ctx: &ChangeCtx, path: &str) -> Result<AppInfo> {
        self.open(ctx, PathBuf::from(path.trim()), false).await?;
        self.app_info()
    }

    pub async fn vault_create(&self, ctx: &ChangeCtx, path: &str) -> Result<AppInfo> {
        let path = PathBuf::from(path.trim());
        if !path.is_absolute() {
            return Err(AppError::invalid("Give the full path of the vault folder."));
        }
        self.open(ctx, path, true).await?;
        self.app_info()
    }

    pub fn vault_close(&self, ctx: &ChangeCtx) -> Result<AppInfo> {
        // Nothing changes when the settings cannot be read.
        self.settings()?;
        *self.inner.watcher.lock().unwrap() = None;
        *self.inner.workspace.lock().unwrap() = None;
        if let Some(history) = self.inner.log.history() {
            history.use_vault(None);
        }
        self.update_settings(ctx, |s| s.last_vault = None)?;
        self.app_info()
    }

    async fn open(&self, ctx: &ChangeCtx, root: PathBuf, create: bool) -> Result<VaultInfo> {
        self.settings()?;
        let log = self.inner.log.clone();
        let ws = tokio::task::spawn_blocking(move || -> Result<Workspace> {
            let vault = if create {
                Vault::create(&root)?
            } else {
                Vault::open(&root)?
            };
            Workspace::open(vault, log)
        })
        .await
        .map_err(|e| AppError::new("io", format!("The vault could not be opened: {e}")))??;
        let info = vault_info(&ws);
        let root = ws.vault.root().to_path_buf();
        let journal = self
            .inner
            .log
            .history()
            .map(|h| h.load_vault(&root))
            .transpose()?;
        *self.inner.watcher.lock().unwrap() = None;
        {
            let mut guard = self.inner.workspace.lock().unwrap();
            if let Some(history) = self.inner.log.history() {
                history.use_vault(journal);
            }
            *guard = Some(ws);
        }
        // Weak: the watcher is owned by the engine it reports to.
        let engine = Arc::downgrade(&self.inner);
        let watcher = watch::watch(&root, move |paths| {
            if let Some(inner) = engine.upgrade() {
                Engine { inner }.on_disk_change(paths);
            }
        });
        *self.inner.watcher.lock().unwrap() = watcher.ok();
        self.update_settings(ctx, |s| s.remember_vault(&info.root))?;
        Ok(info)
    }

    /// Applies watcher events to the index and tells listeners which files changed. The engine's
    /// own writes are already indexed, so their echo is dropped.
    fn on_disk_change(&self, paths: Option<Vec<PathBuf>>) {
        let mut guard = self.inner.workspace.lock().unwrap();
        let Some(ws) = guard.as_mut() else { return };
        let mut changed: Vec<String> = Vec::new();
        let mut rescan = paths.is_none();
        for abs in paths.unwrap_or_default() {
            let Some(rel) = ws.vault.rel(&abs) else {
                continue;
            };
            if rel.split('/').any(|part| part.starts_with('.')) {
                continue;
            }
            if vault::is_item_path(&rel) {
                match ws.index.update_file(&ws.vault, &rel) {
                    Ok(Change::Unchanged) | Err(_) => {}
                    Ok(_) => changed.push(rel),
                }
            } else if abs.is_dir() || !abs.exists() {
                // A folder was created, moved or removed: note paths may have changed wholesale.
                rescan = true;
            }
        }
        if rescan && let Ok(index) = Index::build(&ws.vault) {
            ws.index = index;
        }
        drop(guard);
        if rescan || !changed.is_empty() {
            self.emit(
                "vault-changed",
                VaultChanged {
                    paths: changed,
                    full: rescan,
                    source: "disk",
                },
            );
        }
    }
}

#[cfg(test)]
mod item_tests {
    use super::super::EventSink;
    use super::*;
    use crate::changes::JournalLog;
    use serde_json::Value;
    use std::fs;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Sink(Mutex<Vec<Value>>);

    impl EventSink for Sink {
        fn emit(&self, name: &str, payload: Value) {
            if name == "vault-changed" && payload["source"] == "disk" {
                self.0.lock().unwrap().push(payload);
            }
        }
    }

    const CANVAS: &str = "{\"nodes\":[{\"id\":\"n\",\"type\":\"file\",\"file\":\"Box/N.md\",\"x\":0,\"y\":0,\"width\":1,\"height\":1}],\"edges\":[]}";

    async fn open() -> (tempfile::TempDir, tempfile::TempDir, Arc<Sink>, Engine) {
        let vault = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        fs::create_dir(vault.path().join("Box")).unwrap();
        fs::write(vault.path().join("Box/N.md"), "n").unwrap();
        fs::write(vault.path().join("Map.canvas"), CANVAS).unwrap();
        let sink = Arc::new(Sink::default());
        let engine = Engine::new(
            config.path().to_path_buf(),
            "engram-items-test",
            sink.clone(),
            Arc::new(JournalLog::new(config.path().to_path_buf())),
        );
        engine
            .vault_open(&ChangeCtx::user("Open"), vault.path().to_str().unwrap())
            .await
            .unwrap();
        (vault, config, sink, engine)
    }

    #[tokio::test]
    async fn items_card_rewrites_undo_with_the_rename() {
        let (vault, _config, _sink, engine) = open().await;
        let canvas = || fs::read_to_string(vault.path().join("Map.canvas")).unwrap();
        let user = ChangeCtx::user("Edit");
        for (rename, text) in [
            ("note", "Renamed N to M"),
            ("folder", "Renamed folder Box to Crate"),
        ] {
            match rename {
                "note" => drop(engine.note_rename(&user, "Box/N.md", "Box/M.md").unwrap()),
                _ => engine.folder_rename(&user, "Box", "Crate").unwrap(),
            }
            assert_ne!(canvas(), CANVAS);
            let requests = engine.history_requests(10).unwrap();
            let request = requests.iter().find(|r| r.text == text).unwrap();
            let outcome = engine.history_undo_request(&user, request.id.0).unwrap();
            assert!(outcome.conflicts.is_empty());
            assert_eq!(canvas(), CANVAS, "{rename}");
            assert!(vault.path().join("Box/N.md").is_file());
        }
    }

    #[tokio::test]
    async fn items_own_writes_are_not_reported_as_disk_changes() {
        let (vault, _config, sink, engine) = open().await;
        let map = vault.path().join("Map.canvas");
        engine
            .note_rename(&ChangeCtx::user("Edit"), "Box/N.md", "Box/M.md")
            .unwrap();
        let named = || {
            let events = sink.0.lock().unwrap();
            events
                .iter()
                .filter(|e| {
                    e["paths"]
                        .as_array()
                        .unwrap()
                        .contains(&"Map.canvas".into())
                })
                .count()
        };
        engine.on_disk_change(Some(vec![map.clone()]));
        assert_eq!(named(), 0);
        fs::write(&map, CANVAS).unwrap();
        engine.on_disk_change(Some(vec![map.clone()]));
        // The real watcher may report the same change first; either way it is told once.
        assert_eq!(named(), 1);
    }
}
