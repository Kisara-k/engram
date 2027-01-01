//! History: what the journals hold, and undo, restore, conflict resolution and erasing. The journal
//! decides what an undo writes; the appliers here write it, without recording, under the engine's
//! write lock. Ids of settings changes and their requests are negative (see `changes`).

use super::items::merged_canvas;
use super::settings::as_object;
use super::{Engine, SettingsChanged};
use crate::changes::{ChangeCtx, FOUND, JournalLog, is_app};
use crate::error::{AppError, Result};
use crate::look;
use crate::notes::Workspace;
use crate::settings::Settings;
use crate::vault::{self, ItemKind};
use agent_kit::history::{
    self, Applier, ChangeId, ChangeRow, Conflict, Filter, Journal, Keep, Merge, RequestId,
    RequestRow, Target, UndoOutcome,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::Path;

/// Which changes to list. Everything is optional.
#[derive(Debug, Default, Deserialize)]
pub struct HistoryQuery {
    pub request: Option<i64>,
    pub target: Option<Target>,
    /// Only changes listed after this one (paging, newest first).
    pub before: Option<i64>,
    pub limit: Option<usize>,
}

/// One earlier text of a note.
#[derive(Debug, Clone, Serialize)]
pub struct NoteVersion {
    pub change: i64,
    pub at: String,
    pub origin: history::Origin,
    pub label: String,
    /// `None` when the text was erased.
    pub content: Option<String>,
    pub erased: bool,
    /// The text was found on disk before a change: who wrote it is not known.
    pub found: bool,
}

/// An app journal row as callers see it, with negative ids.
fn app_row(mut row: ChangeRow) -> ChangeRow {
    row.id.0 = -row.id.0;
    row.request = row.request.map(|r| RequestId(-r.0));
    let flip = |id: ChangeId| ChangeId(-id.0);
    row.undoes = row.undoes.map(flip);
    row.undone_by = row.undone_by.map(flip);
    row.depends_on = row.depends_on.map(flip);
    row
}

fn app_outcome(mut outcome: UndoOutcome) -> UndoOutcome {
    outcome.request = RequestId(-outcome.request.0);
    for id in &mut outcome.undone {
        id.0 = -id.0;
    }
    for conflict in &mut outcome.conflicts {
        conflict.change.0 = -conflict.change.0;
    }
    outcome
}

/// Writes notes and folders for an undo.
struct VaultApplier<'a>(RefCell<&'a mut Workspace>);

impl Applier for VaultApplier<'_> {
    fn current(&self, target: &Target) -> std::result::Result<Option<String>, String> {
        self.0
            .borrow()
            .content_of(&target.kind, &target.id)
            .map_err(|e| e.message)
    }

    fn apply(&self, target: &Target, content: Option<&str>) -> std::result::Result<(), String> {
        let merged = content
            .filter(|_| is_canvas(target))
            .and_then(merged_canvas);
        self.0
            .borrow_mut()
            .put_back(&target.kind, &target.id, merged.as_deref().or(content))
            .map_err(|e| e.message)
    }

    fn rename(&self, from: &Target, to: &Target) -> std::result::Result<(), String> {
        self.0
            .borrow_mut()
            .move_back(&from.kind, &from.id, &to.id)
            .map_err(|e| e.message)
    }

    /// A canvas merges card by card; a note line by line.
    fn merge(&self, target: &Target) -> Merge {
        if is_canvas(target) {
            Merge::Items
        } else {
            Merge::Lines
        }
    }
}

fn is_canvas(target: &Target) -> bool {
    target.kind == "note" && vault::item_kind(&target.id) == Some(ItemKind::Canvas)
}

/// Writes settings fields for an undo. A field's content is its JSON text.
struct SettingsApplier<'a> {
    dir: &'a Path,
    look: &'a theme_kit::Store,
    settings: RefCell<&'a mut Option<Settings>>,
    changed: RefCell<Vec<String>>,
    relocate: &'a Relocate<'a>,
}

/// Switches to the folder an undone move names, and calls `save` to keep it; nothing has changed
/// when it fails.
type Relocate<'a> = dyn Fn(Option<&str>, Option<&str>, &dyn Fn() -> Result<()>) -> Result<()> + 'a;

impl SettingsApplier<'_> {
    fn fields(&self) -> std::result::Result<serde_json::Map<String, Value>, String> {
        let settings = self.settings.borrow();
        match settings.as_ref().map(as_object) {
            Some(Ok(map)) => Ok(map),
            _ => Err("The settings could not be read.".into()),
        }
    }
}

impl Applier for SettingsApplier<'_> {
    fn current(&self, target: &Target) -> std::result::Result<Option<String>, String> {
        Ok(self.fields()?.get(&target.id).map(Value::to_string))
    }

    fn apply(&self, target: &Target, content: Option<&str>) -> std::result::Result<(), String> {
        let gone = || format!("The setting {} no longer exists.", target.id);
        let mut fields = self.fields()?;
        let (Some(content), true) = (content, fields.contains_key(&target.id)) else {
            return Err(gone());
        };
        let unfit = |_| "The earlier value no longer fits this setting.".to_string();
        fields.insert(
            target.id.clone(),
            serde_json::from_str(content).map_err(unfit)?,
        );
        let held = self.settings.borrow().clone().unwrap_or_default();
        let new: Settings = serde_json::from_value(Value::Object(fields)).map_err(unfit)?;
        let save = || new.save(self.dir);
        if target.id == "location" {
            (self.relocate)(held.location.as_deref(), new.location.as_deref(), &save)
        } else if target.id == "appearance" {
            look::change(self.look, &held.appearance, &new.appearance)
        } else {
            save()
        }
        .map_err(|e| e.message)?;
        **self.settings.borrow_mut() = Some(new);
        self.changed.borrow_mut().push(target.id.clone());
        Ok(())
    }

    fn rename(&self, _from: &Target, _to: &Target) -> std::result::Result<(), String> {
        Err("A setting cannot be renamed.".into())
    }

    fn merge(&self, target: &Target) -> Merge {
        match self.fields().ok().as_ref().and_then(|f| f.get(&target.id)) {
            Some(Value::Object(_)) => Merge::Fields,
            _ => Merge::Lines,
        }
    }
}

impl Engine {
    fn journals(&self) -> Result<&JournalLog> {
        self.inner
            .log
            .history()
            .ok_or_else(|| AppError::new("history", "No history is kept."))
    }

    /// Tells listeners the journal grew, when there is a journal.
    pub(super) fn history_changed(&self) {
        if self.inner.log.history().is_some() {
            self.emit("history-changed", json!({}));
        }
    }

    /// Runs an action that writes several things as one request, so it can be undone whole. An
    /// action that already belongs to a request stays in it.
    pub(super) fn grouped<T>(
        &self,
        ctx: &ChangeCtx,
        text: &str,
        action: impl FnOnce(&ChangeCtx) -> Result<T>,
    ) -> Result<T> {
        let journals = self.inner.log.history().filter(|_| ctx.request.is_none());
        // Without an open vault the action itself reports that.
        let Some((journals, id)) =
            journals.and_then(|j| j.begin_request(ctx.origin, text).ok().map(|id| (j, id)))
        else {
            return action(ctx);
        };
        let outcome = action(&ChangeCtx {
            request: Some(id),
            ..ctx.clone()
        });
        journals.end_request(id, outcome.as_ref().err().map(|e| e.message.as_str()));
        self.history_changed();
        outcome
    }

    /// The journals to read: the vault's when one is open, and the settings'.
    fn readable(&self) -> Result<Vec<(bool, std::sync::Arc<Journal>)>> {
        let journals = self.journals()?;
        let mut out = vec![(true, journals.app()?)];
        if let Ok(vault) = journals.vault() {
            out.push((false, vault));
        }
        Ok(out)
    }

    /// Requests that changed something, newest first.
    pub fn history_requests(&self, limit: usize) -> Result<Vec<RequestRow>> {
        let mut out = Vec::new();
        for (app, journal) in self.readable()? {
            out.extend(
                journal
                    .requests(usize::MAX)?
                    .into_iter()
                    .filter_map(|mut row| {
                        if app {
                            row.id = RequestId(-row.id.0);
                        }
                        (row.changes > 0).then_some(row)
                    }),
            );
        }
        out.sort_by(|a, b| (&b.at, b.id.0.abs()).cmp(&(&a.at, a.id.0.abs())));
        out.truncate(limit);
        Ok(out)
    }

    /// Recorded changes, newest first, without their texts.
    pub fn history_changes(&self, query: &HistoryQuery) -> Result<Vec<ChangeRow>> {
        let mut out = Vec::new();
        for (app, journal) in self.readable()? {
            if query.request.is_some_and(|r| is_app(r) != app)
                || query
                    .target
                    .as_ref()
                    .is_some_and(|t| (t.kind == "setting") != app)
            {
                continue;
            }
            let rows = journal.list(Filter {
                request: query.request.map(|r| RequestId(r.abs())),
                target: query.target.clone(),
                before: None,
                limit: None,
            })?;
            out.extend(
                rows.into_iter()
                    .filter(|r| !(r.label == FOUND && r.origin == history::Origin::AppAi))
                    .map(|r| if app { app_row(r) } else { r }),
            );
        }
        out.sort_by(|a, b| (&b.at, b.id.0.abs()).cmp(&(&a.at, a.id.0.abs())));
        if let Some(before) = query.before {
            let at = out.iter().position(|r| r.id.0 == before);
            out.drain(..at.map_or(out.len(), |i| i + 1));
        }
        out.truncate(query.limit.unwrap_or(usize::MAX));
        Ok(out)
    }

    /// The texts a note has had, newest first (the first is usually the present one).
    pub fn history_versions(&self, path: &str) -> Result<Vec<NoteVersion>> {
        let journal = self.journals()?.vault()?;
        let mut out: Vec<NoteVersion> = Vec::new();
        // Oldest first, so that a repeated text (a rename) keeps the change that wrote it.
        for v in journal
            .versions(&Target::new("note", path))?
            .into_iter()
            .rev()
        {
            let repeated = out.last().is_some_and(|last| last.content == v.content);
            if (v.content.is_none() && !v.erased) || (repeated && !v.erased) {
                continue;
            }
            out.push(NoteVersion {
                change: v.change.0,
                at: v.at,
                origin: v.origin,
                found: v.label == FOUND && v.origin == history::Origin::AppAi,
                label: v.label,
                content: v.content,
                erased: v.erased,
            });
        }
        out.reverse();
        Ok(out)
    }

    /// Runs a journal operation on the vault under the write lock, then reports what it wrote.
    fn on_vault<T>(
        &self,
        operation: impl FnOnce(&Journal, &dyn Applier) -> history::Result<T>,
    ) -> Result<T> {
        let journals = self.journals()?;
        let outcome = self.write(|ws| {
            let journal = journals.vault()?;
            let outcome = operation(&journal, &VaultApplier(RefCell::new(&mut *ws)));
            ws.index.resolve_names();
            Ok(outcome?)
        });
        self.history_changed();
        outcome
    }

    /// The same for settings.
    fn on_settings<T>(
        &self,
        origin: history::Origin,
        operation: impl FnOnce(&Journal, &dyn Applier) -> history::Result<T>,
    ) -> Result<T> {
        let journal = self.journals()?.app()?;
        let kinds = self.settings()?.kinds;
        let moved = RefCell::new(None);
        let relocate = |from: Option<&str>, to: Option<&str>, save: &dyn Fn() -> Result<()>| {
            if origin != history::Origin::User {
                return Err(AppError::invalid(
                    "Only the owner can move the second brain, in Engram.",
                ));
            }
            *moved.borrow_mut() = Some(self.move_back_to(from, to, kinds.clone(), save)?);
            Ok(())
        };
        let (outcome, fields) = {
            let mut guard = self.inner.settings.lock().unwrap();
            *guard = Some(self.with_look(guard.as_ref()));
            let applier = SettingsApplier {
                dir: &self.inner.config_dir,
                look: &self.inner.look,
                settings: RefCell::new(&mut guard),
                changed: RefCell::default(),
                relocate: &relocate,
            };
            let outcome = operation(&journal, &applier);
            (outcome, applier.changed.into_inner())
        };
        if !fields.is_empty() {
            self.follow_kinds(&fields)?;
            self.emit(
                "settings-changed",
                SettingsChanged {
                    fields,
                    source: "app",
                },
            );
        }
        // After the settings lock is released: listeners read the settings.
        if let Some(requests) = moved.into_inner() {
            self.announce_move(&requests);
        }
        self.history_changed();
        Ok(outcome?)
    }

    pub fn history_undo_change(&self, ctx: &ChangeCtx, id: i64) -> Result<UndoOutcome> {
        let origin = ctx.origin;
        let change = ChangeId(id.abs());
        if is_app(id) {
            self.on_settings(origin, |j, a| j.undo_change(change, origin, a))
                .map(app_outcome)
        } else {
            self.on_vault(|j, a| j.undo_change(change, origin, a))
        }
    }

    pub fn history_undo_request(&self, ctx: &ChangeCtx, id: i64) -> Result<UndoOutcome> {
        let origin = ctx.origin;
        let request = RequestId(id.abs());
        if is_app(id) {
            self.on_settings(origin, |j, a| j.undo_request(request, origin, a))
                .map(app_outcome)
        } else {
            self.on_vault(|j, a| j.undo_request(request, origin, a))
        }
    }

    /// Undoes several changes; settings and vault changes each as their own request.
    pub fn history_undo_some(&self, ctx: &ChangeCtx, ids: &[i64]) -> Result<UndoOutcome> {
        let origin = ctx.origin;
        let of = |app: bool| -> Vec<ChangeId> {
            ids.iter()
                .filter(|id| is_app(**id) == app)
                .map(|id| ChangeId(id.abs()))
                .collect()
        };
        let (vault, settings) = (of(false), of(true));
        let done = (!vault.is_empty())
            .then(|| self.on_vault(|j, a| j.undo_some(&vault, origin, a)))
            .transpose()?;
        let set = (!settings.is_empty())
            .then(|| {
                self.on_settings(origin, |j, a| j.undo_some(&settings, origin, a))
                    .map(app_outcome)
            })
            .transpose()?;
        match (done, set) {
            (Some(mut vault), Some(settings)) => {
                vault.undone.extend(settings.undone);
                vault.conflicts.extend(settings.conflicts);
                Ok(vault)
            }
            (Some(outcome), None) | (None, Some(outcome)) => Ok(outcome),
            (None, None) => Err(AppError::invalid("Choose a change to undo.")),
        }
    }

    /// Brings an earlier text of a note back, as a new change.
    pub fn history_restore(&self, ctx: &ChangeCtx, path: &str, change: i64) -> Result<UndoOutcome> {
        let origin = ctx.origin;
        let target = Target::new("note", path);
        self.on_vault(|j, a| j.restore(&target, ChangeId(change), origin, a))
    }

    /// Settles a conflict an undo reported; `keep_current` leaves what is there now.
    pub fn history_resolve(
        &self,
        ctx: &ChangeCtx,
        mut conflict: Conflict,
        keep_current: bool,
    ) -> Result<()> {
        let origin = ctx.origin;
        let app = is_app(conflict.change.0);
        conflict.change.0 = conflict.change.0.abs();
        let keep = if keep_current {
            Keep::Current
        } else {
            Keep::Wanted
        };
        if app {
            self.on_settings(origin, |j, a| j.resolve(&conflict, keep, origin, a))
        } else {
            self.on_vault(|j, a| j.resolve(&conflict, keep, origin, a))
        }
    }

    /// Removes a recorded change's texts for good. The note or setting itself stays as it is.
    pub fn history_erase(&self, change: i64, confirmed: bool) -> Result<()> {
        if !confirmed {
            return Err(AppError::invalid(
                "Erasing cannot be undone and has to be confirmed.",
            ));
        }
        self.journals()?
            .journal(is_app(change))?
            .erase(ChangeId(change.abs()))?;
        self.history_changed();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::Origin;
    use crate::engine::{EventSink, SettingsPatch};
    use agent_kit::AgentName;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Sink(Mutex<Vec<(String, Value)>>);

    impl EventSink for Sink {
        fn emit(&self, name: &str, payload: Value) {
            self.0.lock().unwrap().push((name.to_string(), payload));
        }
    }

    impl Sink {
        /// The events the engine sent for its own writes since the last call.
        fn take(&self) -> Vec<(String, Value)> {
            std::mem::take(&mut *self.0.lock().unwrap())
                .into_iter()
                .filter(|(_, payload)| payload["source"] != "disk")
                .collect()
        }
    }

    struct Fixture {
        engine: Engine,
        events: Arc<Sink>,
        vault: tempfile::TempDir,
        config: tempfile::TempDir,
    }

    impl Fixture {
        async fn new(notes: &[(&str, &str)]) -> Fixture {
            let vault = tempfile::tempdir().unwrap();
            let config = tempfile::tempdir().unwrap();
            for (path, content) in notes {
                let path = vault.path().join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, content).unwrap();
            }
            let events = Arc::new(Sink::default());
            let engine = Engine::new(
                config.path().to_path_buf(),
                "engram-history-test",
                events.clone(),
                Arc::new(JournalLog::new(config.path().to_path_buf())),
            );
            engine
                .vault_open(&user(), vault.path().to_str().unwrap())
                .await
                .unwrap();
            events.take();
            Fixture {
                engine,
                events,
                vault,
                config,
            }
        }

        fn read(&self, path: &str) -> Option<String> {
            fs::read_to_string(self.vault.path().join(path)).ok()
        }

        /// An edit by the assistant: no autosave joins it to another row.
        fn edit(&self, path: &str, content: &str) -> i64 {
            self.engine
                .note_save(&assistant(), path, content, None)
                .unwrap();
            self.rows(path)[0].id.0
        }

        fn rows(&self, path: &str) -> Vec<ChangeRow> {
            self.engine
                .history_changes(&HistoryQuery {
                    target: Some(Target::new("note", path)),
                    ..Default::default()
                })
                .unwrap()
        }

        fn all(&self) -> Vec<ChangeRow> {
            self.engine
                .history_changes(&HistoryQuery::default())
                .unwrap()
        }

        fn request(&self, text: &str) -> RequestRow {
            let requests = self.engine.history_requests(100).unwrap();
            let found = requests.iter().find(|r| r.text == text);
            found
                .unwrap_or_else(|| panic!("no request {text}: {requests:?}"))
                .clone()
        }

        fn files(&self) -> Vec<String> {
            fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
                for entry in fs::read_dir(dir).unwrap() {
                    let path: PathBuf = entry.unwrap().path();
                    if path.is_dir() {
                        walk(root, &path, out);
                    } else {
                        let rel = path.strip_prefix(root).unwrap();
                        out.push(rel.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
            let mut out = Vec::new();
            walk(self.vault.path(), self.vault.path(), &mut out);
            out.sort();
            out
        }
    }

    fn user() -> ChangeCtx {
        ChangeCtx::user("Edit")
    }

    fn assistant() -> ChangeCtx {
        ChangeCtx {
            origin: Origin::AppAi,
            ..ChangeCtx::user("Edit by AI")
        }
    }

    #[tokio::test]
    async fn history_records_every_change_outside_the_vault() {
        let f = Fixture::new(&[("A.md", "[[B]]"), ("B.md", "b"), ("S.md", "s\n")]).await;
        let e = &f.engine;
        e.note_create(
            &ChangeCtx::user("Create note"),
            "",
            "New",
            None,
            Some("n".into()),
        )
        .unwrap();
        e.note_save(&ChangeCtx::user("Save note"), "S.md", "s2\n", None)
            .unwrap();
        e.note_append(&assistant(), "S.md", "more").unwrap();
        e.note_rename(&ChangeCtx::user("Rename note"), "B.md", "C.md")
            .unwrap();
        e.note_delete(&ChangeCtx::user("Delete note"), "New.md")
            .unwrap();
        e.folder_create(&user(), "Box").unwrap();
        e.folder_rename(&user(), "Box", "Crate").unwrap();
        e.folder_delete(&user(), "Crate").unwrap();
        e.agent_access_set(&ChangeCtx::user("Change settings"), false)
            .unwrap();

        let rows = f.all();
        assert!(rows.iter().all(|r| !r.at.is_empty()));
        let has = |label: &str, kind: &str, id: &str, origin: history::Origin| {
            rows.iter().any(|r| {
                r.label == label && r.target == Target::new(kind, id) && r.origin == origin
            })
        };
        let me = history::Origin::User;
        for (label, kind, id) in [
            ("Create note", "note", "New.md"),
            ("Save note", "note", "S.md"),
            ("Rename note", "note", "C.md"),
            ("Rename note", "note", "A.md"),
            ("Delete note", "note", "New.md"),
            ("Edit", "folder", "Crate"),
            ("Change settings", "setting", "agent_access"),
        ] {
            assert!(has(label, kind, id, me), "{label} {kind} {id}: {rows:?}");
        }
        assert!(has("Edit by AI", "note", "S.md", history::Origin::AppAi));
        // Opening is not a change.
        assert!(!rows.iter().any(|r| r.target.id == "location"));
        // The text a note had before the first change is a version, not activity.
        assert!(!rows.iter().any(|r| r.label == FOUND));

        assert_eq!(f.request("Renamed B to C").changes, 2);
        assert_eq!(f.request("Renamed folder Box to Crate").changes, 1);
        assert_eq!(f.request("Removed folder Crate").changes, 1);
        assert!(f.events.take().iter().any(|(n, _)| n == "history-changed"));

        assert!(f.config.path().join("history.db").is_file());
        assert_eq!(
            fs::read_dir(f.config.path().join("vaults"))
                .unwrap()
                .count(),
            1
        );
        assert_eq!(f.files(), [".trash/New.md", "A.md", "C.md", "S.md"]);
    }

    #[tokio::test]
    async fn history_undo_keeps_later_edits() {
        let f = Fixture::new(&[("N.md", "one\ntwo\n")]).await;
        let e = &f.engine;
        let added = f.edit("N.md", "one\nadded\ntwo\n");
        f.edit("N.md", "one\nadded\nbeside\ntwo\n");
        f.events.take();

        let outcome = e.history_undo_change(&user(), added).unwrap();
        assert!(outcome.conflicts.is_empty());
        assert_eq!(f.read("N.md").unwrap(), "one\nbeside\ntwo\n");
        // Unlike the user's own save, an undo names the note, so the open editor reloads.
        assert!(f.events.take().contains(&(
            "vault-changed".into(),
            json!({ "paths": ["N.md"], "full": false, "source": "app" })
        )));
        let undone = f.rows("N.md").into_iter().find(|r| r.id.0 == added);
        assert!(undone.unwrap().undone_by.is_some());
    }

    #[tokio::test]
    async fn history_overlapping_edit_is_a_conflict_settled_either_way() {
        let f = Fixture::new(&[("K.md", "start\n"), ("W.md", "start\n")]).await;
        let e = &f.engine;
        for (path, keep_current, result) in [("K.md", true, "third\n"), ("W.md", false, "start\n")]
        {
            let first = f.edit(path, "second\n");
            f.edit(path, "third\n");
            let outcome = e.history_undo_change(&user(), first).unwrap();
            assert!(outcome.undone.is_empty());
            let conflict = outcome.conflicts[0].clone();
            assert_eq!(conflict.current.as_deref(), Some("third\n"));
            assert_eq!(conflict.wanted.as_deref(), Some("start\n"));
            assert_eq!(f.read(path).unwrap(), "third\n");

            e.history_resolve(&user(), conflict, keep_current).unwrap();
            assert_eq!(f.read(path).unwrap(), result);
            let row = f.rows(path).into_iter().find(|r| r.id.0 == first);
            assert!(row.unwrap().undone_by.is_some());
        }
    }

    #[tokio::test]
    async fn history_undo_brings_back_a_rename_a_delete_and_a_creation() {
        let f = Fixture::new(&[("A.md", "see [[B]]"), ("B.md", "b"), ("D.md", "d")]).await;
        let e = &f.engine;

        e.note_rename(&user(), "B.md", "C.md").unwrap();
        e.history_undo_request(&user(), f.request("Renamed B to C").id.0)
            .unwrap();
        assert_eq!(f.read("B.md").as_deref(), Some("b"));
        assert_eq!(f.read("C.md"), None);
        assert_eq!(f.read("A.md").as_deref(), Some("see [[B]]"));
        assert_eq!(e.note_read("B.md").unwrap().content, "b");

        e.note_delete(&user(), "D.md").unwrap();
        e.history_undo_change(&user(), f.rows("D.md")[0].id.0)
            .unwrap();
        assert_eq!(f.read("D.md").as_deref(), Some("d"));
        assert_eq!(e.note_read("D.md").unwrap().content, "d");

        e.note_create(&user(), "", "E", None, Some("e".into()))
            .unwrap();
        e.history_undo_change(&user(), f.rows("E.md")[0].id.0)
            .unwrap();
        assert_eq!(f.read("E.md"), None);
        assert_eq!(f.read(".trash/E.md").as_deref(), Some("e"));
        assert!(e.note_read("E.md").is_err());
    }

    #[tokio::test]
    async fn history_a_deleted_note_comes_back_by_its_request() {
        let text = "---\ntags: [x]\n---\nsee [[B]]\n";
        let f = Fixture::new(&[("In/A.md", text), ("B.md", "b"), ("C.md", "to [[A]]")]).await;
        let e = &f.engine;
        f.edit("In/A.md", &format!("{text}typed\n"));
        let request = e.note_delete(&user(), "In/A.md").unwrap().unwrap();
        assert!(e.note_read("In/A.md").is_err());

        e.history_undo_request(&user(), request).unwrap();
        // What was typed just before stays: it is a change of its own.
        let back = format!("{text}typed\n");
        assert_eq!(f.read("In/A.md").as_deref(), Some(back.as_str()));
        assert_eq!(e.note_read("In/A.md").unwrap().content, back);
        // A second time does nothing.
        let again = e.history_undo_request(&user(), request);
        assert!(again.is_err() || again.unwrap().undone.is_empty());
        assert_eq!(f.read("In/A.md").as_deref(), Some(back.as_str()));

        // Another note has the name by now: it is not written over.
        let request = e.note_delete(&user(), "B.md").unwrap().unwrap();
        e.note_create(&user(), "", "B", None, Some("new".into()))
            .unwrap();
        let outcome = e.history_undo_request(&user(), request).unwrap();
        assert!(outcome.undone.is_empty() && outcome.conflicts.len() == 1);
        assert_eq!(f.read("B.md").as_deref(), Some("new"));
    }

    #[tokio::test]
    async fn history_a_change_of_its_own_is_taken_back_without_what_was_typed() {
        let f = Fixture::new(&[("A.md", "start\n")]).await;
        let e = &f.engine;
        e.note_save(&user(), "A.md", "Typed about B\n", None)
            .unwrap();
        let hash = e.note_read("A.md").unwrap().hash;
        let linked = |hash: &str| {
            e.note_change(
                &user(),
                "A.md",
                "Typed about [[B]]\n",
                hash,
                "Linked B in A",
            )
        };
        let request = linked(&hash).unwrap().unwrap();
        assert!(linked(&hash).is_err(), "the text is another by now");
        e.note_save(&user(), "A.md", "Typed about [[B]]\nmore\n", None)
            .unwrap();

        let outcome = e.history_undo_request(&user(), request).unwrap();
        assert!(outcome.conflicts.is_empty());
        assert_eq!(f.read("A.md").as_deref(), Some("Typed about B\nmore\n"));
    }

    #[tokio::test]
    async fn history_a_restored_version_is_taken_back() {
        let f = Fixture::new(&[("A.md", "first\n")]).await;
        let e = &f.engine;
        f.edit("A.md", "second\n");
        let first = e.history_versions("A.md").unwrap()[1].change;
        let request = e.history_restore(&user(), "A.md", first).unwrap().request;
        assert_eq!(f.read("A.md").as_deref(), Some("first\n"));
        e.history_undo_request(&user(), request.0).unwrap();
        assert_eq!(f.read("A.md").as_deref(), Some("second\n"));
    }

    #[tokio::test]
    async fn history_undo_of_an_undo_restores_the_request() {
        let f = Fixture::new(&[("A.md", "see [[B]]"), ("B.md", "self [[B]]")]).await;
        let e = &f.engine;
        e.note_rename(&user(), "B.md", "C.md").unwrap();
        let after = (f.read("A.md"), f.read("C.md"));
        let renamed = f.request("Renamed B to C");

        let undo = e.history_undo_request(&user(), renamed.id.0).unwrap();
        assert_eq!(f.read("B.md").as_deref(), Some("self [[B]]"));
        assert_eq!(f.request("Renamed B to C").undone, renamed.changes);

        e.history_undo_request(&user(), undo.request.0).unwrap();
        assert_eq!((f.read("A.md"), f.read("C.md")), after);
        assert_eq!(f.read("B.md"), None);
        assert_eq!(f.request("Renamed B to C").undone, 0);
    }

    #[tokio::test]
    async fn history_undo_of_a_folder_rename_and_delete() {
        let f = Fixture::new(&[("Box/N.md", "n")]).await;
        let e = &f.engine;
        e.folder_rename(&user(), "Box", "Crate").unwrap();
        e.history_undo_request(&user(), f.request("Renamed folder Box to Crate").id.0)
            .unwrap();
        assert_eq!(e.note_read("Box/N.md").unwrap().content, "n");

        e.folder_create(&user(), "Empty").unwrap();
        e.folder_delete(&user(), "Empty").unwrap();
        e.history_undo_request(&user(), f.request("Removed folder Empty").id.0)
            .unwrap();
        assert!(f.vault.path().join("Empty").is_dir());
    }

    #[tokio::test]
    async fn history_versions_follow_a_rename_and_restore_as_a_new_change() {
        let f = Fixture::new(&[("Old.md", "first\n")]).await;
        let e = &f.engine;
        // Two edits by hand in a row are one row in the journal; the text before them stays.
        e.note_save(&user(), "Old.md", "second\n", None).unwrap();
        e.note_save(&user(), "Old.md", "third\n", None).unwrap();
        e.note_rename(&user(), "Old.md", "New.md").unwrap();

        let versions = e.history_versions("New.md").unwrap();
        let texts: Vec<_> = versions.iter().map(|v| v.content.as_deref()).collect();
        assert_eq!(texts, [Some("third\n"), Some("first\n")]);
        assert!(versions[1].found);

        let rows = f.all().len();
        e.history_restore(&user(), "New.md", versions[1].change)
            .unwrap();
        assert_eq!(f.read("New.md").as_deref(), Some("first\n"));
        assert_eq!(e.note_read("New.md").unwrap().content, "first\n");
        assert_eq!(f.all().len(), rows + 1);
    }

    #[tokio::test]
    async fn history_versions_survive_a_folder_rename() {
        let f = Fixture::new(&[("Box/N.md", "first\n")]).await;
        let e = &f.engine;
        f.edit("Box/N.md", "second\n");
        e.folder_rename(&user(), "Box", "Crate").unwrap();
        let texts: Vec<_> = e
            .history_versions("Crate/N.md")
            .unwrap()
            .into_iter()
            .filter_map(|v| v.content)
            .collect();
        assert_eq!(texts, ["second\n", "first\n"]);
    }

    #[tokio::test]
    async fn history_keeps_text_written_by_another_program() {
        let f = Fixture::new(&[("N.md", "one\n")]).await;
        f.edit("N.md", "two\n");
        fs::write(f.vault.path().join("N.md"), "from outside\n").unwrap();
        f.edit("N.md", "three\n");
        let texts: Vec<_> = f
            .engine
            .history_versions("N.md")
            .unwrap()
            .into_iter()
            .filter_map(|v| v.content)
            .collect();
        assert_eq!(texts, ["three\n", "from outside\n", "two\n", "one\n"]);
    }

    #[tokio::test]
    async fn history_erase_needs_confirmation_and_removes_the_text() {
        let f = Fixture::new(&[("N.md", "start\n")]).await;
        let e = &f.engine;
        let secret = "zebra-quartz-9041";
        let wrote = f.edit("N.md", &format!("{secret}\n"));
        f.edit("N.md", "clean\n");
        let database = || {
            let dir = fs::read_dir(f.config.path().join("vaults"))
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path();
            let mut bytes = Vec::new();
            for entry in fs::read_dir(dir).unwrap() {
                bytes.extend(fs::read(entry.unwrap().path()).unwrap());
            }
            String::from_utf8_lossy(&bytes).into_owned()
        };
        assert!(database().contains(secret));

        assert_eq!(e.history_erase(wrote, false).unwrap_err().kind, "invalid");
        assert!(database().contains(secret));
        e.history_erase(wrote, true).unwrap();
        assert!(!database().contains(secret));

        let err = e.history_undo_change(&user(), wrote).unwrap_err();
        assert_eq!(err.kind, "erased");
        assert_eq!(err.message, "That change was erased for good.");
        assert_eq!(f.read("N.md").as_deref(), Some("clean\n"));
        assert!(e.history_versions("N.md").unwrap().iter().any(|v| v.erased));
    }

    #[tokio::test]
    async fn history_settings_change_is_recorded_and_undone() {
        let f = Fixture::new(&[]).await;
        let e = &f.engine;
        let mut appearance = e.settings().unwrap().appearance;
        appearance.accent = "#ff0000".into();
        e.settings_set(
            &user(),
            SettingsPatch {
                appearance: Some(appearance),
                ..SettingsPatch::default()
            },
        )
        .unwrap();
        e.agent_access_set(&user(), false).unwrap();
        let saved = || fs::read_to_string(f.config.path().join("appearance.toml")).unwrap();
        assert!(saved().contains("#ff0000"));
        assert!(!e.settings().unwrap().agent_access);
        let rows = f.all();
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|r| r.id.0 < 0));
        f.events.take();

        let ids: Vec<i64> = rows.iter().map(|r| r.id.0).collect();
        let outcome = e.history_undo_some(&user(), &ids).unwrap();
        assert!(outcome.conflicts.is_empty());
        assert!(!saved().contains("#ff0000"));
        assert!(e.settings().unwrap().agent_access);
        assert_eq!(e.settings().unwrap().appearance.accent, "#5fd3a8");
        assert!(f.events.take().iter().any(|(n, _)| n == "settings-changed"));

        // Redo through the request that grouped the undo.
        e.history_undo_request(&user(), outcome.request.0).unwrap();
        assert!(saved().contains("#ff0000"));
        assert!(!e.settings().unwrap().agent_access);
    }

    #[tokio::test]
    async fn history_access_recorded_under_its_earlier_name_can_be_undone() {
        let f = Fixture::new(&[]).await;
        f.engine.agent_access_set(&user(), false).unwrap();
        let path = f.config.path().join("history.db");
        let old = rusqlite::Connection::open(&path).unwrap();
        old.execute_batch("PRAGMA journal_mode=TRUNCATE; UPDATE changes SET target = 'franziska_access', origin = 'franziska'")
            .unwrap();
        let log = JournalLog::new(f.config.path().into());
        let rows = log.app().unwrap().list(Default::default()).unwrap();
        assert_eq!(rows[0].target.id, "agent_access");
        assert_eq!(rows[0].origin, Origin::Agent(AgentName::new("Franziska")));
        let id = -rows[0].id.0;
        f.engine.history_undo_change(&user(), id).unwrap();
        assert!(f.engine.settings().unwrap().agent_access);
    }

    #[tokio::test]
    async fn history_journal_belongs_to_its_vault() {
        let f = Fixture::new(&[("N.md", "one\n")]).await;
        let e = &f.engine;
        f.edit("N.md", "two\n");
        e.vault_close();
        assert!(e.history_versions("N.md").is_err());
        assert!(f.all().is_empty());
        e.vault_open(&user(), f.vault.path().to_str().unwrap())
            .await
            .unwrap();
        assert_eq!(f.rows("N.md").len(), 1);
        assert_eq!(f.files(), ["N.md"]);
    }
}
