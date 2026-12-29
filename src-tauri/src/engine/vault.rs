//! The one location of the second brain: opening it, setting it up, moving it, and following
//! changes made to it on disk.
//!
//! A move copies everything into an empty folder, compares the copy with the original, carries the
//! history and the saved requests over, and only then uses the new folder. The old folder is never
//! changed or removed, and a move that fails leaves it in use.

use super::{Engine, VaultChanged};
use crate::ai::model;
use crate::changes::{ChangeCtx, JournalMove};
use crate::error::{AppError, Result};
use crate::index::Change;
use crate::notes::Workspace;
use crate::settings::Settings;
use crate::taxonomy::KindDef;
use crate::vault::{self, Vault};
use crate::watch;
use agent_kit::history::{Journal, RequestId, RequestState};
use serde::Serialize;
use serde_json::json;
use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// What first run proposes.
pub const PROPOSED_LOCATION: &str = "C:\\Knowledge\\Second Brain";

/// Names the folder to use for one run of a debug build, without saving it.
const LOCATION_ENV: &str = "ENGRAM_LOCATION";

#[derive(Debug, Serialize)]
pub struct BrainInfo {
    root: String,
    notes: usize,
}

#[derive(Debug, Serialize)]
pub struct AppInfo {
    settings: Settings,
    /// Whether the assistant task, which answers and suggests, has a model it can run on.
    ai_ready: bool,
    brain: Option<BrainInfo>,
    proposed_location: String,
    /// The writing guidelines in use; `settings.writing_style` is null while they are built in.
    writing_style: String,
}

/// A release build ignores the variable.
fn override_location(value: Option<OsString>, debug: bool) -> Option<PathBuf> {
    value.filter(|v| debug && !v.is_empty()).map(PathBuf::from)
}

pub(super) fn override_from_env() -> Option<PathBuf> {
    // Tests do not depend on the environment they run in.
    if cfg!(test) {
        return None;
    }
    override_location(std::env::var_os(LOCATION_ENV), cfg!(debug_assertions))
}

/// The path as typed, with the separators of the system and none at the end.
fn full_path(path: &str) -> Result<PathBuf> {
    let path: PathBuf = Path::new(path.trim()).components().collect();
    if !path.is_absolute() {
        return Err(AppError::invalid("Give the full path of the folder."));
    }
    Ok(path)
}

/// Held while the location is set up or moved.
struct Switching<'a>(&'a AtomicBool);

impl Drop for Switching<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// `kinds` are the owner's, read beforehand: the settings may be held by whoever switches.
fn open_workspace(root: &Path, engine: &Engine, kinds: Vec<KindDef>) -> Result<Workspace> {
    let mut ws = Workspace::open(Vault::open(root)?, engine.inner.log.clone())?;
    ws.index.set_kinds(kinds);
    Ok(ws)
}

fn is_empty(folder: &Path) -> Result<bool> {
    Ok(fs::read_dir(folder)?.next().is_none())
}

/// Refuses every target but a missing or empty folder apart from the present one.
fn check_target(from: &Path, to: &Path) -> Result<()> {
    let lower = |p: &Path| PathBuf::from(vault::resolved(p).to_string_lossy().to_lowercase());
    let (old, new) = (lower(from), lower(to));
    if old == new {
        return Err(AppError::invalid("The second brain is already there."));
    }
    if new.starts_with(&old) {
        return Err(AppError::invalid(
            "Choose a folder outside the present location.",
        ));
    }
    if to.exists() && (!to.is_dir() || !is_empty(to)?) {
        return Err(AppError::exists(format!(
            "{} is not an empty folder. Choose an empty folder, or a new one.",
            to.display()
        )));
    }
    Ok(())
}

/// Every folder and file below a root, relative to it, in a fixed order.
#[derive(Default, PartialEq)]
struct Tree {
    folders: Vec<PathBuf>,
    files: Vec<PathBuf>,
}

impl Tree {
    fn read(root: &Path) -> Result<Tree> {
        let mut tree = Tree::default();
        let mut pending = vec![PathBuf::new()];
        while let Some(folder) = pending.pop() {
            for entry in fs::read_dir(root.join(&folder))? {
                let entry = entry?;
                let path = folder.join(entry.file_name());
                let kind = entry.file_type()?;
                if kind.is_symlink() {
                    return Err(AppError::invalid(format!(
                        "{} is a link to another place, which a move cannot copy. Remove the link, \
                         then move again.",
                        path.display()
                    )));
                }
                if kind.is_dir() {
                    pending.push(path.clone());
                    tree.folders.push(path);
                } else {
                    tree.files.push(path);
                }
            }
        }
        // A folder sorts before what it holds.
        tree.folders.sort();
        tree.files.sort();
        Ok(tree)
    }
}

/// What a move has created so far, so that a failed one removes exactly that.
#[derive(Default)]
struct Copied {
    folders: Vec<PathBuf>,
    files: Vec<PathBuf>,
}

impl Copied {
    fn folder(&mut self, path: PathBuf) -> Result<()> {
        fs::create_dir(&path)?;
        self.folders.push(path);
        Ok(())
    }

    /// Copies one file with its times, never over an existing one.
    fn file(&mut self, from: &Path, to: PathBuf) -> std::io::Result<()> {
        let mut source = fs::File::open(from)?;
        let meta = source.metadata()?;
        let mut target = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&to)?;
        self.files.push(to);
        std::io::copy(&mut source, &mut target)?;
        let mut times = fs::FileTimes::new().set_modified(meta.modified()?);
        #[cfg(windows)]
        if let Ok(created) = meta.created() {
            times = std::os::windows::fs::FileTimesExt::set_created(times, created);
        }
        target.set_times(times)?;
        target.sync_all()?;
        target.set_permissions(meta.permissions())
    }

    fn remove(self) {
        for file in self.files.iter().rev() {
            if let Ok(meta) = fs::metadata(file) {
                let mut permissions = meta.permissions();
                if permissions.readonly() {
                    #[allow(clippy::permissions_set_readonly_false)]
                    permissions.set_readonly(false);
                    let _ = fs::set_permissions(file, permissions);
                }
            }
            let _ = vault::retry(|| fs::remove_file(file));
        }
        // Only removes a folder that is empty, so nothing another program put there goes.
        for folder in self.folders.iter().rev() {
            let _ = fs::remove_dir(folder);
        }
    }
}

fn same_bytes(a: &Path, b: &Path) -> std::io::Result<bool> {
    let (mut a, mut b) = (fs::File::open(a)?, fs::File::open(b)?);
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut left, mut right) = (vec![0; 64 * 1024], vec![0; 64 * 1024]);
    loop {
        let read = a.read(&mut left)?;
        if read == 0 {
            return Ok(true);
        }
        b.read_exact(&mut right[..read])?;
        if left[..read] != right[..read] {
            return Ok(false);
        }
    }
}

/// Copies everything below `from` into `to`, which is missing or empty, and compares the two.
fn copy_tree(
    from: &Path,
    to: &Path,
    copied: &mut Copied,
    progress: impl Fn(usize, usize),
) -> Result<()> {
    let tree = Tree::read(from)?;
    let missing: Vec<&Path> = to.ancestors().take_while(|p| !p.exists()).collect();
    for folder in missing.into_iter().rev() {
        copied.folder(folder.to_path_buf())?;
    }
    for folder in &tree.folders {
        copied.folder(to.join(folder))?;
    }
    let total = tree.files.len();
    let step = (total / 100).max(1);
    progress(0, total);
    for (done, file) in tree.files.iter().enumerate() {
        copied.file(&from.join(file), to.join(file)).map_err(|e| {
            AppError::new("io", format!("{} could not be copied: {e}", file.display()))
        })?;
        if (done + 1) % step == 0 || done + 1 == total {
            progress(done + 1, total);
        }
    }
    if Tree::read(from)? != tree {
        return Err(AppError::conflict(
            "Files were added or removed while they were being copied.",
        ));
    }
    if Tree::read(to)? != tree {
        return Err(AppError::conflict(
            "The new folder does not hold the same files.",
        ));
    }
    for file in &tree.files {
        if !same_bytes(&from.join(file), &to.join(file))? {
            return Err(AppError::conflict(format!(
                "The copy of {} differs from the original.",
                file.display()
            )));
        }
    }
    Ok(())
}

impl Engine {
    pub fn app_info(&self) -> Result<AppInfo> {
        let settings = self.settings()?;
        Ok(AppInfo {
            ai_ready: self.inner.model.available(model::ASSISTANT).is_ok(),
            brain: self
                .inner
                .workspace
                .lock()
                .unwrap()
                .as_ref()
                .map(|ws| BrainInfo {
                    root: ws.vault.root().display().to_string(),
                    notes: ws.index.len(),
                }),
            proposed_location: PROPOSED_LOCATION.into(),
            writing_style: settings.style().to_string(),
            settings,
        })
    }

    /// Opens the location when it is not open yet. A folder that is not there is left alone, so
    /// that a drive connected later is found by the next call.
    pub async fn app_start(&self) -> Result<AppInfo> {
        let location = self.settings()?.location.map(PathBuf::from);
        let open = self.inner.workspace.lock().unwrap().is_some();
        if let Some(path) = self.inner.location_override.clone().or(location)
            && !open
            && !self.moving()
            && path.is_dir()
        {
            let _ = self.open(path).await;
        }
        self.app_info()
    }

    /// First run, or choosing again when the folder that was set is gone. The folder is created when
    /// missing and gets the starter folders when empty; one that holds anything is taken as it is.
    pub async fn brain_setup(&self, path: &str) -> Result<AppInfo> {
        let _switching = self.switching()?;
        // A folder that is set and still there is only moved. One that is gone can be chosen again.
        if let Some(set) = self.settings()?.location
            && Path::new(&set).is_dir()
        {
            return Err(AppError::exists(format!(
                "Your second brain is already set up in {set}. It can only be moved, from \
                 Settings."
            )));
        }
        let root = full_path(path)?;
        let engine = self.clone();
        let ws = tokio::task::spawn_blocking(move || -> Result<Workspace> {
            Vault::create(&root)?;
            open_workspace(&root, &engine, engine.settings()?.kinds)
        })
        .await
        .map_err(|e| AppError::new("io", format!("The folder could not be set up: {e}")))??;
        let journal = self.load_journal(ws.vault.root())?;
        self.save_location(&ws.vault.root().display().to_string())?;
        self.install(ws, journal);
        self.app_info()
    }

    /// Moves the second brain into a missing or empty folder. One History entry.
    pub async fn brain_move(&self, ctx: &ChangeCtx, path: String) -> Result<AppInfo> {
        let engine = self.clone();
        let ctx = ctx.clone();
        tokio::task::spawn_blocking(move || engine.move_to(&ctx, &path))
            .await
            .map_err(|e| AppError::new("io", format!("The second brain was not moved: {e}")))??;
        self.app_info()
    }

    fn move_to(&self, ctx: &ChangeCtx, path: &str) -> Result<()> {
        self.refuse_under_override()?;
        let switching = self.switching()?;
        // Waits for an operation under way; later ones are refused until the move ends.
        let from = self
            .inner
            .workspace
            .lock()
            .unwrap()
            .as_ref()
            .map(|ws| ws.vault.root().to_path_buf())
            .ok_or_else(AppError::no_vault)?;
        let to = full_path(path)?;
        check_target(&from, &to)?;
        *self.inner.watcher.lock().unwrap() = None;

        let mut copied = Copied::default();
        let moved = copy_tree(&from, &to, &mut copied, |done, total| {
            self.emit("brain-move", json!({ "done": done, "total": total }));
        })
        .and_then(|()| {
            let kinds = self.settings()?.kinds;
            self.switch(&from, &to, kinds, |root| {
                self.record_move_of_location(ctx, root)
            })
        });
        match moved {
            Ok(requests) => {
                drop(switching);
                self.announce_move(&requests);
                self.history_changed();
                Ok(())
            }
            Err(e) => {
                copied.remove();
                drop(switching);
                self.rewatch();
                Err(AppError::new(
                    e.kind,
                    format!(
                        "The second brain was not moved and is still in {}. {}",
                        from.display(),
                        e.message
                    ),
                ))
            }
        }
    }

    /// Saves the new location as a History entry of its own, so that two moves close together do
    /// not merge into one.
    fn record_move_of_location(&self, ctx: &ChangeCtx, root: &str) -> Result<()> {
        let set = |s: &mut Settings| s.location = Some(root.to_string());
        let Some(journals) = self.inner.log.history() else {
            return self.update_settings(ctx, set);
        };
        let journal = journals.app()?;
        let id = journal
            .begin_request(agent_kit::history::Origin::User, "Moved the second brain")?
            .0;
        let ctx = ChangeCtx {
            request: Some(-id),
            ..ctx.clone()
        };
        let outcome = self.update_settings(&ctx, set);
        let state = match &outcome {
            Ok(()) => RequestState::Done,
            Err(e) => RequestState::Stopped(e.message.clone()),
        };
        // The setting is saved or not by now; the label of the entry must not decide the move.
        let _ = journal.set_request_state(RequestId(id), state);
        outcome
    }

    /// Undoes a move: the same switch back, without copying. Called while the settings are locked,
    /// so it reads none; `save` keeps the earlier location. Returns the requests carried over.
    pub(super) fn move_back_to(
        &self,
        from: Option<&str>,
        to: Option<&str>,
        kinds: Vec<KindDef>,
        save: &dyn Fn() -> Result<()>,
    ) -> Result<Vec<i64>> {
        self.refuse_under_override()?;
        let (Some(from), Some(to)) = (from.map(Path::new), to.map(Path::new)) else {
            return Err(AppError::invalid("There is no earlier location to go to."));
        };
        if !to.is_dir() || (is_empty(to)? && from.is_dir() && !is_empty(from)?) {
            return Err(AppError::not_found(format!(
                "The earlier folder {} is gone or empty, so the move cannot be undone. The second \
                 brain stays where it is.",
                to.display()
            )));
        }
        let switching = self.switching()?;
        drop(self.inner.workspace.lock().unwrap());
        *self.inner.watcher.lock().unwrap() = None;
        let moved = self.switch(from, to, kinds, |_| save());
        drop(switching);
        if moved.is_err() {
            self.rewatch();
        }
        moved
    }

    /// Uses the folder `to` in place of `from`, taking the history and the saved requests along.
    /// `keep` saves the setting; when it or anything before it fails, all is as it was.
    fn switch(
        &self,
        from: &Path,
        to: &Path,
        kinds: Vec<KindDef>,
        keep: impl FnOnce(&str) -> Result<()>,
    ) -> Result<Vec<i64>> {
        let ws = open_workspace(to, self, kinds)?;
        let root = ws.vault.root().display().to_string();
        let store = self.request_store()?;
        let journals = self.inner.log.history();
        // An open database cannot be renamed.
        if let Some(journals) = journals {
            journals.use_vault(None);
        }
        let mut journal_move = JournalMove::default();
        let outcome = (|| {
            if let Some(journals) = journals {
                journal_move = journals.move_vault(from, to)?;
            }
            let journal = self.load_journal(to)?;
            let old = from.display().to_string();
            let requests = store.move_requests(&old, &root)?;
            keep(&root).inspect_err(|_| {
                let _ = store.place_requests(&requests, &old);
            })?;
            Ok((journal, requests))
        })();
        match outcome {
            Ok((journal, requests)) => {
                self.install(ws, journal);
                Ok(requests)
            }
            Err(e) => {
                journal_move.revert();
                if let Some(journals) = journals {
                    journals.use_vault(self.load_journal(from).ok().flatten());
                }
                Err(e)
            }
        }
    }

    /// Tells listeners that the folder is another one now, and wakes the runner.
    pub(super) fn announce_move(&self, requests: &[i64]) {
        self.emit(
            "vault-changed",
            VaultChanged {
                paths: Vec::new(),
                full: true,
                source: "app",
            },
        );
        for id in requests {
            self.emit("requests-changed", json!({ "id": id }));
        }
        self.inner.requests.wake.notify_one();
    }

    fn switching(&self) -> Result<Switching<'_>> {
        self.inner
            .moving
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| AppError::conflict("The second brain is already being moved."))?;
        Ok(Switching(&self.inner.moving))
    }

    fn refuse_under_override(&self) -> Result<()> {
        if self.inner.location_override.is_some() {
            return Err(AppError::invalid(format!(
                "This run uses the folder named by {LOCATION_ENV}, so the second brain cannot be \
                 moved."
            )));
        }
        Ok(())
    }

    fn load_journal(&self, root: &Path) -> Result<Option<Journal>> {
        self.inner
            .log
            .history()
            .map(|h| h.load_vault(root))
            .transpose()
    }

    async fn open(&self, root: PathBuf) -> Result<()> {
        let engine = self.clone();
        let ws = tokio::task::spawn_blocking(move || {
            open_workspace(&root, &engine, engine.settings()?.kinds)
        })
        .await
        .map_err(|e| AppError::new("io", format!("The second brain could not be opened: {e}")))??;
        let journal = self.load_journal(ws.vault.root())?;
        self.install(ws, journal);
        Ok(())
    }

    fn install(&self, ws: Workspace, journal: Option<Journal>) {
        let root = ws.vault.root().to_path_buf();
        *self.inner.watcher.lock().unwrap() = None;
        {
            let mut guard = self.inner.workspace.lock().unwrap();
            if let Some(history) = self.inner.log.history() {
                history.use_vault(journal);
            }
            *guard = Some(ws);
        }
        self.watch(&root);
    }

    fn watch(&self, root: &Path) {
        // Weak: the watcher is owned by the engine it reports to.
        let engine = Arc::downgrade(&self.inner);
        let watcher = watch::watch(root, move |paths| {
            if let Some(inner) = engine.upgrade() {
                Engine { inner }.on_disk_change(paths);
            }
        });
        *self.inner.watcher.lock().unwrap() = watcher.ok();
    }

    /// Watches the open folder again after a move that did not happen, and reads what changed
    /// meanwhile.
    fn rewatch(&self) {
        let root = self
            .inner
            .workspace
            .lock()
            .unwrap()
            .as_ref()
            .map(|ws| ws.vault.root().to_path_buf());
        if let Some(root) = root {
            self.watch(&root);
            self.on_disk_change(None);
        }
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
        if rescan && let Ok(index) = ws.index.rebuilt(&ws.vault) {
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

/// Tests open any folder, past set-up and settings.
#[cfg(test)]
impl Engine {
    pub(crate) async fn vault_open(&self, _ctx: &ChangeCtx, path: &str) -> Result<()> {
        self.settings()?;
        self.open(PathBuf::from(path)).await
    }

    pub(crate) fn vault_close(&self) {
        *self.inner.watcher.lock().unwrap() = None;
        *self.inner.workspace.lock().unwrap() = None;
        if let Some(history) = self.inner.log.history() {
            history.use_vault(None);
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

#[cfg(test)]
mod location_tests {
    use super::super::{EventSink, HistoryQuery};
    use super::*;
    use crate::ai::model::Scripted;
    use crate::changes::JournalLog;
    use crate::requests::{NewRequest, State};
    use agent_kit::history::{ChangeRow, Target};
    use serde_json::Value;
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    use std::time::{Duration, SystemTime};
    use tempfile::TempDir;

    #[derive(Default)]
    struct Sink(Mutex<Vec<(String, Value)>>);

    impl EventSink for Sink {
        fn emit(&self, name: &str, payload: Value) {
            self.0.lock().unwrap().push((name.to_string(), payload));
        }
    }

    fn engine_in(config: &TempDir, sink: Arc<Sink>) -> Engine {
        Engine::new(
            config.path().to_path_buf(),
            "engram-location-test",
            sink,
            Arc::new(JournalLog::new(config.path().to_path_buf())),
        )
        .with_model(Arc::new(Scripted::replying(vec![Ok::<String, AppError>(
            "Done.".into(),
        )])))
    }

    fn text(path: &Path) -> &str {
        path.to_str().unwrap()
    }

    fn user() -> ChangeCtx {
        ChangeCtx::user("Edit")
    }

    /// Every file below a folder with its bytes, and every folder.
    fn contents(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        let tree = Tree::read(root).unwrap();
        let folders = tree.folders.into_iter().map(|f| (f, None));
        let files = tree
            .files
            .into_iter()
            .map(|f| (f.clone(), Some(fs::read(root.join(f)).unwrap())));
        folders.chain(files).collect()
    }

    fn write(root: &Path, path: &str, bytes: &[u8]) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn location_of(engine: &Engine) -> String {
        engine.settings().unwrap().location.unwrap()
    }

    fn moves(engine: &Engine) -> Vec<ChangeRow> {
        engine
            .history_changes(&HistoryQuery {
                target: Some(Target::new("setting", "location")),
                ..Default::default()
            })
            .unwrap()
    }

    /// A second brain set up in `old` under `dir`, with one edit in its history.
    async fn brain() -> (TempDir, TempDir, Arc<Sink>, Engine, PathBuf) {
        let (dir, config) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let old = dir.path().join("old");
        write(&old, "N.md", b"one\n");
        write(&old, "Notes/Deep/M.md", b"m\n");
        write(&old, ".trash/Gone.md", b"gone\n");
        write(&old, ".obsidian/app.json", b"{}");
        write(&old, "Files/a.bin", &[0, 159, 146, 150].repeat(40_000));
        fs::create_dir_all(old.join("Boards")).unwrap();
        let sink = Arc::new(Sink::default());
        let engine = engine_in(&config, sink.clone());
        engine.brain_setup(text(&old)).await.unwrap();
        engine.note_save(&user(), "N.md", "two\n", None).unwrap();
        (dir, config, sink, engine, old)
    }

    #[tokio::test]
    async fn location_first_run_proposes_and_sets_up_an_empty_folder_once() {
        let (dir, config) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let engine = engine_in(&config, Arc::default());
        let info = serde_json::to_value(engine.app_start().await.unwrap()).unwrap();
        assert_eq!(info["brain"], Value::Null);
        assert_eq!(info["settings"]["location"], Value::Null);
        assert_eq!(info["proposed_location"], "C:\\Knowledge\\Second Brain");
        assert_eq!(
            engine.note_read("N.md").unwrap_err().message,
            "Engram has not been set up yet. Open its window and choose where your second brain \
             lives."
        );
        let relative = engine.brain_setup("Brain").await.unwrap_err();
        assert_eq!(relative.kind, "invalid");

        let root = dir.path().join("Knowledge").join("Second Brain");
        let info = engine.brain_setup(text(&root)).await.unwrap();
        assert_eq!(info.brain.unwrap().root, text(&root));
        for folder in [
            "Sources",
            "Ideas",
            "Concepts",
            "Questions",
            "Notes",
            "Journal",
            "Boards",
        ] {
            assert!(root.join(folder).is_dir(), "{folder}");
        }
        assert!(root.join("Welcome.md").is_file());
        assert_eq!(location_of(&engine), text(&root));
        assert!(moves(&engine).is_empty());

        let second = dir.path().join("Other");
        let refused = engine.brain_setup(text(&second)).await.unwrap_err();
        assert_eq!(refused.kind, "exists");
        assert!(!second.exists());
        assert_eq!(location_of(&engine), text(&root));
    }

    #[tokio::test]
    async fn location_a_folder_that_is_gone_can_be_chosen_again() {
        let (dir, config) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (first, second) = (dir.path().join("First"), dir.path().join("Second"));
        engine_in(&config, Arc::default())
            .brain_setup(text(&first))
            .await
            .unwrap();
        fs::remove_dir_all(&first).unwrap();

        let engine = engine_in(&config, Arc::default());
        let info = serde_json::to_value(engine.app_start().await.unwrap()).unwrap();
        assert_eq!(info["brain"], Value::Null);
        let info = engine.brain_setup(text(&second)).await.unwrap();
        assert_eq!(info.brain.unwrap().root, text(&second));
        assert_eq!(location_of(&engine), text(&second));
    }

    #[tokio::test]
    async fn location_setup_changes_nothing_in_a_folder_with_notes() {
        let (dir, config) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(dir.path(), "Old/Mine.md", b"mine\n");
        let before = contents(dir.path());
        let engine = engine_in(&config, Arc::default());
        let info = engine.brain_setup(text(dir.path())).await.unwrap();
        assert_eq!(info.brain.unwrap().notes, 1);
        assert_eq!(contents(dir.path()), before);
    }

    #[tokio::test]
    async fn location_is_read_from_the_old_setting() {
        let (dir, config) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(dir.path(), "N.md", b"n\n");
        let file = config.path().join("settings.json");
        let old = json!({
            "recent_vaults": [text(dir.path())],
            "last_vault": text(dir.path()),
            "vault_parent": "C:\\Knowledge",
        });
        fs::write(&file, old.to_string()).unwrap();
        let engine = engine_in(&config, Arc::default());
        let info = engine.app_start().await.unwrap();
        assert_eq!(info.brain.unwrap().root, text(dir.path()));
        engine.agent_access_set(&user(), false).unwrap();
        let saved: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(saved["location"], text(dir.path()));
        for dropped in ["recent_vaults", "last_vault", "vault_parent"] {
            assert_eq!(saved.get(dropped), None, "{dropped}");
        }
    }

    #[tokio::test]
    async fn location_move_copies_switches_and_is_undone() {
        let (dir, _config, sink, engine, old) = brain().await;
        let past = SystemTime::now() - Duration::from_secs(90 * 24 * 3600);
        let note = fs::File::options()
            .write(true)
            .open(old.join("Notes/Deep/M.md"))
            .unwrap();
        note.set_modified(past).unwrap();
        drop(note);
        let waiting = engine
            .request_submit(NewRequest {
                text: "later".into(),
                ..Default::default()
            })
            .unwrap()
            .id;
        let before = contents(&old);
        let new = dir.path().join("deeper").join("new");

        let info = engine.brain_move(&user(), text(&new).into()).await.unwrap();
        assert_eq!(info.brain.unwrap().root, text(&new));
        assert_eq!(location_of(&engine), text(&new));
        assert_eq!(contents(&new), before);
        assert_eq!(contents(&old), before);
        let modified = |root: &Path| {
            fs::metadata(root.join("Notes/Deep/M.md"))
                .unwrap()
                .modified()
                .unwrap()
        };
        assert_eq!(modified(&new), modified(&old));
        let files = before.values().filter(|v| v.is_some()).count();
        assert!(sink.0.lock().unwrap().contains(&(
            "brain-move".into(),
            json!({ "done": files, "total": files })
        )));
        assert_eq!(moves(&engine).len(), 1);
        assert_eq!(engine.history_versions("N.md").unwrap().len(), 2);
        assert_eq!(engine.requests_list(10).unwrap()[0].id, waiting);
        assert_eq!(engine.request_get(waiting).unwrap().state, State::Waiting);

        let rows = engine.history_requests(10).unwrap();
        let entry = rows.iter().find(|r| r.text == "Moved the second brain");
        let outcome = engine
            .history_undo_request(&user(), entry.unwrap().id.0)
            .unwrap();
        assert!(outcome.conflicts.is_empty());
        assert_eq!(location_of(&engine), text(&old));
        assert_eq!(engine.app_info().unwrap().brain.unwrap().root, text(&old));
        assert_eq!(engine.history_versions("N.md").unwrap().len(), 2);
        assert_eq!(engine.requests_list(10).unwrap()[0].id, waiting);
        // The copy stays.
        assert_eq!(contents(&new), before);

        // The waiting request runs as before.
        engine.start_requests();
        for _ in 0..2000 {
            if engine.request_get(waiting).unwrap().state != State::Waiting
                && engine.request_get(waiting).unwrap().state != State::Running
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(engine.request_get(waiting).unwrap().state, State::Done);
    }

    #[tokio::test]
    async fn location_two_moves_are_two_entries_and_the_folder_stays_usable() {
        let (dir, _config, _sink, engine, old) = brain().await;
        let (b, c) = (dir.path().join("b"), dir.path().join("c"));
        fs::create_dir(&b).unwrap();
        engine.brain_move(&user(), text(&b).into()).await.unwrap();
        engine.note_save(&user(), "N.md", "three\n", None).unwrap();
        engine.brain_move(&user(), text(&c).into()).await.unwrap();
        assert_eq!(moves(&engine).len(), 2);
        assert_eq!(fs::read_to_string(c.join("N.md")).unwrap(), "three\n");
        assert_eq!(fs::read_to_string(old.join("N.md")).unwrap(), "two\n");
    }

    #[tokio::test]
    async fn location_move_into_an_unfit_target_changes_nothing() {
        let (dir, _config, _sink, engine, old) = brain().await;
        let full = dir.path().join("full");
        write(&full, "keep.txt", b"keep");
        let file = dir.path().join("file");
        fs::write(&file, "x").unwrap();
        let before = contents(dir.path());
        for target in [
            full.clone(),
            file,
            old.clone(),
            old.join("inside"),
            dir.path().to_path_buf(),
            PathBuf::from("relative"),
        ] {
            let refused = engine.brain_move(&user(), text(&target).into()).await;
            assert!(refused.is_err(), "{target:?}");
        }
        assert_eq!(contents(dir.path()), before);
        assert_eq!(location_of(&engine), text(&old));
        assert!(moves(&engine).is_empty());
        engine.note_save(&user(), "N.md", "three\n", None).unwrap();
    }

    /// The old location is in use, complete, with its history, and nothing was left behind.
    fn untouched(
        engine: &Engine,
        old: &Path,
        before: &BTreeMap<PathBuf, Option<Vec<u8>>>,
        error: &AppError,
    ) {
        assert!(
            error.message.starts_with(&format!(
                "The second brain was not moved and is still in {}.",
                old.display()
            )),
            "{error}"
        );
        assert_eq!(&contents(old), before);
        assert_eq!(location_of(engine), text(old));
        assert!(moves(engine).is_empty());
        assert_eq!(engine.history_versions("N.md").unwrap().len(), 2);
        assert_eq!(engine.requests_list(10).unwrap().len(), 1);
        engine.note_save(&user(), "N.md", "three\n", None).unwrap();
    }

    fn submit(engine: &Engine) {
        engine
            .request_submit(NewRequest {
                text: "later".into(),
                ..Default::default()
            })
            .unwrap();
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn location_move_failing_partway_removes_the_copy() {
        use std::os::windows::fs::OpenOptionsExt;
        let (dir, _config, _sink, engine, old) = brain().await;
        submit(&engine);
        // Sorts last, so that the others are copied before it fails.
        write(&old, "zz.bin", b"held");
        let before = contents(&old);
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(old.join("zz.bin"))
            .unwrap();
        let empty = dir.path().join("empty");
        fs::create_dir(&empty).unwrap();
        for target in [dir.path().join("a").join("b"), empty.clone()] {
            let error = engine
                .brain_move(&user(), text(&target).into())
                .await
                .unwrap_err();
            assert!(error.message.contains("zz.bin"), "{error}");
        }
        drop(held);
        assert!(!dir.path().join("a").exists());
        assert!(is_empty(&empty).unwrap());
        let error = AppError::new(
            "io",
            format!(
                "The second brain was not moved and is still in {}.",
                old.display()
            ),
        );
        untouched(&engine, &old, &before, &error);
    }

    #[tokio::test]
    async fn location_move_failing_at_the_switch_puts_history_and_requests_back() {
        let (dir, config, _sink, engine, old) = brain().await;
        submit(&engine);
        let before = contents(&old);
        // The settings cannot be saved while a folder has the name of their temp file.
        let block = config
            .path()
            .join(format!("settings.json.{}.tmp", std::process::id()));
        fs::create_dir(&block).unwrap();
        let new = dir.path().join("new");
        let error = engine
            .brain_move(&user(), text(&new).into())
            .await
            .unwrap_err();
        fs::remove_dir(&block).unwrap();
        assert!(!new.exists());
        untouched(&engine, &old, &before, &error);
    }

    #[tokio::test]
    async fn location_move_is_not_undone_without_the_old_folder() {
        let (dir, _config, _sink, engine, old) = brain().await;
        let new = dir.path().join("new");
        engine.brain_move(&user(), text(&new).into()).await.unwrap();
        let row = moves(&engine)[0].id.0;
        fs::rename(&old, dir.path().join("renamed")).unwrap();
        for _ in 0..2 {
            let error = engine.history_undo_change(&user(), row).unwrap_err();
            assert!(error.message.contains("cannot be undone"), "{error}");
            assert_eq!(location_of(&engine), text(&new));
            assert_eq!(engine.app_info().unwrap().brain.unwrap().root, text(&new));
            // Emptied is as good as gone.
            fs::create_dir_all(&old).unwrap();
        }
        assert!(moves(&engine)[0].undone_by.is_none());
    }

    #[tokio::test]
    async fn location_only_the_owner_undoes_a_move() {
        let (dir, _config, _sink, engine, _old) = brain().await;
        let new = dir.path().join("new");
        engine.brain_move(&user(), text(&new).into()).await.unwrap();
        let other = ChangeCtx {
            origin: crate::changes::Origin::Agent(agent_kit::AgentName::new("Helper")),
            ..user()
        };
        let row = moves(&engine)[0].id.0;
        assert!(engine.history_undo_change(&other, row).is_err());
        assert_eq!(location_of(&engine), text(&new));
    }

    #[tokio::test]
    async fn location_override_is_for_one_run_of_a_debug_build() {
        let value = || Some(OsString::from("C:\\Sample"));
        assert_eq!(override_location(value(), false), None);
        assert_eq!(override_location(Some(OsString::new()), true), None);
        assert_eq!(override_location(value(), true), Some("C:\\Sample".into()));

        let (dir, config, _sink, engine, old) = brain().await;
        drop(engine);
        let sample = dir.path().join("sample");
        write(&sample, "S.md", b"s\n");
        let saved = fs::read_to_string(config.path().join("settings.json")).unwrap();
        let engine = engine_in(&config, Arc::default()).with_location_override(sample.clone());
        let info = engine.app_start().await.unwrap();
        assert_eq!(info.brain.unwrap().root, text(&sample));
        assert_eq!(location_of(&engine), text(&old));
        let refused = engine
            .brain_move(&user(), text(&dir.path().join("new")).into())
            .await;
        assert!(refused.unwrap_err().message.contains(LOCATION_ENV));
        assert_eq!(
            fs::read_to_string(config.path().join("settings.json")).unwrap(),
            saved
        );
    }

    #[tokio::test]
    async fn location_is_closed_to_every_operation_while_it_moves() {
        let (_dir, _config, _sink, engine, _old) = brain().await;
        let switching = engine.switching().unwrap();
        assert_eq!(engine.note_read("N.md").unwrap_err().kind, "vault_gone");
        let request = NewRequest {
            text: "now".into(),
            ..Default::default()
        };
        assert_eq!(
            engine.request_submit(request).unwrap_err().kind,
            "vault_gone"
        );
        assert!(engine.switching().is_err());
        drop(switching);
        engine.note_read("N.md").unwrap();
    }
}
