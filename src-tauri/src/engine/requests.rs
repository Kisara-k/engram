//! Requests to the Assistant: handing them over, the runner that carries them out one at a time,
//! and the vault operations its tools use. Those check, under the same lock as the operation, that
//! the vault the request was asked in is still the open one. No lock is held across a model call.

use super::UpkeepAction;
use super::history::HistoryQuery;
use super::{Engine, Inner};
use super::{Entry, EntryQuery};
use crate::ai::ask::{self, Checked, Kept, Standing};
use crate::ai::{assistant, model};
use crate::board;
use crate::changes::{ChangeCtx, Origin};
use crate::collections::{self, CollectionResult, CollectionSpec};
use crate::commands::Home;
use crate::engine::TagRename;
use crate::error::{AppError, Result};
use crate::index::TagNode;
use crate::index::{Connections, NoteMeta, SearchHit, content_hash, key_terms};
use crate::knowledge::PageContext;
use crate::lines::StepState;
use crate::markdown;
use crate::markdown::PropValue;
use crate::notes::{NoteDoc, RenameReport, Workspace};
use crate::requests::{
    Failure, NewRequest, Request, RequestView, Review, Running, State, Store, TurnView, now,
};
use crate::vault;
use agent_kit::history::{RequestId, RequestState};
use serde_json::json;
use std::path::Path;
use std::sync::{Arc, Weak};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// How often an idle runner looks whether the vault of a waiting request was opened.
const IDLE_CHECK: Duration = Duration::from_secs(1);
/// Sources being added at the same time. Their model requests share the provider's limit.
const SOURCES_AT_ONCE: usize = 3;

/// The kind of the error an operation gives when another vault is open by now.
pub const VAULT_GONE: &str = "vault_gone";

fn same_vault(ws: &Workspace, vault: &str) -> Result<()> {
    if ws
        .vault
        .root()
        .display()
        .to_string()
        .eq_ignore_ascii_case(vault)
    {
        Ok(())
    } else {
        Err(AppError::new(
            VAULT_GONE,
            "The request was made for another location and waits for it.",
        ))
    }
}

/// The notes under a folder, and its folders, deepest first.
fn folder_contents(ws: &Workspace, folder: &str) -> Result<(Vec<String>, Vec<String>)> {
    let prefix = format!("{folder}/");
    let notes = ws
        .index
        .list()
        .into_iter()
        .map(|n| n.path)
        .filter(|p| p.starts_with(&prefix))
        .collect();
    let mut folders: Vec<String> = ws
        .vault
        .list_dirs()?
        .into_iter()
        .filter(|d| d == folder || d.starts_with(&prefix))
        .collect();
    folders.sort_by_key(|d| std::cmp::Reverse(d.len()));
    Ok((notes, folders))
}

/// True when the folder holds a file that is not a note, which deleting the notes would leave.
fn holds_other_files(dir: &Path, root: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        if path.is_dir() {
            return holds_other_files(&path, root);
        }
        let rel = path
            .strip_prefix(root)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        !vault::is_note_path(&rel)
    })
}

/// The note's text with the `tags` property replaced. Every other line stays as written.
fn with_tags(content: &str, tags: &[String]) -> String {
    let list = tags
        .iter()
        .map(|t| markdown::yaml_scalar(t))
        .collect::<Vec<_>>()
        .join(", ");
    let line = format!("tags: [{list}]\n");
    let (fm, body_start) = markdown::split_frontmatter(content);
    let Some(fm) = fm else {
        return format!("---\n{line}---\n{content}");
    };
    let start = fm.as_ptr() as usize - content.as_ptr() as usize;
    let mut kept = String::new();
    let mut in_tags = false;
    let mut placed = false;
    for raw in fm.split_inclusive('\n') {
        let continues = raw.starts_with([' ', '\t']) || raw.trim_start().starts_with('-');
        if in_tags && continues {
            continue;
        }
        let key = raw.split_once(':').map(|(k, _)| k.to_ascii_lowercase());
        in_tags = !continues && matches!(key.as_deref(), Some("tags" | "tag"));
        if !in_tags {
            kept.push_str(raw);
        } else if !placed {
            kept.push_str(&line);
            placed = true;
        }
    }
    if !placed {
        kept.push_str(&line);
    }
    format!(
        "{}{kept}{}{}",
        &content[..start],
        &content[start + fm.len()..body_start],
        &content[body_start..]
    )
}

/// Vault operations on behalf of one request.
pub struct Scoped<'a> {
    engine: &'a Engine,
    vault: &'a str,
}

impl Scoped<'_> {
    fn read_with<T>(&self, f: impl FnOnce(&Workspace) -> Result<T>) -> Result<T> {
        self.engine.with_ws(|ws| {
            same_vault(ws, self.vault)?;
            f(ws)
        })
    }

    fn write<T>(&self, f: impl FnOnce(&mut Workspace) -> Result<T>) -> Result<T> {
        self.engine.write(|ws| {
            same_vault(ws, self.vault)?;
            f(ws)
        })
    }

    /// Notes matching the words as typed, or any of them when none holds them all, which the second
    /// value says. Replaced notes and Engram's own earlier answers come last.
    pub fn search(&self, query: &str, limit: usize) -> Result<(Vec<(SearchHit, Standing)>, bool)> {
        self.read_with(|ws| {
            let hits = ws.index.search(query, limit);
            let loose = hits.is_empty();
            let hits = match loose {
                true => ws.index.search_any(&key_terms(query), limit),
                false => hits,
            };
            let mut hits: Vec<(SearchHit, Standing)> = hits
                .into_iter()
                .map(|hit| {
                    let standing = ask::standing(&ws.index, &hit.path);
                    (hit, standing)
                })
                .collect();
            hits.sort_by_key(|(_, standing)| standing.rank());
            Ok((hits, loose))
        })
    }

    /// How much notes weigh in an answer.
    pub fn standings(&self, paths: &[String]) -> Result<Vec<Standing>> {
        self.read_with(|ws| Ok(paths.iter().map(|p| ask::standing(&ws.index, p)).collect()))
    }

    pub fn check_citations(&self, answer: &str) -> Result<Checked> {
        self.read_with(|ws| Ok(ask::check_citations(ws, answer)))
    }

    /// The links that cite passages of the library as an answer writes them.
    pub fn cites(&self, hits: &[SearchHit]) -> Result<Vec<String>> {
        self.read_with(|ws| {
            Ok(hits
                .iter()
                .map(|hit| {
                    let to = ws.index.link_text_for(&hit.path, ask::FROM);
                    let name = hit.name.trim_end_matches(" (text)");
                    match &hit.block {
                        Some(block) => format!("[[{to}#^{block}|{name}]]"),
                        None => format!("[[{to}|{name}]]"),
                    }
                })
                .collect())
        })
    }

    pub fn read(&self, path: &str) -> Result<NoteDoc> {
        self.read_with(|ws| ws.read(path))
    }

    pub fn list(&self) -> Result<(Vec<NoteMeta>, Vec<String>)> {
        self.read_with(|ws| Ok((ws.index.list(), ws.vault.list_dirs()?)))
    }

    pub fn links(&self, path: &str) -> Result<Connections> {
        self.read_with(|ws| {
            ws.index
                .connections(path)
                .ok_or_else(|| AppError::not_found(format!("{path} is not in your second brain.")))
        })
    }

    /// The note a name or path means, when there is one.
    pub fn resolve(&self, target: &str) -> Result<Option<String>> {
        self.read_with(|ws| Ok(ws.index.resolve(target, "")))
    }

    pub fn exists(&self, path: &str) -> Result<bool> {
        self.read_with(|ws| Ok(ws.index.get(path).is_some()))
    }

    pub fn create(
        &self,
        ctx: &ChangeCtx,
        folder: &str,
        title: &str,
        content: &str,
    ) -> Result<String> {
        self.write(|ws| ws.create(ctx, folder, title, content))
    }

    pub fn save(
        &self,
        ctx: &ChangeCtx,
        path: &str,
        content: &str,
        base_hash: &str,
    ) -> Result<NoteDoc> {
        self.write(|ws| ws.save(ctx, path, content, Some(base_hash)))
    }

    pub fn append(&self, ctx: &ChangeCtx, path: &str, text: &str) -> Result<()> {
        self.write(|ws| {
            if ws.index.get(path).is_none() {
                return Err(AppError::not_found(format!(
                    "{path} is not in your second brain."
                )));
            }
            ws.append(ctx, path, text).map(|_| ())
        })
    }

    pub fn rename(&self, ctx: &ChangeCtx, from: &str, to: &str) -> Result<RenameReport> {
        self.write(|ws| ws.rename(ctx, from, to))
    }

    pub fn delete(&self, ctx: &ChangeCtx, path: &str) -> Result<()> {
        self.write(|ws| ws.delete(ctx, path).map(|_| ()))
    }

    pub fn create_folder(&self, ctx: &ChangeCtx, path: &str) -> Result<()> {
        self.write(|ws| ws.create_folder(ctx, path))
    }

    pub fn rename_folder(&self, ctx: &ChangeCtx, from: &str, to: &str) -> Result<()> {
        self.write(|ws| ws.rename_folder(ctx, from, to))
    }

    /// The notes a folder holds, directly or deeper.
    pub fn folder_notes(&self, path: &str) -> Result<Vec<String>> {
        self.read_with(|ws| Ok(folder_contents(ws, &vault::normalize_rel(path)?)?.0))
    }

    /// Removes a folder, moving the notes in it to the trash. Each is a recorded change, so the
    /// folder comes back with an undo. A folder holding other files is left alone.
    pub fn delete_folder(&self, ctx: &ChangeCtx, path: &str) -> Result<usize> {
        self.write(|ws| {
            let path = vault::normalize_rel(path)?;
            let dir = ws.vault.abs(&path)?;
            if !dir.is_dir() {
                return Err(AppError::not_found(format!("There is no folder {path}.")));
            }
            if holds_other_files(&dir, ws.vault.root()) {
                return Err(AppError::invalid(format!(
                    "{path} holds files that are not notes, so it was left as it is."
                )));
            }
            let (notes, folders) = folder_contents(ws, &path)?;
            for note in &notes {
                ws.delete(ctx, note)?;
            }
            for folder in folders {
                ws.delete_folder(ctx, &folder)?;
            }
            Ok(notes.len())
        })
    }

    /// Sets the tags in a note's properties. Tags written in the text are not touched.
    pub fn set_tags(&self, ctx: &ChangeCtx, path: &str, tags: &[String]) -> Result<Vec<String>> {
        let mut clean: Vec<String> = Vec::new();
        for tag in tags.iter().map(|t| markdown::clean_tag(t)) {
            if !tag.is_empty() && !clean.contains(&tag) {
                clean.push(tag);
            }
        }
        self.write(|ws| {
            let doc = ws.read(path)?;
            let next = with_tags(&doc.content, &clean);
            if content_hash(&next) != content_hash(&doc.content) {
                ws.save(ctx, path, &next, Some(&doc.hash))?;
            }
            Ok(clean)
        })
    }

    pub fn property_set(
        &self,
        ctx: &ChangeCtx,
        path: &str,
        key: &str,
        value: Option<PropValue>,
    ) -> Result<NoteDoc> {
        self.read_with(|_| Ok(()))?;
        self.engine.property_set(ctx, path, key, value)
    }

    pub fn tags_tree(&self) -> Result<Vec<TagNode>> {
        self.read_with(|ws| Ok(ws.index.tag_tree()))
    }

    pub fn tag_rename(&self, ctx: &ChangeCtx, from: &str, to: &str) -> Result<TagRename> {
        self.read_with(|_| Ok(()))?;
        self.engine.tag_rename(ctx, from, to)
    }

    pub fn page(&self, path: &str) -> Result<PageContext> {
        self.read_with(|_| Ok(()))?;
        self.engine.knowledge_page(path)
    }

    pub fn collection(&self, spec: &CollectionSpec) -> Result<CollectionResult> {
        self.read_with(|ws| collections::query(&ws.index, spec))
    }

    /// That the folder this request was asked for is the one open.
    pub fn check(&self) -> Result<()> {
        self.read_with(|_| Ok(()))
    }

    pub fn upkeep_apply(&self, ctx: &ChangeCtx, action: &UpkeepAction) -> Result<i64> {
        self.check()?;
        self.engine.upkeep_apply(ctx, action)
    }

    pub fn entries(&self, query: &EntryQuery) -> Result<Vec<Entry>> {
        self.read_with(|_| Ok(()))?;
        self.engine.entries(query)
    }

    pub fn step_set(
        &self,
        ctx: &ChangeCtx,
        path: &str,
        line: usize,
        expected: &str,
        state: Option<StepState>,
        text: Option<&str>,
    ) -> Result<String> {
        self.read_with(|_| Ok(()))?;
        self.engine.step_set(ctx, path, line, expected, state, text)
    }

    pub fn library_search(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>> {
        self.read_with(|_| Ok(()))?;
        self.engine.library_search(query, Some(limit))
    }

    pub fn home(&self) -> Result<Home> {
        self.read_with(|_| Ok(()))?;
        self.engine.knowledge_home()
    }

    /// The cards and connections of a board, as text.
    pub fn board(&self, path: &str) -> Result<String> {
        self.read_with(|ws| board::outline(&ws.read_item(path)?.content))
    }

    /// The history request that groups a request's changes; `None` when no history is kept.
    /// Settings have their own history, whose ids are negative.
    pub fn begin_history(&self, origin: Origin, text: &str, settings: bool) -> Result<Option<i64>> {
        let Some(journals) = self.engine.inner.log.history() else {
            return Ok(None);
        };
        self.read_with(|_| {
            let journal = journals.journal(settings)?;
            let id = journal.begin_request(origin, text)?.0;
            Ok(Some(if settings { -id } else { id }))
        })
    }
}

impl Engine {
    pub fn scoped<'a>(&'a self, vault: &'a str) -> Scoped<'a> {
        Scoped {
            engine: self,
            vault,
        }
    }

    /// Records how a stretch of work on a history request ended.
    pub fn end_history(&self, ids: &[i64], failed: Option<&str>) {
        let Some(journals) = self.inner.log.history() else {
            return;
        };
        for id in ids {
            let state = match failed {
                Some(reason) => RequestState::Stopped(reason.to_string()),
                None => RequestState::Done,
            };
            if let Ok(journal) = journals.journal(*id < 0) {
                let _ = journal.set_request_state(RequestId(id.abs()), state);
            }
        }
        self.history_changed();
    }

    pub(super) fn open_vault(&self) -> Option<String> {
        self.inner
            .workspace
            .lock()
            .unwrap()
            .as_ref()
            .map(|ws| ws.vault.root().display().to_string())
    }

    pub fn request_store(&self) -> Result<Arc<Store>> {
        let mut guard = self.inner.requests.store.lock().unwrap();
        if let Some(store) = &*guard {
            return Ok(store.clone());
        }
        let store = Arc::new(Store::open(&self.inner.config_dir.join("requests.db"))?);
        Ok(guard.insert(store).clone())
    }

    /// Changes a saved request and tells listeners.
    pub fn request_update<T>(
        &self,
        id: i64,
        change: impl FnOnce(&mut Request) -> Result<T>,
    ) -> Result<(Request, T)> {
        let out = self.request_store()?.update(id, change)?;
        self.emit("requests-changed", json!({ "id": id }));
        Ok(out)
    }

    /// Tells listeners how far the answer of a request is written.
    pub fn request_writing(&self, id: i64, text: &str) {
        self.emit("request-writing", json!({ "id": id, "text": text }));
    }

    /// Asks the window to show a note, the history or the settings.
    pub fn open_in_app(&self, what: &str, path: Option<&str>) {
        self.emit("open-in-app", json!({ "what": what, "path": path }));
    }

    fn views(&self, requests: Vec<Request>) -> Vec<RequestView> {
        let history = self.history_requests(usize::MAX).unwrap_or_default();
        let open = self.open_vault().unwrap_or_default();
        requests
            .into_iter()
            .map(|mut r| {
                // A vault history id means something only while its vault is open.
                let here = r.vault.eq_ignore_ascii_case(&open);
                let history_ids: Vec<i64> = r
                    .turns
                    .iter()
                    .map(|t| (t.settings_history_id, t.history_id))
                    .chain([(r.settings_history_id, r.history_id)])
                    .flat_map(|(settings, notes)| [settings, notes.filter(|_| here)])
                    .flatten()
                    .collect();
                let saved =
                    |id: Option<i64>| id.filter(|_| here).and_then(|id| self.saved_answer(id));
                let (mut changes, mut undone, mut kept) = (0, 0, Vec::new());
                for row in history.iter().filter(|h| history_ids.contains(&h.id.0)) {
                    changes += row.changes;
                    undone += row.undone;
                    kept.push(row.id.0);
                }
                let turns = std::mem::take(&mut r.turns)
                    .into_iter()
                    .map(|t| TurnView {
                        saved_as: saved(t.answer_history_id),
                        searched: ask::searched(&t.steps),
                        text: t.text,
                        user_words: t.user_words,
                        origin: t.origin,
                        answer: t.answer,
                        notice: t.notice,
                        notes_used: t.notes_used,
                        replaced: t.replaced,
                        summary: t.summary,
                    })
                    .collect();
                RequestView {
                    saved_as: saved(r.answer_history_id),
                    searched: ask::searched(&r.steps),
                    turns,
                    question: r.open_question().cloned(),
                    steps_done: r.steps.iter().filter(|s| s.result.is_some()).count(),
                    id: r.id,
                    text: r.text,
                    user_words: r.user_words,
                    origin: r.origin,
                    files: r.files,
                    options: r.options,
                    state: r.state,
                    progress: r.progress,
                    answer: r.answer,
                    notice: r.notice,
                    notes_used: r.notes_used,
                    replaced: r.replaced,
                    summary: r.summary,
                    history_ids: kept,
                    changes,
                    undone,
                    review_ref: r.review_ref,
                    error: r.error,
                    created: r.created,
                    updated: r.updated,
                }
            })
            .collect()
    }

    fn view(&self, request: Request) -> RequestView {
        self.views(vec![request]).remove(0)
    }

    /// The note an answer is saved as, by the history request that saved it; `None` when the note is
    /// gone.
    fn saved_answer(&self, history_id: i64) -> Option<String> {
        let saved = HistoryQuery {
            request: Some(history_id),
            ..HistoryQuery::default()
        };
        let rows = self.history_changes(&saved).ok()?;
        let path = rows
            .into_iter()
            .find(|r| r.created && r.undone_by.is_none())?
            .target
            .id;
        self.with_ws(|ws| Ok(ws.index.get(&path).is_some()))
            .ok()?
            .then_some(path)
    }

    /// Saves an answer of a request as a question note and remembers that with the request: the
    /// latest answer, or that of an earlier turn. Answers with the note's path, also when the answer
    /// is saved already.
    pub fn request_save_answer(
        &self,
        ctx: &ChangeCtx,
        id: i64,
        turn: Option<usize>,
    ) -> Result<String> {
        let request = self.request_store()?.get(id)?;
        self.with_ws(|ws| same_vault(ws, &request.vault))?;
        let at = turn.unwrap_or(request.turns.len());
        let said = |at: usize| match request.turns.get(at) {
            Some(t) => (&t.text, &t.user_words),
            None => (&request.text, &request.user_words),
        };
        let question = |at: usize| match said(at) {
            (text, words) if words.trim().is_empty() => text.as_str(),
            (_, words) => words.as_str(),
        };
        let (answer, notice, used, saved) = match request.turns.get(at) {
            Some(t) => (&t.answer, &t.notice, &t.notes_used, t.answer_history_id),
            None => (
                &request.answer,
                &request.notice,
                &request.notes_used,
                request.answer_history_id,
            ),
        };
        if let Some(path) = saved.and_then(|id| self.saved_answer(id)) {
            return Ok(path);
        }
        let kept = Kept {
            question: question(at),
            follows: at.checked_sub(1).map(question),
            answer: answer.as_deref().unwrap_or_default(),
            notice: notice.as_deref(),
            used,
        };
        let (path, saved) = self.save_answer(ctx, &kept)?;
        self.request_update(id, |r| {
            match r.turns.get_mut(at) {
                Some(turn) => turn.answer_history_id = saved,
                None => r.answer_history_id = saved,
            }
            Ok(())
        })?;
        Ok(path)
    }

    /// Goes on with an earlier request. One that is answered or done becomes a conversation, a
    /// waiting, failed or stopped one is extended, and one being carried out is followed by a new
    /// request that says what it follows.
    pub fn request_follow_up(&self, id: i64, new: NewRequest) -> Result<RequestView> {
        let text = new.text.trim().to_string();
        if text.is_empty() {
            return Err(AppError::invalid("Say what to add."));
        }
        let earlier = self.request_get(id)?;
        if earlier.state == State::NeedsReview {
            return Err(AppError::invalid(
                "This request waits for its review. Open the review in Engram to change or save it.",
            ));
        }
        self.inner.model.available(model::ASSISTANT)?;
        let user_words = new.user_words.clone().unwrap_or_else(|| text.clone());
        // A source that was added is finished: more about it is a request of its own.
        let added = earlier.state == State::Done && self.source_pending(id)?;
        let (request, extended) = self.request_update(id, |r| {
            if r.state == State::Running || added {
                return Ok(false);
            }
            r.files.extend(new.files.iter().cloned());
            if new.options.review != Review::Auto {
                r.options.review = new.options.review;
            }
            if new.options.preset.is_some() {
                r.options.preset.clone_from(&new.options.preset);
            }
            if r.answered() {
                r.next_turn(text.clone(), user_words.clone(), new.origin);
                // Whether to review is said anew each time.
                r.options.review = new.options.review;
                return Ok(true);
            }
            r.text
                .push_str(&format!("\n\nFollow-up, said after the above: {text}"));
            r.user_words.push('\n');
            r.user_words.push_str(&user_words);
            if matches!(r.state, State::Failed | State::Cancelled) {
                r.state = State::Waiting;
                r.clear_outcome();
            }
            Ok(true)
        })?;
        if extended {
            self.inner.requests.wake.notify_one();
            return Ok(self.view(request));
        }
        self.request_submit(NewRequest {
            text: format!(
                "A follow-up to an earlier request, which is carried out before this one.\n\
                 The earlier request: {}\n\nThe follow-up: {text}",
                earlier.text
            ),
            user_words: Some(user_words),
            ..new
        })
    }

    /// Saves a request and puts it in line.
    pub fn request_submit(&self, new: NewRequest) -> Result<RequestView> {
        let text = new.text.trim().to_string();
        if text.is_empty() {
            return Err(AppError::invalid("Type what you want done."));
        }
        let vault = self.with_ws(|ws| Ok(ws.vault.root().display().to_string()))?;
        self.inner.model.available(match new.options.is_source() {
            true => model::ADD_SOURCE,
            false => model::ASSISTANT,
        })?;
        let at = now();
        let request = self.request_store()?.insert(Request {
            id: 0,
            vault,
            user_words: new.user_words.unwrap_or_else(|| text.clone()),
            text,
            origin: new.origin,
            files: new.files,
            options: new.options,
            state: State::Waiting,
            progress: Vec::new(),
            answer: None,
            notice: None,
            notes_used: Vec::new(),
            replaced: Default::default(),
            summary: None,
            history_id: None,
            settings_history_id: None,
            answer_history_id: None,
            questions: Vec::new(),
            review_ref: None,
            error: None,
            created: at.clone(),
            updated: at,
            steps: Vec::new(),
            guard: Default::default(),
            pending: None,
            turns: Vec::new(),
        })?;
        self.emit("requests-changed", json!({ "id": request.id }));
        self.inner.requests.wake.notify_one();
        Ok(self.view(request))
    }

    /// The open vault's requests, newest first.
    pub fn requests_list(&self, limit: usize) -> Result<Vec<RequestView>> {
        let Some(vault) = self.open_vault() else {
            return Ok(Vec::new());
        };
        Ok(self.views(self.request_store()?.list(&vault, limit)?))
    }

    pub fn request_get(&self, id: i64) -> Result<RequestView> {
        Ok(self.view(self.request_store()?.get(id)?))
    }

    /// Answers the open question and puts the request back in line. An approval takes "yes" or
    /// "no".
    pub fn request_answer(&self, id: i64, question_id: &str, answer: &str) -> Result<RequestView> {
        let answer = answer.trim().to_string();
        let (request, ()) = self.request_update(id, |r| {
            let gone = || AppError::invalid("That question is no longer open.");
            let open = r.open_question().filter(|q| q.id == question_id);
            let kind = open.ok_or_else(gone)?.kind;
            let answer = if kind == crate::requests::QuestionKind::Approval {
                match answer.to_ascii_lowercase().as_str() {
                    "yes" => "yes".to_string(),
                    "no" => "no".to_string(),
                    _ => return Err(AppError::invalid("Answer yes or no.")),
                }
            } else if answer.is_empty() {
                return Err(AppError::invalid("Type an answer."));
            } else {
                answer.clone()
            };
            if let Some(q) = r.questions.iter_mut().find(|q| q.id == question_id) {
                q.answer = Some(answer);
            }
            r.state = State::Waiting;
            Ok(())
        })?;
        self.inner.requests.wake.notify_one();
        Ok(self.view(request))
    }

    /// Stops a request. A running one stops at its next step and keeps what it changed.
    pub fn request_cancel(&self, id: i64) -> Result<RequestView> {
        // Held so that the runner cannot take the request up meanwhile.
        let current = self.inner.requests.current.lock().unwrap();
        if let Some(running) = current.iter().find(|r| r.id == id) {
            running.cancel.cancel();
            drop(current);
            return self.request_get(id);
        }
        let (request, ()) = self.request_update(id, |r| {
            if matches!(
                r.state,
                State::Waiting | State::Running | State::NeedsAnswer | State::NeedsReview
            ) {
                r.state = State::Cancelled;
                r.pending = None;
            }
            Ok(())
        })?;
        drop(current);
        Ok(self.view(request))
    }

    /// Continues a request that failed or was stopped.
    pub fn request_retry(&self, id: i64) -> Result<RequestView> {
        let (request, ()) = self.request_update(id, |r| {
            if !matches!(r.state, State::Failed | State::Cancelled) {
                return Err(AppError::invalid(
                    "Only a stopped or failed request can be tried again.",
                ));
            }
            r.state = State::Waiting;
            r.clear_outcome();
            Ok(())
        })?;
        self.inner.requests.wake.notify_one();
        Ok(self.view(request))
    }

    /// Starts the runner, one task for the life of the engine. Must be called inside a Tokio
    /// runtime.
    pub fn start_requests(&self) {
        let mut runner = self.inner.requests.runner.lock().unwrap();
        if runner.is_none() {
            let engine = Arc::downgrade(&self.inner);
            *runner = Some(tokio::spawn(run_queue(engine)));
        }
    }

    /// Ends the runner as closing the app would: the request it was on stays marked running.
    #[cfg(test)]
    pub async fn stop_requests(&self) {
        let runner = self.inner.requests.runner.lock().unwrap().take();
        if let Some(runner) = runner {
            runner.abort();
            let _ = runner.await;
        }
    }

    /// Takes up the request that has waited longest of those that may run now: the Assistant does
    /// one thing after the other, sources are added beside it.
    fn claim(&self) -> Result<Option<(i64, CancellationToken)>> {
        let Some(vault) = self.open_vault().filter(|_| !self.moving()) else {
            return Ok(None);
        };
        let store = self.request_store()?;
        let mut current = self.inner.requests.current.lock().unwrap();
        let sources = current.iter().filter(|r| r.source).count();
        let busy = current.len() > sources;
        let mut next = None;
        for request in store.waiting(&vault)? {
            let source = request.options.is_source() || self.source_pending(request.id)?;
            if (source && sources < SOURCES_AT_ONCE) || (!source && !busy) {
                next = Some((request, source));
                break;
            }
        }
        let Some((next, source)) = next else {
            return Ok(None);
        };
        self.request_update(next.id, |r| {
            r.state = State::Running;
            r.error = None;
            Ok(())
        })?;
        let cancel = CancellationToken::new();
        current.push(Running {
            id: next.id,
            cancel: cancel.clone(),
            source,
        });
        Ok(Some((next.id, cancel)))
    }

    /// Says that a request has nothing left to do but add its source, so the Assistant is free.
    pub(crate) fn only_a_source(&self, id: i64) {
        let mut current = self.inner.requests.current.lock().unwrap();
        for running in current.iter_mut().filter(|r| r.id == id) {
            running.source = true;
        }
        self.inner.requests.wake.notify_one();
    }

    async fn carry_out(&self, id: i64, cancel: CancellationToken) {
        let model = self.inner.model.clone();
        let outcome = assistant::run(self, model.as_ref(), id, cancel).await;
        if let Err(e) = outcome {
            let _ = self.request_update(id, |r| {
                r.state = State::Failed;
                r.error = Some(Failure {
                    kind: e.kind.to_string(),
                    message: e.message.clone(),
                });
                Ok(())
            });
        }
        let mut current = self.inner.requests.current.lock().unwrap();
        current.retain(|r| r.id != id);
    }
}

async fn run_queue(weak: Weak<Inner>) {
    // Dropped with the runner, which stops what it runs.
    let mut running = tokio::task::JoinSet::new();
    loop {
        let Some(inner) = weak.upgrade() else { return };
        let engine = Engine { inner };
        let wake = engine.inner.requests.wake.clone();
        while let Ok(Some((id, cancel))) = engine.claim() {
            let engine = engine.clone();
            running.spawn(async move { engine.carry_out(id, cancel).await });
        }
        drop(engine);
        tokio::select! {
            Some(_) = running.join_next() => {}
            () = wake.notified() => {}
            () = tokio::time::sleep(IDLE_CHECK) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::with_tags;

    #[test]
    fn assistant_tags_replace_only_the_tags_property() {
        let tags = vec!["learning".to_string(), "memory".to_string()];
        assert_eq!(
            with_tags("Body\n", &tags),
            "---\ntags: [learning, memory]\n---\nBody\n"
        );
        assert_eq!(
            with_tags(
                "---\ntype: idea\ntags:\n  - old\n- older\ncreated: x\n---\nBody\n",
                &tags
            ),
            "---\ntype: idea\ntags: [learning, memory]\ncreated: x\n---\nBody\n"
        );
        assert_eq!(
            with_tags("---\ntype: idea\n---\nBody", &tags),
            "---\ntype: idea\ntags: [learning, memory]\n---\nBody"
        );
    }
}
