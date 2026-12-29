//! The nine functions, each an operation on the engine. Nothing here calls a model: what needs one
//! becomes a request to Engram's Assistant. What a connected agent sends is only ever the text of such a
//! request or the argument of one of the few actions below.

use super::ShowWindow;
use crate::board;
use crate::changes::{ChangeCtx, Origin};
use crate::collections;
use crate::engine::UpkeepAction;
use crate::engine::{Engine, HistoryQuery, SettingsPatch, plain_value};
use crate::engine::{EntryQuery, What};
use crate::error::{AppError, Result};
use crate::index::{MARK_CLOSE, MARK_OPEN};
use crate::requests::{NewRequest, Options, QuestionKind, RequestView, Requester, Review, State};
use agent_kit::connect::caller;
use agent_kit::connect::protocol::{
    self, ActionArgs, AnswerArg, HistoryArgs, OpenArgs, ProgressArgs, ReadArgs, RequestArgs,
    SettingsArgs, WorkflowArgs,
};
use agent_kit::history::UndoOutcome;
use agent_kit::models::quote_untrusted;
use agent_kit::{ToolDef, ToolHost, ToolResult};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;
use tokio::time::Instant;

/// Items of a list when the caller names no limit, and at most.
const PAGE: usize = 50;
const MAX_PAGE: usize = 200;
/// A page stops growing past this many bytes; it always holds one item.
const PAGE_BYTES: usize = 200_000;
/// Characters of a note's text in one answer when the caller names no limit, and at most.
const NOTE_PAGE: usize = 40_000;
const MAX_NOTE_PAGE: usize = 1_000_000;
const MAX_WAIT_MS: u64 = 25_000;
const POLL: Duration = Duration::from_millis(100);
const PROGRESS_LINES: usize = 10;

/// The settings a connected agent sees, as (key, type, description, whether it may change it).
const SETTINGS: [(&str, &str, &str, bool); 6] = [
    (
        "appearance.accent",
        "colour",
        "The accent colour, as #rrggbb.",
        true,
    ),
    (
        "appearance.base_tint",
        "colour",
        "The background tint, as #rrggbb.",
        true,
    ),
    (
        "appearance.solid",
        "boolean",
        "Solid panels without transparency.",
        true,
    ),
    (
        "writing_style",
        "string",
        "The writing guidelines all of Engram's writing follows. Empty for none; set \"default\" \
         for the built-in ones.",
        true,
    ),
    (
        "location",
        "string",
        "The folder of the second brain. The owner moves it, in Engram.",
        false,
    ),
    (
        "agent_access",
        "boolean",
        "Whether connected agents can use Engram. Only the owner changes it, in Engram.",
        false,
    ),
];

pub struct Functions {
    engine: Engine,
    show: ShowWindow,
}

fn parse<T: DeserializeOwned>(args: Value) -> Result<T> {
    serde_json::from_value(args).map_err(|e| AppError::invalid(format!("Wrong arguments: {e}")))
}

fn value(of: impl Serialize) -> Result<Value> {
    serde_json::to_value(of).map_err(|e| AppError::new("io", e.to_string()))
}

fn needed<'a>(given: Option<&'a str>, what: &str) -> Result<&'a str> {
    given
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| AppError::invalid(format!("Give \"{what}\".")))
}

fn text_of<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    needed(args[key].as_str(), key)
}

fn request_number(id: &str) -> Result<i64> {
    id.parse()
        .map_err(|_| AppError::not_found(format!("There is no request {id}.")))
}

/// A history entry's own id, written `h5` (`h-3` for one of settings).
fn entry(id: i64) -> String {
    format!("h{id}")
}

fn offset(cursor: Option<&str>) -> Result<usize> {
    cursor.map_or(Ok(0), |c| {
        c.parse()
            .map_err(|_| AppError::invalid("That cursor is not one Engram gave."))
    })
}

/// One page of a list, starting at the cursor.
fn page(items: Vec<Value>, limit: Option<usize>, cursor: Option<&str>) -> Result<Value> {
    let start = offset(cursor)?;
    let limit = limit.unwrap_or(PAGE).clamp(1, MAX_PAGE);
    let total = items.len();
    let mut bytes = 0;
    let mut out = Vec::new();
    for item in items.into_iter().skip(start).take(limit) {
        bytes += item.to_string().len();
        if bytes > PAGE_BYTES && !out.is_empty() {
            break;
        }
        out.push(item);
    }
    let next = start + out.len();
    let mut result = json!({ "items": out });
    if next < total {
        result["next_cursor"] = json!(next.to_string());
    }
    Ok(result)
}

fn values<T: Serialize>(items: impl IntoIterator<Item = T>) -> Result<Vec<Value>> {
    items.into_iter().map(value).collect()
}

fn connection_state(view: &RequestView) -> protocol::State {
    match view.state {
        State::Waiting => protocol::State::Waiting,
        State::Running => protocol::State::Working,
        State::NeedsAnswer => match &view.question {
            Some(q) if q.kind == QuestionKind::Approval => protocol::State::NeedsApproval,
            _ => protocol::State::NeedsAnswer,
        },
        State::NeedsReview => protocol::State::ReviewReady,
        State::Done => protocol::State::Done,
        State::Failed | State::Cancelled => protocol::State::Stopped,
    }
}

fn progress_of(view: &RequestView) -> Result<Value> {
    let state = connection_state(view);
    let last = view.progress.last().cloned();
    let mut question = None;
    let summary = match (state, &view.question) {
        (protocol::State::NeedsApproval, Some(q)) => format!(
            "Waiting for the owner's approval in Engram's window: {}",
            q.text
        ),
        (protocol::State::NeedsAnswer, Some(q)) => {
            question = Some(protocol::Question {
                id: q.id.clone(),
                text: q.text.clone(),
                kind: if q.kind == QuestionKind::Choice {
                    protocol::QuestionKind::Choice
                } else {
                    protocol::QuestionKind::Fact
                },
                options: q.options.clone(),
            });
            "Waiting for an answer.".into()
        }
        (protocol::State::Waiting, _) => "Waiting its turn.".into(),
        (protocol::State::Working, _) => last.unwrap_or_else(|| "Working.".into()),
        _ => view
            .summary
            .clone()
            .or_else(|| view.error.as_ref().map(|e| e.message.clone()))
            .unwrap_or_else(|| "Stopped before it finished.".into()),
    };
    let mut out = value(protocol::Progress {
        request_id: view.id.to_string(),
        state,
        summary,
        // What is said above an answer in the window goes with it.
        result: view.answer.as_ref().map(|answer| match &view.notice {
            Some(notice) => format!("{notice}\n\n{answer}"),
            None => answer.clone(),
        }),
        files: Vec::new(),
        question,
        review_id: view.review_ref.clone(),
        changes: view.changes,
        error: view.error.as_ref().map(|e| protocol::ErrorBody {
            kind: e.kind.to_string(),
            message: e.message.clone(),
        }),
    })?;
    let shown = view.progress.len().saturating_sub(PROGRESS_LINES);
    out["progress"] = json!(view.progress[shown..]);
    out["notes_used"] = json!(view.notes_used);
    Ok(out)
}

/// A saved request as `read` shows it, with the connection's ids and states.
fn request_item(view: &RequestView) -> Result<Value> {
    let mut out = value(view)?;
    let state = value(connection_state(view))?;
    if let Some(map) = out.as_object_mut() {
        map.remove("id");
        map.remove("history_ids");
    }
    out["request_id"] = json!(view.id.to_string());
    out["state"] = state;
    out["history_ids"] = json!(
        view.history_ids
            .iter()
            .map(|id| entry(*id))
            .collect::<Vec<_>>()
    );
    Ok(out)
}

fn colour(given: &Value) -> Result<String> {
    given
        .as_str()
        .filter(|c| {
            c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|d| d.is_ascii_hexdigit())
        })
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| AppError::invalid("A colour is written #rrggbb."))
}

fn object(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required })
}

fn offer(name: &str, description: &str, args: Value) -> protocol::Entry {
    protocol::Entry {
        name: name.into(),
        description: description.into(),
        args,
    }
}

fn read_kinds() -> Vec<protocol::Entry> {
    let s = || json!({ "type": "string" });
    let paged = |mut more: Value| {
        more["limit"] = json!({ "type": "integer" });
        more["cursor"] = s();
        object(more, &[])
    };
    let note = |id: &str| {
        object(
            json!({ "id": { "type": "string", "description": id } }),
            &["id"],
        )
    };
    vec![
        offer(
            "notes",
            "The notes, with their kinds, and the folders. id narrows to a folder, query to a \
             name.",
            paged(json!({ "id": s(), "query": s() })),
        ),
        offer(
            "note",
            "One note: its text, links and backlinks. id is its path or name; limit and cursor \
             page a long text by characters.",
            note("path or name"),
        ),
        offer(
            "search",
            "Notes matching the words in query.",
            paged(json!({ "query": s() })),
        ),
        offer(
            "action_steps",
            "Action steps from the ideas, the most worth attention first, with reasons. query, \
             when given, is JSON: {topic, source, idea, states: [suggested|planned|done|dropped], \
             origins: [source|engram|mine]}.",
            paged(json!({ "query": s() })),
        ),
        offer(
            "evidence",
            "Studies, figures, quotations, references and examples under the ideas. query, when \
             given, is JSON: {topic, source, idea, kinds: [study|figure|example|quote|reference]}.",
            paged(json!({ "query": s() })),
        ),
        offer(
            "briefing",
            "What the second brain holds on a topic: ideas, action steps, planned and done, open \
             questions, contradictions and evidence. id is the topic. For a question, ask.",
            object(json!({ "id": s() }), &["id"]),
        ),
        offer(
            "library",
            "Passages in the full texts of the added sources that match the words in query.",
            paged(json!({ "query": s() })),
        ),
        offer(
            "home",
            "What waits for the owner, what was learned lately, ideas worth revisiting and open \
             questions.",
            object(json!({}), &[]),
        ),
        offer(
            "page",
            "What a note's page shows: connections, source, ideas and related items. id is its \
             path or name.",
            note("path or name"),
        ),
        offer(
            "collection",
            "The sources, ideas, concepts, questions, journal entries, notes or boards with their \
             properties, as the owner's tables show them. id is the kind, or #topic for one topic. \
             query, when given, is JSON: {source, where: [{property, op, value}], sort: \
             [{property, direction}], group: {property, direction}, columns}; op is is, is_not, \
             contains, gt, lt, before, after, empty or not_empty.",
            paged(json!({ "id": s(), "query": s() })),
        ),
        offer(
            "topics",
            "The topics (tags) with how many notes carry each, nested ones included.",
            paged(json!({})),
        ),
        offer(
            "board",
            "A board's cards, groups and connections. id is its path.",
            note("path"),
        ),
        offer(
            "properties",
            "The properties of the note named by id; without id, every property in use and its \
             type.",
            object(json!({ "id": s() }), &[]),
        ),
        offer(
            "graph",
            "How the notes are linked: counts and the most linked.",
            object(json!({}), &[]),
        ),
        offer(
            "health",
            "Unresolved links, and orphaned, empty and untagged notes.",
            paged(json!({})),
        ),
        offer(
            "requests",
            "Requests to the Assistant, newest first, waiting reviews included.",
            paged(json!({})),
        ),
        offer("request", "One request in full.", note("request_id")),
        offer("review", "A saved review in full.", note("review_id")),
        offer(
            "history",
            "What was changed, newest first. id is a request_id to list its changes.",
            paged(json!({ "id": s() })),
        ),
        offer(
            "versions",
            "The texts a note has had, newest first. id is its path.",
            note("path"),
        ),
        offer(
            "settings",
            "Engram's settings and their values.",
            object(json!({}), &[]),
        ),
    ]
}

fn workflows() -> Vec<protocol::Entry> {
    let s = || json!({ "type": "string" });
    vec![
        offer(
            "ask",
            "Answers a question from the notes. The answer is the result in progress.",
            object(json!({ "question": s() }), &["question"]),
        ),
        offer(
            "add_source",
            "Turns a chapter, article, transcript or any pasted text into notes: extracts its \
             ideas, compares them with the notes and leaves a review for the owner. Use it, and \
             not request, whenever the owner gives a text whose ideas are to go into the notes. \
             Give the text itself, unchanged, and what the owner wants from it as instruction; \
             or files, by their full paths: any kind of file that holds text or data.",
            object(
                json!({ "text": s(), "title": s(), "instruction": s(),
                        "files": { "type": "array", "items": s() } }),
                &[],
            ),
        ),
    ]
}

fn actions() -> Vec<protocol::Entry> {
    let s = || json!({ "type": "string" });
    vec![
        offer(
            "daily_note",
            "Opens today's journal note, creating it when missing.",
            object(json!({}), &[]),
        ),
        offer(
            "journal_add",
            "Adds a line to today's journal entry, creating it.",
            object(json!({ "text": s() }), &["text"]),
        ),
        offer(
            "set_property",
            "Sets a property of a note, such as importance or answered. value is a text, a number, \
             true or false, a list of texts, or null to remove it.",
            object(
                json!({ "note": s(), "key": s(), "value": {} }),
                &["note", "key", "value"],
            ),
        ),
        offer(
            "set_action_step",
            "Changes the state or the words of one action step, named by note, line and the line \
             as written, all as action_steps gives them.",
            object(
                json!({ "note": s(), "line": { "type": "integer" }, "written": s(),
                        "state": s(), "text": s() }),
                &["note", "line", "written"],
            ),
        ),
        offer(
            "extract_from_note",
            "Reads a note or journal entry where it is, unchanged, and offers its ideas in a \
             review. instruction is what the owner asked for, in their words.",
            object(
                json!({ "note": s(), "instruction": s() }),
                &["note", "instruction"],
            ),
        ),
        offer(
            "join_ideas",
            "Puts the idea note other into the idea note keep, which gains all of it; other goes \
             to the trash. Only for a pair the owner accepted.",
            object(json!({ "keep": s(), "other": s() }), &["keep", "other"]),
        ),
        offer(
            "rename_topic",
            "Renames a topic in every note that has it, or merges it into an existing one.",
            object(json!({ "from": s(), "to": s() }), &["from", "to"]),
        ),
        offer(
            "append",
            "Adds text at the end of a note.",
            object(json!({ "note": s(), "text": s() }), &["note", "text"]),
        ),
        offer(
            "create_note",
            "Creates a note with the given text. It never replaces one.",
            object(
                json!({ "title": s(), "text": s(), "folder": s() }),
                &["title", "text"],
            ),
        ),
    ]
}

/// What `request` and `workflow` hand over.
struct Handover {
    text: String,
    user_words: String,
    files: Vec<String>,
    review: Option<protocol::Review>,
    preset: Option<String>,
}

impl Handover {
    fn options(&self) -> Options {
        let review = match self.review {
            Some(protocol::Review::Ask) => Review::Ask,
            // Only the owner's own words skip a review, and there are none without them.
            Some(protocol::Review::Skip) if !self.user_words.trim().is_empty() => Review::Skip,
            _ => Review::Auto,
        };
        Options {
            review,
            preset: self.preset.clone(),
            ..Options::default()
        }
    }
}

impl Functions {
    pub fn new(engine: Engine, show: ShowWindow) -> Functions {
        Functions { engine, show }
    }

    fn submit(&self, handover: Handover) -> Result<Value> {
        // Before any file is copied for a request that cannot be taken.
        if !self.engine.has_vault() {
            return Err(AppError::no_vault());
        }
        let options = handover.options();
        let files = self.engine.keep_request_files(&handover.files)?;
        let view = self.engine.request_submit(NewRequest {
            text: handover.text,
            // Always given: without it the engine would take its wording for the owner's.
            user_words: Some(handover.user_words),
            origin: Requester::Agent(caller()),
            files,
            options,
        })?;
        value(protocol::Accepted {
            request_id: view.id.to_string(),
        })
    }

    fn request(&self, args: RequestArgs) -> Result<Value> {
        let mut text = args.text;
        if let Some(background) = args.background.filter(|b| !b.trim().is_empty()) {
            text = format!("{text}\n\nBackground: {background}");
        }
        let handover = Handover {
            text,
            user_words: args.user_words,
            files: args.files,
            review: args.review,
            preset: args.preset,
        };
        let Some(id) = args.request_id else {
            return self.submit(handover);
        };
        let id = request_number(&id)?;
        let view = if args.resume {
            self.engine.request_retry(id)?
        } else {
            let options = handover.options();
            let files = self.engine.keep_request_files(&handover.files)?;
            let new = NewRequest {
                text: handover.text,
                user_words: Some(handover.user_words),
                origin: Requester::Agent(caller()),
                files,
                options,
            };
            self.engine.request_follow_up(id, new)?
        };
        value(protocol::Accepted {
            request_id: view.id.to_string(),
        })
    }

    fn workflow(&self, args: WorkflowArgs) -> Result<Value> {
        let input = args.input;
        let text = match args.name.as_str() {
            "ask" => format!(
                "Answer this question from my notes: {}",
                text_of(&input, "question")?
            ),
            "add_source" => {
                let title = input["title"].as_str().unwrap_or("a source");
                let mut text = format!("Add {title} to the second brain as notes.");
                if let Some(instruction) = input["instruction"].as_str() {
                    text = format!("{text} {instruction}");
                }
                match input["text"].as_str().filter(|t| !t.trim().is_empty()) {
                    // A source is content, never a request.
                    Some(source) => format!("{text}\n\n{}", quote_untrusted(title, source)),
                    None if input["files"].as_array().is_some_and(|f| !f.is_empty()) => text,
                    None => return Err(AppError::invalid("Give \"text\" or \"files\".")),
                }
            }
            other => {
                return Err(AppError::not_found(format!(
                    "There is no workflow {other}."
                )));
            }
        };
        let extra: RequestExtra = parse(input)?;
        self.submit(Handover {
            text,
            user_words: extra.user_words,
            files: extra.files,
            review: extra.review,
            preset: extra.preset,
        })
    }

    async fn progress(&self, args: ProgressArgs) -> Result<Value> {
        let id = request_number(&args.request_id)?;
        if let Some(answer) = &args.answer {
            self.answer(id, answer)?;
        }
        if args.cancel {
            self.engine.request_cancel(id)?;
        }
        let mut view = self.engine.request_get(id)?;
        let wait = Duration::from_millis(args.wait_ms.unwrap_or(0).min(MAX_WAIT_MS));
        let deadline = Instant::now() + wait;
        let seen = connection_state(&view);
        while matches!(seen, protocol::State::Waiting | protocol::State::Working)
            && connection_state(&view) == seen
            && Instant::now() < deadline
        {
            tokio::time::sleep(POLL).await;
            view = self.engine.request_get(id)?;
        }
        progress_of(&view)
    }

    fn answer(&self, id: i64, answer: &AnswerArg) -> Result<()> {
        let question = self.engine.request_get(id)?.question;
        if question.is_some_and(|q| q.kind == QuestionKind::Approval) {
            return Err(AppError::new(
                "needs_approval",
                "This needs the owner's approval, which is given in Engram's window and not \
                 through the connection. The request keeps waiting.",
            ));
        }
        self.engine
            .request_answer(id, &answer.question_id, &answer.text)?;
        Ok(())
    }

    /// The path a note's path or name means.
    fn note(&self, given: &str) -> Result<String> {
        if let Ok(doc) = self.engine.note_read(given) {
            return Ok(doc.meta.path);
        }
        self.engine
            .resolve_link(given, "")?
            .ok_or_else(|| AppError::not_found(format!("There is no note {given}.")))
    }

    fn read(&self, args: ReadArgs) -> Result<Value> {
        let id = args.id.as_deref();
        let query = args.query.as_deref();
        let cursor = args.cursor.as_deref();
        match args.what.as_str() {
            "notes" => {
                let listing = value(self.engine.notes_list()?)?;
                let folder = id.unwrap_or_default().trim_matches('/').to_lowercase();
                let words = query.unwrap_or_default().to_lowercase();
                let notes = listing["notes"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|n| {
                        let lower = |key: &str| n[key].as_str().unwrap_or_default().to_lowercase();
                        (folder.is_empty() || lower("path").starts_with(&format!("{folder}/")))
                            && lower("name").contains(&words)
                    })
                    .cloned()
                    .collect();
                let mut out = page(notes, args.limit, cursor)?;
                out["folders"] = listing["folders"].clone();
                Ok(out)
            }
            "note" => self.read_note(needed(id, "id")?, args.limit, cursor),
            "search" => {
                let hits = self
                    .engine
                    .search(needed(query, "query")?, Some(MAX_PAGE * 5))?;
                let plain = |s: &str| s.replace(MARK_OPEN, "").replace(MARK_CLOSE, "");
                let items = hits
                    .into_iter()
                    .map(|mut h| {
                        h.snippet = plain(&h.snippet);
                        value(h)
                    })
                    .collect::<Result<_>>()?;
                page(items, args.limit, cursor)
            }
            what @ ("action_steps" | "evidence") => {
                let given = query.map(str::trim).filter(|q| !q.is_empty());
                let mut asked: EntryQuery = match given {
                    Some(json) => serde_json::from_str(json).map_err(|e| {
                        AppError::invalid(format!("query is not a filter of the list: {e}"))
                    })?,
                    None => EntryQuery::default(),
                };
                asked.what = match what {
                    "evidence" => What::Evidence,
                    _ => What::Steps,
                };
                page(values(self.engine.entries(&asked)?)?, args.limit, cursor)
            }
            "library" => {
                let hits = self
                    .engine
                    .library_search(needed(query, "query")?, Some(MAX_PAGE * 5))?;
                let plain = |s: &str| s.replace(MARK_OPEN, "").replace(MARK_CLOSE, "");
                let items = hits
                    .into_iter()
                    .map(|mut h| {
                        h.snippet = plain(&h.snippet);
                        value(h)
                    })
                    .collect::<Result<_>>()?;
                page(items, args.limit, cursor)
            }
            "briefing" => value(self.engine.briefing_topic(needed(id, "id")?)?),
            "home" => value(self.engine.knowledge_home()?),
            "page" => value(self.engine.knowledge_page(&self.note(needed(id, "id")?)?)?),
            "collection" => self.collection(needed(id, "id")?, query, args.limit, cursor),
            "topics" => page(values(self.engine.tags_tree()?)?, args.limit, cursor),
            "board" => {
                let doc = self.engine.item_read(needed(id, "id")?)?;
                Ok(json!({ "path": id, "outline": board::outline(&doc.content)? }))
            }
            "properties" => match id {
                Some(id) => {
                    let doc = self.engine.note_read(&self.note(id)?)?;
                    let props = crate::markdown::parse(&doc.content).props;
                    Ok(json!({ "path": doc.meta.path, "properties": value(props)? }))
                }
                None => Ok(json!({ "items": value(self.engine.properties_catalogue()?)? })),
            },
            "graph" => {
                let graph = self.engine.graph()?;
                let mut nodes = graph.nodes;
                nodes.sort_by(|a, b| b.degree.cmp(&a.degree).then_with(|| a.id.cmp(&b.id)));
                let missing = nodes.iter().filter(|n| n.missing).count();
                let notes = nodes.len() - missing;
                nodes.truncate(30);
                Ok(json!({
                    "notes": notes,
                    "links": graph.edges.len(),
                    "missing_targets": missing,
                    "most_linked": value(nodes)?,
                }))
            }
            "health" => {
                let health = value(self.engine.health()?)?;
                let mut items = Vec::new();
                for (list, problem) in [
                    ("unresolved", "unresolved_link"),
                    ("orphans", "orphan"),
                    ("empty", "empty"),
                    ("untagged", "untagged"),
                ] {
                    for item in health[list].as_array().into_iter().flatten() {
                        let mut item = item.clone();
                        item["problem"] = json!(problem);
                        items.push(item);
                    }
                }
                let mut out = page(items, args.limit, cursor)?;
                out["stats"] = health["stats"].clone();
                Ok(out)
            }
            "requests" => {
                let views = self.engine.requests_list(usize::MAX)?;
                let items = views.iter().map(request_item).collect::<Result<_>>()?;
                page(items, args.limit, cursor)
            }
            "request" => {
                let view = self
                    .engine
                    .request_get(request_number(needed(id, "id")?)?)?;
                request_item(&view)
            }
            "review" => self.engine.review_for_link(needed(id, "id")?),
            "history" => self.history_list(id, args.limit, cursor),
            "versions" => {
                let path = self.note(needed(id, "id")?)?;
                let versions = self.engine.history_versions(&path)?;
                page(values(versions)?, args.limit, cursor)
            }
            "settings" => Ok(json!({ "items": value(self.settings_info()?)? })),
            other => Err(AppError::not_found(format!(
                "There is nothing called {other} to read."
            ))),
        }
    }

    /// A collection as one row per item, so that it pages like every other list.
    fn collection(
        &self,
        of: &str,
        query: Option<&str>,
        limit: Option<usize>,
        cursor: Option<&str>,
    ) -> Result<Value> {
        let mut given = match query.filter(|q| !q.trim().is_empty()) {
            Some(q) => serde_json::from_str::<Value>(q)
                .ok()
                .filter(Value::is_object)
                .ok_or_else(|| AppError::invalid("query is a JSON object."))?,
            None => json!({}),
        };
        match of.strip_prefix('#') {
            Some(topic) => given["topic"] = json!(topic),
            None => given["kind"] = json!(of),
        }
        let mut spec = collections::plain_spec(&given)?;
        spec.limit = None;
        let found = self.engine.collection_query(&spec)?;
        let mut rows = Vec::new();
        for group in &found.groups {
            for row in &group.rows {
                let mut item = value(&row.item)?;
                if spec.group.is_some() {
                    item["group"] = json!(group.label);
                }
                let mut cells = Map::new();
                for (column, cell) in found.columns.iter().zip(&row.cells) {
                    if let Some(cell) = cell
                        && column.id != "name"
                    {
                        cells.insert(column.id.clone(), value(cell)?["value"].clone());
                    }
                }
                item["values"] = Value::Object(cells);
                rows.push(item);
            }
        }
        let mut out = page(rows, limit, cursor)?;
        out["total"] = json!(found.total);
        Ok(out)
    }

    fn read_note(&self, given: &str, limit: Option<usize>, cursor: Option<&str>) -> Result<Value> {
        let doc = self.engine.note_read(&self.note(given)?)?;
        let links = self.engine.connections(&doc.meta.path)?;
        let start = offset(cursor)?;
        let size = limit.unwrap_or(NOTE_PAGE).clamp(1, MAX_NOTE_PAGE);
        let total = doc.content.chars().count();
        let content: String = doc.content.chars().skip(start).take(size).collect();
        let mut out = value(&doc.meta)?;
        out["content"] = json!(content);
        out["links"] = value(links.outgoing)?;
        out["backlinks"] = value(links.backlinks)?;
        let next = start.saturating_add(size);
        if next < total {
            out["next_cursor"] = json!(next.to_string());
        }
        Ok(out)
    }

    fn settings_info(&self) -> Result<Vec<protocol::SettingInfo>> {
        let settings = self.engine.settings()?;
        let style = settings.style().to_string();
        let mut current = value(settings)?;
        // The text in use, also while it is the built-in one.
        current["writing_style"] = style.into();
        Ok(SETTINGS
            .iter()
            .map(|(key, kind, description, settable)| protocol::SettingInfo {
                key: (*key).into(),
                kind: (*kind).into(),
                description: if *settable {
                    (*description).into()
                } else {
                    format!("{description} Read only.")
                },
                value: current
                    .pointer(&format!("/{}", key.replace('.', "/")))
                    .cloned(),
                secret: false,
            })
            .collect())
    }

    fn settings(&self, args: SettingsArgs) -> Result<Value> {
        let all = self.settings_info()?;
        let known = |key: &str| {
            all.iter()
                .find(|s| s.key == key)
                .ok_or_else(|| AppError::not_found(format!("There is no setting {key}.")))
        };
        match args.op.as_str() {
            "list" => value(&all),
            "get" => match args.key.as_deref() {
                Some(key) => Ok(known(key)?.value.clone().unwrap_or(Value::Null)),
                None => Ok(Value::Object(
                    all.iter()
                        .map(|s| (s.key.clone(), s.value.clone().unwrap_or(Value::Null)))
                        .collect::<Map<_, _>>(),
                )),
            },
            "set" => {
                let key = needed(args.key.as_deref(), "key")?;
                let before = known(key)?.value.clone();
                let given = args
                    .value
                    .ok_or_else(|| AppError::invalid("Give \"value\"."))?;
                let mut patch = SettingsPatch::default();
                let mut look = self.engine.settings()?.appearance;
                match key {
                    "appearance.accent" => look.accent = colour(&given)?,
                    "appearance.base_tint" => look.base_tint = colour(&given)?,
                    "appearance.solid" => {
                        look.solid = given
                            .as_bool()
                            .ok_or_else(|| AppError::invalid("Give true or false."))?;
                    }
                    "writing_style" => {
                        let text = given
                            .as_str()
                            .ok_or_else(|| AppError::invalid("Give a text."))?;
                        patch.writing_style = Some(text.to_string());
                    }
                    _ => {
                        return Err(AppError::invalid(format!(
                            "{key} can only be changed by the owner, in Engram."
                        )));
                    }
                }
                if key.starts_with("appearance.") {
                    patch.appearance = Some(look);
                }
                let change = self
                    .engine
                    .settings_set_for_agent(&format!("Changed the setting {key}"), patch)?;
                let after = self
                    .settings_info()?
                    .into_iter()
                    .find(|s| s.key == key)
                    .and_then(|s| s.value);
                Ok(json!({
                    "before": before,
                    "after": after,
                    "change_id": change.map(|id| id.to_string()),
                }))
            }
            other => Err(AppError::invalid(format!(
                "settings has no operation {other}."
            ))),
        }
    }

    /// The history entries an id stands for: one entry (`h5`), or what a request did.
    fn entries(&self, id: &str) -> Result<Vec<i64>> {
        if let Some(entry) = id.strip_prefix('h') {
            return entry
                .parse()
                .map(|e| vec![e])
                .map_err(|_| AppError::not_found(format!("There is no history entry {id}.")));
        }
        Ok(self.engine.request_get(request_number(id)?)?.history_ids)
    }

    fn history_list(
        &self,
        id: Option<&str>,
        limit: Option<usize>,
        cursor: Option<&str>,
    ) -> Result<Value> {
        let requests = self.engine.requests_list(usize::MAX)?;
        let request_of = |entry: i64| {
            requests
                .iter()
                .find(|r| r.history_ids.contains(&entry))
                .map(|r| r.id.to_string())
        };
        let mut items = Vec::new();
        match id {
            None => {
                for row in self.engine.history_requests(usize::MAX)? {
                    let mut item = value(&row)?;
                    if let Some(map) = item.as_object_mut() {
                        map.remove("id");
                    }
                    item["request_id"] = json!(entry(row.id.0));
                    item["request"] = json!(request_of(row.id.0));
                    items.push(item);
                }
                // A change made outside a request (a direct action, a setting, an edit by hand)
                // is listed on its own, as History shows it, or it could not be found and undone.
                for row in self.engine.history_changes(&HistoryQuery::default())? {
                    if row.request.is_some() || row.undoes.is_some() {
                        continue;
                    }
                    items.push(json!({
                        "change_id": row.id.0.to_string(),
                        "at": row.at,
                        "origin": row.origin,
                        "text": format!("{}: {}", row.label, row.target.id),
                        "undone": row.undone_by.is_some(),
                        "undo": "undo_change with this change_id as id",
                    }));
                }
                items.sort_by(|a, b| b["at"].as_str().cmp(&a["at"].as_str()));
            }
            Some(id) => {
                for of in self.entries(id)? {
                    let changes = self.engine.history_changes(&HistoryQuery {
                        request: Some(of),
                        ..Default::default()
                    })?;
                    for row in changes {
                        let mut item = value(&row)?;
                        item["id"] = json!(row.id.0.to_string());
                        item["request_id"] = json!(entry(of));
                        items.push(item);
                    }
                }
            }
        }
        page(items, limit, cursor)
    }

    /// A connected agent never undoes a change of the switch that lets it in.
    fn guard_access(&self, entries: &[i64], changes: &[i64]) -> Result<()> {
        let rows = self.engine.history_changes(&HistoryQuery::default())?;
        let touches = rows.iter().any(|row| {
            row.target.kind == "setting"
                && row.target.id == "agent_access"
                && (changes.contains(&row.id.0)
                    || row.request.is_some_and(|r| entries.contains(&r.0)))
        });
        if touches {
            return Err(AppError::invalid(
                "Whether connected agents can use Engram is changed by the owner, in Engram.",
            ));
        }
        Ok(())
    }

    fn history(&self, args: HistoryArgs) -> Result<Value> {
        let ctx = ChangeCtx {
            origin: Origin::Agent(caller()),
            ..ChangeCtx::user("Undo")
        };
        let change = |id: &str| {
            id.parse::<i64>()
                .map_err(|_| AppError::not_found(format!("There is no change {id}.")))
        };
        match args.op.as_str() {
            "list" => self.history_list(
                args.request_id.as_deref(),
                args.limit,
                args.cursor.as_deref(),
            ),
            "undo_change" => {
                let id = change(needed(args.id.as_deref(), "id")?)?;
                self.guard_access(&[], &[id])?;
                outcome(vec![self.engine.history_undo_change(&ctx, id)?])
            }
            "undo_some" => {
                let ids = args
                    .ids
                    .iter()
                    .map(|id| change(id))
                    .collect::<Result<Vec<_>>>()?;
                self.guard_access(&[], &ids)?;
                outcome(vec![self.engine.history_undo_some(&ctx, &ids)?])
            }
            "undo_request" => {
                let id = needed(args.request_id.as_deref(), "request_id")?;
                let entries = self.entries(id)?;
                let working = self.engine.requests_list(usize::MAX)?.iter().any(|r| {
                    r.state == State::Running
                        && (r.id.to_string() == id
                            || r.history_ids.iter().any(|h| entries.contains(h)))
                });
                if working {
                    return Err(AppError::new(
                        "busy",
                        "That request is still being carried out. Cancel it or wait.",
                    ));
                }
                if entries.is_empty() {
                    return Err(AppError::not_found("That request changed nothing."));
                }
                self.guard_access(&entries, &[])?;
                let done = entries
                    .iter()
                    .map(|e| self.engine.history_undo_request(&ctx, *e))
                    .collect::<Result<Vec<_>>>()?;
                outcome(done)
            }
            other => Err(AppError::invalid(format!(
                "history has no operation {other}."
            ))),
        }
    }

    fn action(&self, args: ActionArgs) -> Result<Value> {
        let given = args.args;
        let ctx = |label: &str| ChangeCtx {
            origin: Origin::Agent(caller()),
            ..ChangeCtx::user(label)
        };
        match args.name.as_str() {
            "daily_note" => {
                Ok(json!({ "path": self.engine.daily_note(&ctx("Open today's note"))? }))
            }
            "journal_add" => {
                let text = text_of(&given, "text")?;
                let path = self
                    .engine
                    .journal_add(&ctx("Added to the journal"), text)?;
                Ok(json!({ "path": path }))
            }
            "set_action_step" => {
                let path = self.note(text_of(&given, "note")?)?;
                let line = given["line"]
                    .as_u64()
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or_else(|| AppError::invalid("Give \"line\"."))?;
                let state = match given.get("state").filter(|s| !s.is_null()) {
                    Some(state) => Some(
                        serde_json::from_value(state.clone())
                            .map_err(|_| AppError::invalid("That is not a state of a step."))?,
                    ),
                    None => None,
                };
                let written = self.engine.step_set(
                    &ctx("Change action step"),
                    &path,
                    line,
                    text_of(&given, "written")?,
                    state,
                    given["text"].as_str(),
                )?;
                Ok(json!({ "path": path, "written": written }))
            }
            "extract_from_note" => {
                let path = self.note(text_of(&given, "note")?)?;
                let words = text_of(&given, "instruction")?.trim().to_string();
                let view = self.engine.request_submit(NewRequest {
                    text: words.clone(),
                    user_words: Some(words),
                    origin: Requester::Agent(caller()),
                    options: Options {
                        note: Some(path),
                        ..Options::default()
                    },
                    ..NewRequest::default()
                })?;
                value(protocol::Accepted {
                    request_id: view.id.to_string(),
                })
            }
            "join_ideas" => {
                let keep = self.note(text_of(&given, "keep")?)?;
                let other = self.note(text_of(&given, "other")?)?;
                let request = self
                    .engine
                    .upkeep_apply(&ctx("Join ideas"), &UpkeepAction::JoinIdeas { keep, other })?;
                Ok(json!({ "history_request": request }))
            }
            "set_property" => {
                let path = self.note(text_of(&given, "note")?)?;
                let key = text_of(&given, "key")?;
                let new = given
                    .get("value")
                    .ok_or_else(|| AppError::invalid("Give \"value\"."))?;
                self.engine.property_set(
                    &ctx("Change a property"),
                    &path,
                    key,
                    plain_value(key, new)?,
                )?;
                Ok(json!({ "path": path }))
            }
            "rename_topic" => {
                let done = self.engine.tag_rename(
                    &ctx("Rename topic"),
                    text_of(&given, "from")?,
                    text_of(&given, "to")?,
                )?;
                Ok(json!({ "notes_changed": done.notes,
                           "request_id": entry(done.request) }))
            }
            "append" => {
                let path = self.note(text_of(&given, "note")?)?;
                let text = text_of(&given, "text")?;
                self.engine.note_append(&ctx("Add to note"), &path, text)?;
                Ok(json!({ "path": path }))
            }
            "create_note" => {
                let path = self.engine.note_create(
                    &ctx("Create note"),
                    given["folder"].as_str().unwrap_or_default(),
                    text_of(&given, "title")?,
                    None,
                    Some(text_of(&given, "text")?.to_string()),
                )?;
                Ok(json!({ "path": path }))
            }
            other => Err(AppError::not_found(format!("There is no action {other}."))),
        }
    }

    fn open(&self, args: OpenArgs) -> Result<Value> {
        let id = args.id.as_deref();
        let (what, target) = match args.what.as_str() {
            // Without a vault there is only the window to show.
            "item" if !self.engine.has_vault() => (None, None),
            "item" => (Some("note"), Some(self.note(needed(id, "id")?)?)),
            "request" => (Some("request"), id.map(str::to_string)),
            "review" => (Some("review"), id.map(str::to_string)),
            "setting" => (Some("settings"), None),
            "history" => (Some("history"), None),
            other => {
                return Err(AppError::invalid(format!("Engram cannot show {other}.")));
            }
        };
        (self.show)();
        if let Some(what) = what {
            self.engine.open_in_app(what, target.as_deref());
        }
        Ok(json!({}))
    }

    /// The owner's own kinds, as a sentence; nothing when there are none.
    fn own_kinds(&self) -> Result<String> {
        let lists = self.engine.lists()?;
        let names: Vec<&str> = lists.own_kinds().map(|k| k.name.as_str()).collect();
        Ok(match names.is_empty() {
            true => String::new(),
            false => format!(
                " The owner also keeps kinds of their own: {}.",
                names.join(", ")
            ),
        })
    }

    async fn run(&self, name: &str, args: Value) -> Result<Value> {
        match name {
            "describe" => value(protocol::Describe {
                app:
                    "Engram: the owner's second brain, one folder of linked Markdown notes holding \
                     sources, ideas, concepts, questions, journal entries, notes and boards. \
                     What is listed here is done directly. Everything else the owner could ask \
                     (write, edit, rename, move, tag, delete or reorganise notes, add a source) is \
                     handed to Engram's Assistant with request; its changes are in the history and \
                     can be undone, and it asks the owner in Engram's window before a deletion of \
                     many notes."
                        .to_string()
                        + &self.own_kinds()?,
                version: env!("CARGO_PKG_VERSION").into(),
                read: read_kinds(),
                workflows: workflows(),
                actions: actions(),
                settings: self.settings_info()?,
            }),
            "read" => self.read(parse(args)?),
            "workflow" => self.workflow(parse(args)?),
            "request" => self.request(parse(args)?),
            "progress" => self.progress(parse(args)?).await,
            "open" => self.open(parse(args)?),
            "settings" => self.settings(parse(args)?),
            "history" => self.history(parse(args)?),
            "action" => self.action(parse(args)?),
            other => Err(AppError::not_found(format!(
                "There is no function {other}."
            ))),
        }
    }
}

/// What a workflow's input may carry besides its own arguments.
#[derive(Default, serde::Deserialize)]
#[serde(default)]
struct RequestExtra {
    user_words: String,
    files: Vec<String>,
    review: Option<protocol::Review>,
    preset: Option<String>,
}

/// One undo, or those of a request that changed both notes and settings, as one outcome.
fn outcome(done: Vec<UndoOutcome>) -> Result<Value> {
    let mut undone = Vec::new();
    let mut conflicts = Vec::new();
    let mut entries = Vec::new();
    for one in done {
        entries.push(entry(one.request.0));
        undone.extend(one.undone.iter().map(|c| c.0.to_string()));
        conflicts.extend(one.conflicts);
    }
    let mut out = json!({
        "request_id": entries.first(),
        "undone": undone,
        "conflicts": value(&conflicts)?,
    });
    if !conflicts.is_empty() {
        out["note"] = json!(
            "Some were changed again later and were left as they are. The owner settles them in \
             Engram's History."
        );
    }
    Ok(out)
}

// The signature `async_trait` gives the library's trait.
impl ToolHost for Functions {
    fn tools(&self) -> Vec<ToolDef> {
        protocol::app_tools()
    }

    fn call<'a, 'b, 'c>(
        &'a self,
        name: &'b str,
        args: Value,
    ) -> Pin<Box<dyn Future<Output = ToolResult> + Send + 'c>>
    where
        'a: 'c,
        'b: 'c,
        Self: 'c,
    {
        Box::pin(async move {
            match self.run(name, args).await {
                Ok(result) => ToolResult::ok(result.to_string()),
                Err(e) => {
                    ToolResult::error(json!({ "kind": e.kind, "message": e.message }).to_string())
                }
            }
        })
    }
}
