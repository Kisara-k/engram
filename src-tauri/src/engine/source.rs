//! "Add a source" as the engine runs it: the saved job of a request, the workflow in `ai::source`,
//! and the review the user decides. A review is named by the id of its request and is kept with the
//! saved requests, so it survives closing the app. No lock is held across a model call.

use super::{Engine, VAULT_GONE};
use crate::ai::source::{
    self, Cite, Doc, Entry, Importance, Link, Note, Notes, Place, Report, Review, Run, Status, Step,
};
use crate::changes::{ChangeCtx, Origin};
use crate::error::{AppError, Result};
use crate::index::{TagNode, key_terms};
use crate::markdown;
use crate::notes::{self, Workspace};
use crate::requests::{Failure, Request, Requester, State};
use crate::vault;
use agent_kit::history::{Filter, RequestId};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use tokio_util::sync::CancellationToken;

/// The most of one note shown to the model that judges an idea.
const EXCERPT_CHARS: usize = 600;

/// What is saved for a request that adds a source.
#[derive(Serialize, Deserialize)]
struct SourceJob {
    instruction: String,
    doc: Doc,
    /// The user's words said to add without a review.
    skip: bool,
    /// `None` until the source has been read and compared.
    review: Option<Review>,
    /// The file the source was read from, to be kept with it. Not pasted text.
    #[serde(default)]
    original: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Counts {
    pub ideas: usize,
    pub high: usize,
    /// What saving would write.
    pub ticked: usize,
    pub links: usize,
}

/// A review as callers see it.
#[derive(Debug, Clone, Serialize)]
pub struct ReviewView {
    pub id: i64,
    pub request_state: State,
    #[serde(flatten)]
    pub review: Review,
    pub counts: Counts,
}

/// What the user changed. Only what is given changes.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ReviewPatch {
    pub ideas: Vec<IdeaPatch>,
    /// Ticks (or unticks) every idea.
    pub tick_all: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct IdeaPatch {
    pub id: u32,
    pub ticked: Option<bool>,
    pub importance: Option<Importance>,
    pub title: Option<String>,
    pub body: Option<String>,
    /// Empty takes the topic away.
    pub topic: Option<String>,
    pub tags: Option<Vec<String>>,
    pub concepts: Option<Vec<String>>,
    /// Empty takes the quote away.
    pub quote: Option<String>,
    pub examples: Option<Vec<String>>,
    pub actions: Option<Vec<Step>>,
    pub evidence: Option<Vec<Cite>>,
    pub place: Option<Place>,
    /// Replaces the idea's links.
    pub links: Option<Vec<Link>>,
}

fn view(id: i64, request_state: State, review: Review) -> ReviewView {
    let counts = Counts {
        ideas: review.ideas.len(),
        high: review
            .ideas
            .iter()
            .filter(|i| i.importance == Importance::High)
            .count(),
        ticked: review.picked().count(),
        links: review
            .picked()
            .flat_map(|i| &i.links)
            .filter(|l| l.ticked)
            .count(),
    };
    ReviewView {
        id,
        request_state,
        review,
        counts,
    }
}

/// Looks each quote up again, so that a review shows what saving will link.
fn find_passages(doc: &Doc, review: &mut Review) {
    let layout = doc.layout();
    for idea in &mut review.ideas {
        doc.find_passages(&layout, idea);
    }
}

fn open_in(ws: &Workspace, vault: &str) -> Result<()> {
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
            "This was asked for another location of the second brain.",
        ))
    }
}

/// Notes that are only records are neither compared with nor linked.
fn linkable(ws: &Workspace, path: &str) -> bool {
    path != "log.md" && ws.index.get(path).is_some_and(|r| r.kind != "source-text")
}

fn note_at(ws: &Workspace, path: &str) -> Note {
    let content = ws.vault.read(path).unwrap_or_default();
    Note {
        excerpt: markdown::body(&content)
            .trim()
            .chars()
            .take(EXCERPT_CHARS)
            .collect(),
        name: vault::stem_of(path).to_string(),
        path: path.to_string(),
    }
}

/// The first sentence of a note's text, past its headings, for the catalogue.
fn first_sentence(body: &str) -> String {
    let line = body
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with(['#', '>', '-', '|', '`']))
        .unwrap_or_default();
    let end = line.find(". ").map_or(line.len(), |at| at + 1);
    line[..end].chars().take(200).collect()
}

struct VaultNotes<'a> {
    engine: &'a Engine,
    vault: &'a str,
}

impl VaultNotes<'_> {
    fn read<T: Default>(&self, f: impl FnOnce(&Workspace) -> T) -> T {
        self.engine
            .with_ws(|ws| {
                open_in(ws, self.vault)?;
                Ok(f(ws))
            })
            .unwrap_or_default()
    }
}

impl Notes for VaultNotes<'_> {
    fn concepts(&self) -> Vec<String> {
        self.read(|ws| ws.index.names_of_kind("concept"))
    }

    fn similar(&self, text: &str, limit: usize) -> Vec<Note> {
        let mut seen = HashSet::new();
        let mut terms = key_terms(text);
        terms.retain(|t| seen.insert(t.clone()));
        terms.truncate(24);
        self.read(|ws| {
            ws.index
                .search_any(&terms, limit * 2)
                .into_iter()
                .filter(|hit| linkable(ws, &hit.path))
                .take(limit)
                .map(|hit| note_at(ws, &hit.path))
                .collect()
        })
    }

    fn topics(&self) -> Vec<(String, usize)> {
        fn walk(nodes: &[TagNode], out: &mut Vec<(String, usize)>) {
            for node in nodes {
                out.push((node.tag.clone(), node.count));
                walk(&node.children, out);
            }
        }
        self.read(|ws| {
            let mut out = Vec::new();
            walk(&ws.index.tag_tree(), &mut out);
            out
        })
    }

    fn catalogue(&self, terms_of: &str) -> Vec<Entry> {
        let mut seen = HashSet::new();
        let mut terms = key_terms(terms_of);
        terms.retain(|t| seen.insert(t.clone()));
        terms.truncate(64);
        self.read(|ws| {
            let closest: HashMap<String, usize> = ws
                .index
                .search_any(&terms, 400)
                .into_iter()
                .enumerate()
                .map(|(i, hit)| (hit.path, i))
                .collect();
            let mut ideas: Vec<(usize, String)> = ws
                .index
                .paths_of_kind("idea")
                .into_iter()
                .filter(|path| linkable(ws, path))
                .map(|path| (closest.get(&path).copied().unwrap_or(usize::MAX), path))
                .collect();
            ideas.sort();
            ideas
                .into_iter()
                .map(|(_, path)| {
                    let content = ws.vault.read(&path).unwrap_or_default();
                    Entry {
                        name: vault::stem_of(&path).to_string(),
                        line: first_sentence(markdown::body(&content)),
                    }
                })
                .collect()
        })
    }

    fn note(&self, path: &str) -> Option<Note> {
        self.read(|ws| linkable(ws, path).then(|| note_at(ws, path)))
    }

    fn resolve(&self, name: &str) -> Option<String> {
        self.read(|ws| {
            ws.index
                .resolve(name, "Ideas/x.md")
                .filter(|path| linkable(ws, path))
        })
    }
}

fn origin_of(request: &Request) -> Origin {
    match request.origin {
        Requester::User => Origin::AppAi,
        Requester::Franziska => Origin::Franziska,
    }
}

fn summary_of(title: &str, report: &Report) -> String {
    let count = |n: usize| format!("{n} new {}", if n == 1 { "note" } else { "notes" });
    let mut text = format!("Added {title}: {}", count(report.new_notes.len()));
    match report.added_to.len() {
        0 => {}
        1 => text.push_str(", added to 1 note"),
        n => text.push_str(&format!(", added to {n} notes")),
    }
    text.push('.');
    text
}

/// The first line of the instruction as the history's name for the request, cut between words.
fn history_label(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default().trim();
    if line.chars().count() <= 100 {
        return line.to_string();
    }
    let cut: String = line.chars().take(97).collect();
    let words = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);
    format!("{words}...")
}

impl Engine {
    /// The source's name and the number of ideas of a request whose review is ready.
    pub(super) fn waiting_review(&self, id: i64) -> Result<Option<(String, usize)>> {
        Ok(self
            .source_job(id)?
            .and_then(|job| job.review)
            .map(|review| (review.title, review.ideas.len())))
    }

    fn source_job(&self, id: i64) -> Result<Option<SourceJob>> {
        self.request_store()?
            .review(id)?
            .map(|data| {
                serde_json::from_str(&data).map_err(|e| {
                    AppError::new("requests", format!("The saved review is broken: {e}"))
                })
            })
            .transpose()
    }

    fn save_source_job(&self, id: i64, job: &SourceJob) -> Result<()> {
        let data = serde_json::to_string(job)
            .map_err(|e| AppError::new("requests", format!("The review was not saved: {e}")))?;
        self.request_store()?.save_review(id, &data)
    }

    fn saved_review(&self, id: i64) -> Result<(Request, SourceJob, Review)> {
        let request = self.request_store()?.get(id)?;
        let gone = || AppError::not_found("That request has no review.");
        let job = self.source_job(id)?.ok_or_else(gone)?;
        let review = job.review.clone().ok_or_else(gone)?;
        Ok((request, job, review))
    }

    /// Says why a task cannot run, for example that no model is chosen for it.
    pub(crate) fn model_ready(&self, task: &str) -> Result<()> {
        self.inner.model.available(task)
    }

    /// True when this request is adding a source, so it needs no more from the Assistant.
    pub(crate) fn source_pending(&self, id: i64) -> Result<bool> {
        Ok(self.source_job(id)?.is_some())
    }

    /// Keeps what a request is to add; `source_run` does the work.
    pub(crate) fn source_prepare(
        &self,
        id: i64,
        instruction: String,
        doc: Doc,
        skip: bool,
        original: Option<String>,
    ) -> Result<()> {
        // Pasted text is kept by the request as a file of Engram's own: it has no original.
        let pasted = self.inner.config_dir.join("attachments");
        let original = original.filter(|file| !Path::new(file).starts_with(&pasted));
        if doc.sections.is_empty() {
            return Err(AppError::invalid(
                "No readable text was found in this source.",
            ));
        }
        self.save_source_job(
            id,
            &SourceJob {
                instruction,
                doc,
                skip,
                review: None,
                original,
            },
        )
    }

    /// Records how the work on a source ended.
    fn source_settle(
        &self,
        id: i64,
        state: State,
        summary: Option<String>,
        error: Option<Failure>,
    ) -> Result<()> {
        let stopped = match state {
            State::Done | State::NeedsReview => None,
            _ => Some(
                error
                    .as_ref()
                    .map_or("The request has not finished.", |e| e.message.as_str())
                    .to_string(),
            ),
        };
        let (request, ()) = self.request_update(id, |r| {
            r.state = state;
            r.error = error;
            if summary.is_some() {
                r.summary = summary;
            }
            Ok(())
        })?;
        let history: Vec<i64> = [request.history_id, request.settings_history_id]
            .into_iter()
            .flatten()
            .collect();
        self.end_history(&history, stopped.as_deref());
        Ok(())
    }

    /// Reads and compares the source of a request, then asks for the review or, when the user's
    /// words said so, saves what is ticked.
    pub(crate) async fn source_run(&self, id: i64, cancel: CancellationToken) -> Result<()> {
        match self.source_work(id, &cancel).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind == VAULT_GONE => self.source_settle(id, State::Waiting, None, None),
            Err(e) if e.kind == "cancelled" || cancel.is_cancelled() => {
                self.source_settle(id, State::Cancelled, None, None)
            }
            Err(e) => self.source_settle(
                id,
                State::Failed,
                None,
                Some(Failure {
                    kind: e.kind.to_string(),
                    message: e.message,
                }),
            ),
        }
    }

    async fn source_work(&self, id: i64, cancel: &CancellationToken) -> Result<()> {
        let request = self.request_store()?.get(id)?;
        let mut job = self
            .source_job(id)?
            .ok_or_else(|| AppError::not_found("The source of this request is gone."))?;
        if job.review.is_none() {
            self.with_ws(|ws| open_in(ws, &request.vault))?;
            let model = self.inner.model.clone();
            let notes = VaultNotes {
                engine: self,
                vault: &request.vault,
            };
            let progress = |line: String| {
                let _ = self.request_update(id, |r| {
                    r.progress.push(line);
                    Ok(())
                });
            };
            let run = Run {
                model: model.as_ref(),
                notes: &notes,
                preset: request.options.preset.as_deref(),
                cancel,
                progress: &progress,
            };
            let review = run.review(&job.doc, &job.instruction).await?;
            if cancel.is_cancelled() {
                return Err(AppError::cancelled());
            }
            // Another vault by now would have given no notes to compare with.
            self.with_ws(|ws| open_in(ws, &request.vault))?;
            job.review = Some(review);
        }
        let Some(review) = job.review.as_mut() else {
            return Err(AppError::not_found("That request has no review."));
        };
        if review.status == Status::Discarded {
            review.status = Status::Open;
        }
        let (status, title, ideas) = (review.status, review.title.clone(), review.ideas.len());
        self.save_source_job(id, &job)?;
        self.request_update(id, |r| {
            r.review_ref = Some(id.to_string());
            Ok(())
        })?;
        if status == Status::Applied {
            return self.source_settle(id, State::Done, None, None);
        }
        if job.skip {
            self.review_write(id, State::Running)?;
            return Ok(());
        }
        let summary = format!(
            "{ideas} {} from \"{title}\" {} waiting for your review. Nothing is saved yet.",
            if ideas == 1 { "idea" } else { "ideas" },
            if ideas == 1 { "is" } else { "are" }
        );
        self.source_settle(id, State::NeedsReview, Some(summary), None)
    }

    pub fn review_get(&self, id: i64) -> Result<ReviewView> {
        let (request, job, mut review) = self.saved_review(id)?;
        find_passages(&job.doc, &mut review);
        self.with_ws(|ws| open_in(ws, &request.vault))?;
        Ok(view(id, request.state, review))
    }

    /// Takes over the user's changes to a review that is still waiting. Places and links may only
    /// name notes the vault has.
    pub fn review_update(&self, id: i64, patch: ReviewPatch) -> Result<ReviewView> {
        // Under the workspace lock, so that two changes do not lose each other's.
        self.with_ws(|ws| {
            let (request, mut job, mut review) = self.saved_review(id)?;
            open_in(ws, &request.vault)?;
            if request.state != State::NeedsReview || review.status != Status::Open {
                return Err(AppError::invalid("This review is no longer waiting."));
            }
            let note = |path: &str| {
                ws.index
                    .resolve(path, "Ideas/x.md")
                    .filter(|p| linkable(ws, p))
                    .ok_or_else(|| AppError::not_found(format!("There is no note {path}.")))
            };
            if let Some(ticked) = patch.tick_all {
                for idea in &mut review.ideas {
                    idea.ticked = ticked;
                }
            }
            for change in patch.ideas {
                let idea = review
                    .ideas
                    .iter_mut()
                    .find(|i| i.id == change.id)
                    .ok_or_else(|| AppError::not_found("That idea is not in this review."))?;
                if let Some(place) = change.place {
                    idea.place = match place {
                        Place::New => Place::New,
                        Place::AddTo { note: path } => Place::AddTo { note: note(&path)? },
                        Place::Covered { note: path } => Place::Covered { note: note(&path)? },
                    };
                }
                if let Some(links) = change.links {
                    idea.links = links
                        .into_iter()
                        .map(|l| {
                            Ok(Link {
                                note: note(&l.note)?,
                                ..l
                            })
                        })
                        .collect::<Result<_>>()?;
                }
                if let Some(title) = change.title {
                    let title = title.trim().to_string();
                    if title.is_empty() {
                        return Err(AppError::invalid("An idea needs a title."));
                    }
                    idea.title = title;
                }
                idea.ticked = change.ticked.unwrap_or(idea.ticked);
                idea.importance = change.importance.unwrap_or(idea.importance);
                if let Some(body) = change.body {
                    idea.body = body;
                }
                if let Some(examples) = change.examples {
                    idea.examples = examples;
                }
                if let Some(actions) = change.actions {
                    idea.actions = actions;
                }
                if let Some(evidence) = change.evidence {
                    idea.evidence = evidence;
                }
                if let Some(topic) = change.topic {
                    let topic = markdown::clean_tag(&topic);
                    if topic != idea.topic {
                        idea.topic = topic;
                        idea.topic_reason.clear();
                    }
                }
                if let Some(tags) = change.tags {
                    idea.tags = tags
                        .iter()
                        .map(|t| markdown::clean_tag(t))
                        .filter(|t| !t.is_empty())
                        .collect();
                }
                if let Some(concepts) = change.concepts {
                    idea.concepts = concepts;
                }
                if let Some(quote) = change.quote {
                    idea.quote = Some(quote.trim().to_string()).filter(|q| !q.is_empty());
                }
            }
            find_passages(&job.doc, &mut review);
            job.review = Some(review.clone());
            self.save_source_job(id, &job)?;
            Ok(view(id, request.state, review))
        })
    }

    /// Saves what is ticked, as one request in the history, and finishes the request.
    pub fn review_apply(&self, id: i64) -> Result<ReviewView> {
        self.review_write(id, State::NeedsReview)
    }

    fn review_write(&self, id: i64, expected: State) -> Result<ReviewView> {
        let waiting = || AppError::invalid("This review is no longer waiting.");
        let (request, _, review) = self.saved_review(id)?;
        if request.state != expected || review.status != Status::Open {
            return Err(waiting());
        }
        self.with_ws(|ws| open_in(ws, &request.vault))?;
        let origin = origin_of(&request);
        let history = match request.history_id {
            Some(history) => Some(history),
            None => {
                let text = history_label(&request.text);
                let history = self
                    .scoped(&request.vault)
                    .begin_history(origin, &text, false)?;
                self.request_update(id, |r| {
                    r.history_id = history;
                    Ok(())
                })?;
                history
            }
        };
        let ctx = ChangeCtx {
            request: history,
            origin,
            label: "Add source".into(),
            depends_on: None,
        };
        let journals = self.inner.log.history();
        // The writer asks right after each write, under the lock that lets no one else write.
        let last = || {
            let journal = journals?.vault().ok()?;
            let rows = journal.list(Filter {
                request: Some(RequestId(history?)),
                limit: Some(1),
                ..Filter::default()
            });
            rows.ok()?.first().map(|r| r.id.0)
        };
        let written = self.write(|ws| {
            open_in(ws, &request.vault)?;
            // Read again under the lock: only one caller gets to save.
            let (_, mut job, mut review) = self.saved_review(id)?;
            if review.status != Status::Open {
                return Err(waiting());
            }
            let original = job.original.as_deref().map(Path::new);
            let report = source::apply(
                ws,
                &ctx,
                &review,
                &job.doc,
                original,
                &notes::today(),
                &last,
            )?;
            review.status = Status::Applied;
            review.report = Some(report);
            job.review = Some(review.clone());
            self.save_source_job(id, &job)?;
            Ok(review)
        });
        let review = match written {
            Ok(review) => review,
            Err(e) => {
                if let Some(history) = history {
                    self.end_history(&[history], Some(&e.message));
                }
                return Err(e);
            }
        };
        let summary = review
            .report
            .as_ref()
            .map(|report| summary_of(&review.title, report));
        self.source_settle(id, State::Done, summary, None)?;
        Ok(view(id, State::Done, review))
    }

    /// Drops a waiting review. Nothing is written.
    pub fn review_discard(&self, id: i64) -> Result<ReviewView> {
        let review = self.with_ws(|_| {
            let (request, mut job, mut review) = self.saved_review(id)?;
            if request.state != State::NeedsReview || review.status != Status::Open {
                return Err(AppError::invalid("This review is no longer waiting."));
            }
            review.status = Status::Discarded;
            job.review = Some(review.clone());
            self.save_source_job(id, &job)?;
            Ok(review)
        })?;
        let summary = "Discarded. Nothing was added.".to_string();
        self.source_settle(id, State::Cancelled, Some(summary), None)?;
        Ok(view(id, State::Cancelled, review))
    }

    /// Keeps pasted text as a file that a request can attach, and gives its path.
    pub fn attach_text(&self, title: &str, text: &str) -> Result<String> {
        if text.trim().is_empty() {
            return Err(AppError::invalid("Paste some text first."));
        }
        let title = match title.trim() {
            "" => text
                .lines()
                .map(|l| l.trim().trim_start_matches('#').trim())
                .find(|l| !l.is_empty())
                .unwrap_or_default()
                .chars()
                .take(60)
                .collect(),
            given => given.to_string(),
        };
        let folder = self.inner.config_dir.join("attachments").join(format!(
            "{}-{}",
            chrono::Utc::now().timestamp_millis(),
            self.next_id("text")
        ));
        std::fs::create_dir_all(&folder)?;
        let path = folder.join(format!("{}.md", vault::sanitize_name(&title)));
        std::fs::write(&path, text)?;
        Ok(path.display().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::model::{Reply, Scripted};
    use crate::ai::source::{Relation, Strength, skips_review};
    use crate::changes::JournalLog;
    use crate::engine::EventSink;
    use crate::markdown::PropValue;
    use crate::requests::{NewRequest, Options, RequestView, Review as ReviewOption};
    use serde_json::{Value, json};
    use std::fs;
    use std::sync::Arc;
    use std::time::Duration;
    use tempfile::TempDir;

    struct Silent;

    impl EventSink for Silent {
        fn emit(&self, _name: &str, _payload: Value) {}
    }

    const SLEEP: &str = "---\ntype: idea\n---\nSleep fixes memory of what was studied.\n\n## Why\nThe brain replays it.\n";
    const SPACING: &str =
        "---\ntype: idea\n---\nSpacing practice sessions improves memory over cramming.\n";
    const RETRIEVAL: &str =
        "---\ntype: idea\n---\nRecalling from memory strengthens it more than rereading.\n";
    const CONCEPT: &str = "---\ntype: concept\n---\nKeeping what was learned.\n";
    const PASSAGE: &str =
        "Testing yourself beats rereading for memory. Naps help memory. Space your practice.";

    fn vault_notes() -> Vec<(&'static str, &'static str)> {
        vec![
            ("Ideas/Sleep helps memory.md", SLEEP),
            ("Ideas/Spacing beats cramming.md", SPACING),
            ("Ideas/Retrieval practice.md", RETRIEVAL),
            ("Concepts/Memory.md", CONCEPT),
            ("log.md", "# Log\n"),
        ]
    }

    fn idea(title: &str, body: &str, concepts: &[&str]) -> Value {
        json!({ "title": title, "explanation": body, "examples": ["Flash cards."],
                "actions": ["Close the book and recall."], "quote": "Space your practice.",
                "tags": ["learning"], "concepts": concepts })
    }

    /// The Assistant's call, the extraction and the judgement.
    fn script(review: &str) -> Vec<Result<Reply>> {
        let extraction = json!({
            "summary": "How to remember what you study.",
            "ideas": [
                idea("Naps aid recall", "A short nap helps memory keep what was studied.", &["Memory", "Napping", "Consolidation"]),
                idea("Testing yourself beats rereading", "Recall practice builds memory that lasts.", &["Memory", "Testing Effect", "Consolidation"]),
                idea("Spacing matters", "Practice spread over days is remembered better.", &["Memory"]),
                idea("Mix problem types", "Interleaving memory practice helps choose a method.", &["Testing Effect"]),
            ],
            "concepts": [{ "name": "Testing Effect", "definition": "Being tested improves memory." },
                         { "name": "Consolidation", "definition": "Memories settle over time." }]
        });
        let judgement = json!({ "ideas": [
            { "id": 1, "importance": "high", "rank": 2, "reason": "Extends Sleep helps memory.",
              "place": "add_to", "note": "Ideas/Sleep helps memory", "links": [
                { "note": "Sleep helps memory", "relation": "supports", "strength": "strong" },
                { "note": "Spacing beats cramming", "relation": "applies_to", "strength": "medium" } ] },
            { "id": 2, "importance": "high", "rank": 1, "reason": "New evidence for Retrieval practice.",
              "place": "new", "note": null, "links": [
                { "note": "Retrieval practice", "relation": "supports", "strength": "strong" },
                { "note": "Spacing beats cramming", "relation": "example_of", "strength": "weak" },
                { "note": "A note the model made up", "relation": "supports", "strength": "strong" },
                { "note": "log", "relation": "supports", "strength": "strong" } ] },
            { "id": 3, "importance": "high", "rank": 3, "reason": "Spacing beats cramming says it.",
              "place": "covered", "note": "Spacing beats cramming", "links": [] },
            { "id": 4, "importance": "low", "rank": 4, "reason": "Nothing in your notes uses it.",
              "place": "add_to", "note": "An invented note", "links": [] }
        ] });
        vec![
            Ok(Reply::Tools(
                vec![(
                    "add_source".into(),
                    json!({ "instruction": "Extract key insights", "file": "Study.md", "review": review }),
                )],
                String::new(),
            )),
            Ok(Reply::Structured(extraction)),
            Ok(Reply::Structured(json!({ "ideas": [], "same": [] }))),
            Ok(Reply::Structured(judgement)),
        ]
    }

    struct Fixture {
        engine: Engine,
        model: Arc<Scripted>,
        vault: TempDir,
        config: TempDir,
    }

    async fn open(config: &TempDir, vault: &TempDir, model: Arc<Scripted>) -> Engine {
        let log = Arc::new(JournalLog::new(config.path().to_path_buf()));
        let engine =
            Engine::new(config.path().into(), "test", Arc::new(Silent), log).with_model(model);
        engine
            .vault_open(&ChangeCtx::user("Open"), vault.path().to_str().unwrap())
            .await
            .unwrap();
        engine.start_requests();
        engine
    }

    impl Fixture {
        async fn new(replies: Vec<Result<Reply>>) -> Fixture {
            let vault = tempfile::tempdir().unwrap();
            let config = tempfile::tempdir().unwrap();
            for (path, content) in vault_notes() {
                let path = vault.path().join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, content).unwrap();
            }
            let model = Arc::new(Scripted::with(replies));
            let engine = open(&config, &vault, model.clone()).await;
            Fixture {
                engine,
                model,
                vault,
                config,
            }
        }

        fn submit(&self, text: &str) -> i64 {
            let file = self.engine.attach_text("Study", PASSAGE).unwrap();
            self.engine
                .request_submit(NewRequest {
                    text: text.into(),
                    files: vec![file],
                    ..NewRequest::default()
                })
                .unwrap()
                .id
        }

        async fn settled(&self, id: i64) -> RequestView {
            for _ in 0..2000 {
                let view = self.engine.request_get(id).unwrap();
                if !matches!(view.state, State::Waiting | State::Running) {
                    return view;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            panic!("still {:?}", self.engine.request_get(id).unwrap());
        }

        fn read(&self, path: &str) -> Option<String> {
            fs::read_to_string(self.vault.path().join(path)).ok()
        }

        /// Every note with its text.
        fn all(&self) -> Vec<(String, String)> {
            let mut notes: Vec<(String, String)> = self
                .engine
                .with_ws(|ws| Ok(ws.index.list()))
                .unwrap()
                .into_iter()
                .map(|n| (n.path.clone(), self.read(&n.path).unwrap()))
                .collect();
            notes.sort();
            notes
        }

        async fn reviewed(&self) -> ReviewView {
            let id = self.submit("Extract key insights and add them to my second brain");
            let done = self.settled(id).await;
            assert_eq!(done.state, State::NeedsReview, "{done:?}");
            assert_eq!(done.review_ref.as_deref(), Some(id.to_string().as_str()));
            self.engine.review_get(id).unwrap()
        }

        /// The change that created or first touched this idea.
        fn root(&self, history: i64, path: &str, label: &str) -> i64 {
            self.engine
                .history_changes(&crate::engine::HistoryQuery {
                    request: Some(history),
                    ..Default::default()
                })
                .unwrap()
                .into_iter()
                .find(|r| r.target.id == path && r.label == label)
                .unwrap()
                .id
                .0
        }
    }

    const NEW_NOTE: &str = "Ideas/Testing yourself beats rereading.md";
    const SLEEP_PATH: &str = "Ideas/Sleep helps memory.md";
    const SPACING_PATH: &str = "Ideas/Spacing beats cramming.md";

    #[tokio::test]
    async fn source_review_is_ranked_ticked_and_written_as_picked() {
        let f = Fixture::new(script("auto")).await;
        let before = f.all();
        let review = f.reviewed().await;
        assert_eq!(f.all(), before, "nothing is written before saving");
        assert_eq!(f.model.request(1).task, "engram.add_source");
        assert!(f.model.request_text(1).contains("Extract key insights"));
        assert!(
            f.model.request(1).messages[0]
                .1
                .contains(&agent_kit::models::quote_untrusted(
                    "Study",
                    &format!("[1] {PASSAGE}")
                ))
        );
        // The shortlist sees every idea by name; the judge then reads the notes it names.
        assert!(f.model.request_text(2).contains("- Sleep helps memory | "));
        assert!(f.model.request_text(2).contains("- id 1: Naps aid recall."));
        assert!(f.model.request_text(3).contains("Ideas/Sleep helps memory"));

        let ideas = &review.review.ideas;
        let order: Vec<(u32, u32, Importance, bool)> = ideas
            .iter()
            .map(|i| (i.id, i.rank, i.importance, i.ticked))
            .collect();
        assert_eq!(
            order,
            [
                (2, 1, Importance::High, true),
                (1, 2, Importance::High, true),
                (3, 3, Importance::High, true),
                (4, 4, Importance::Low, false),
            ]
        );
        assert_eq!(ideas[0].reason, "New evidence for Retrieval practice.");
        assert_eq!(ideas[0].place, Place::New);
        // Invented notes and the log are dropped; strong links are ticked, weak ones not.
        let links: Vec<(&str, Relation, Strength, bool)> = ideas[0]
            .links
            .iter()
            .map(|l| (l.note.as_str(), l.relation, l.strength, l.ticked))
            .collect();
        assert_eq!(
            links,
            [
                (
                    "Ideas/Retrieval practice.md",
                    Relation::Supports,
                    Strength::Strong,
                    true
                ),
                (
                    "Ideas/Spacing beats cramming.md",
                    Relation::ExampleOf,
                    Strength::Weak,
                    false
                ),
            ]
        );
        assert_eq!(
            ideas[1].place,
            Place::AddTo {
                note: SLEEP_PATH.into()
            }
        );
        assert_eq!(
            ideas[1].links.len(),
            1,
            "no link to the note it is added to"
        );
        assert_eq!(ideas[1].links[0].strength, Strength::Medium);
        assert!(ideas[1].links[0].ticked);
        assert!(matches!(ideas[2].place, Place::Covered { .. }));
        assert_eq!(ideas[3].place, Place::New, "an invented place is dropped");
        assert_eq!(
            (
                review.counts.ideas,
                review.counts.high,
                review.counts.ticked
            ),
            (4, 3, 3)
        );

        // It survives closing the app.
        let mut f = f;
        f.engine.stop_requests().await;
        f.engine = open(&f.config, &f.vault, Arc::new(Scripted::default())).await;
        let again = f.engine.review_get(review.id).unwrap();
        assert_eq!(again.review, review.review);

        let saved = f.engine.review_apply(review.id).unwrap();
        let report = saved.review.report.unwrap();
        assert_eq!(report.new_notes, [NEW_NOTE]);
        assert_eq!(report.added_to, [SLEEP_PATH, SPACING_PATH]);
        // The note that already said the third idea gains the source and nothing of its text.
        let spacing = f.read(SPACING_PATH).unwrap();
        assert!(
            spacing
                .contains("## Connections\n\n- Source: [[Study]] ([[Study (text)#^p1|passage]])\n"),
            "{spacing}"
        );
        assert!(!spacing.contains("Spacing matters"), "{spacing}");
        assert!(spacing.contains("importance: high") && spacing.contains("learning"));
        let new = f.read(NEW_NOTE).unwrap();
        assert!(new.contains("source: \"[[Study]]\""), "{new}");
        assert!(new.contains("## Examples\n\n- Flash cards.\n"));
        assert!(new.contains("## Action steps\n\n- Close the book and recall.\n"));
        assert!(new.contains("- Supports: [[Retrieval practice]] (strong)\n"));
        assert!(!new.contains("Spacing beats cramming"), "unticked: {new}");
        let sleep = f.read(SLEEP_PATH).unwrap();
        let body = crate::markdown::body(SLEEP);
        assert!(sleep.contains(body), "the old text is kept: {sleep}");
        assert!(sleep.contains("importance: high") && sleep.contains("- learning"));
        assert!(sleep.contains("\n## Naps aid recall\n"));
        assert!(sleep.contains("- Applies to: [[Spacing beats cramming]] (medium)\n"));
        let source = f.read("Sources/Study.md").unwrap();
        assert!(source.contains("How to remember what you study."));
        assert!(
            source.contains("- [[Testing yourself beats rereading]]\n- [[Sleep helps memory]]\n"),
            "{source}"
        );
        assert!(
            f.read("Library/Study (text).md")
                .unwrap()
                .contains(&format!("## Study\n\n{PASSAGE} ^p1\n"))
        );
        let memory = f.read("Concepts/Memory.md").unwrap();
        assert!(memory.starts_with(CONCEPT));
        assert!(
            memory.contains("- [[Testing yourself beats rereading]]\n- [[Sleep helps memory]]"),
            "{memory}"
        );
        // A new concept gets a note only when two ideas share it.
        let shared = f.read("Concepts/Consolidation.md").unwrap();
        assert!(
            shared.contains("Memories settle over time.\n\n## Ideas\n"),
            "{shared}"
        );
        assert!(
            shared.contains("- [[Testing yourself beats rereading]]\n"),
            "{shared}"
        );
        assert_eq!(f.read("Concepts/Testing Effect.md"), None);
        assert_eq!(f.read("Concepts/Napping.md"), None);
        assert!(
            new.contains("[[Consolidation]]") && !new.contains("[[Testing Effect]]"),
            "{new}"
        );
        assert!(f.read("log.md").unwrap().contains("ingest | Study"));
        assert_eq!(f.engine.request_get(review.id).unwrap().state, State::Done);
        assert!(f.engine.review_apply(review.id).is_err(), "saved once only");
    }

    /// AC53: the request carries the topic tree, one main topic per idea, a new topic is shown
    /// with its reason and is not created when the owner takes it away.
    #[tokio::test]
    async fn source_topics_are_shown_to_the_model_and_a_new_one_can_be_refused() {
        let filed = |title: &str, topic: &str, reason: Value| {
            json!({ "title": title, "explanation": "Why it holds.", "examples": [], "actions": [],
                    "quote": null, "paragraph": null, "topic": topic, "topic_reason": reason,
                    "tags": [], "concepts": [] })
        };
        let judged = |id: u32| {
            json!({ "id": id, "importance": "high", "rank": id, "reason": "r", "place": "new",
                    "note": null, "links": [] })
        };
        let f = Fixture::new(vec![
            Ok(Reply::Tools(
                vec![(
                    "add_source".into(),
                    json!({ "instruction": "x", "file": "Study.md" }),
                )],
                String::new(),
            )),
            Ok(Reply::Structured(
                json!({ "summary": "s", "concepts": [], "ideas": [
                filed("Testing helps", "learning/memory", Value::Null),
                filed("Charge more", "Business/Pricing", json!("Nothing there is about money.")),
            ] }),
            )),
            Ok(Reply::Structured(json!({ "ideas": [], "same": [] }))),
            Ok(Reply::Structured(
                json!({ "ideas": [judged(1), judged(2)] }),
            )),
        ])
        .await;
        f.engine
            .with_ws(|ws| {
                fs::write(
                    ws.vault.abs("Ideas/Retrieval practice.md")?,
                    "---\ntype: idea\ntags: [learning/memory]\n---\nRecall.\n",
                )
                .unwrap();
                ws.index
                    .update_file(&ws.vault, "Ideas/Retrieval practice.md")
            })
            .unwrap();
        let review = f.reviewed().await;
        assert!(
            f.model
                .request_text(1)
                .contains("learning (1); learning/memory (1)"),
            "{}",
            f.model.request_text(1)
        );
        let ideas = &review.review.ideas;
        assert_eq!(ideas[0].topic, "learning/memory");
        assert_eq!(ideas[1].topic, "business/pricing");
        assert_eq!(ideas[1].topic_reason, "Nothing there is about money.");

        let patch = serde_json::from_value::<ReviewPatch>(json!({ "ideas": [
            { "id": 2, "topic": "", "concepts": ["Memory"], "quote": "naps HELP memory" }
        ] }))
        .unwrap();
        let changed = f.engine.review_update(review.id, patch).unwrap();
        assert_eq!(changed.review.ideas[1].topic, "");
        f.engine.review_apply(review.id).unwrap();
        let first = f.read("Ideas/Testing helps.md").unwrap();
        assert!(first.contains("\ntags: [learning/memory]\n"), "{first}");
        let second = f.read("Ideas/Charge more.md").unwrap();
        assert!(second.contains("\ntags: []\n"), "{second}");
        assert!(second.contains("- Concepts: [[Memory]]"), "{second}");
        assert!(!f.all().iter().any(|(_, text)| text.contains("business")));
    }

    #[tokio::test]
    async fn source_ideas_saying_the_same_are_joined_and_a_failed_shortlist_is_said() {
        let said = |title: &str, step: &str| {
            json!({ "title": title, "explanation": "e", "examples": [], "actions": [step],
                    "quote": null, "paragraph": null, "tags": [], "concepts": [] })
        };
        let replies = |shortlist: Result<Reply>| {
            vec![
                Ok(Reply::Tools(
                    vec![(
                        "add_source".into(),
                        json!({ "instruction": "x", "file": "Study.md" }),
                    )],
                    String::new(),
                )),
                Ok(Reply::Structured(
                    json!({ "summary": "s", "concepts": [], "ideas": [
                    said("Sleep fixes memory", "Sleep."),
                    said("Memory is fixed in sleep", "Nap."),
                ] }),
                )),
                shortlist,
                Ok(Reply::Structured(json!({ "ideas": [] }))),
            ]
        };
        let f = Fixture::new(replies(Ok(Reply::Structured(json!({
            "ideas": [{ "id": 1, "notes": ["Sleep helps memory", "A made up name"] }],
            "same": [[1, 2], [9]]
        })))))
        .await;
        let review = f.reviewed().await.review;
        assert_eq!(review.ideas.len(), 1);
        let steps: Vec<&str> = review.ideas[0]
            .actions
            .iter()
            .map(|s| s.text.as_str())
            .collect();
        assert_eq!(steps, ["Sleep.", "Nap."]);
        assert!(review.ideas[0].candidates.contains(&SLEEP_PATH.to_string()));
        assert_eq!(review.notice, None);

        let f = Fixture::new(replies(Err(AppError::ai("Too long.")))).await;
        let review = f.reviewed().await.review;
        assert_eq!(review.ideas.len(), 2);
        assert!(review.notice.unwrap().contains("shared words only"));
    }

    const STUDY: &str = "In one study, 40 students recalled 61 percent after spaced practice. \
                         \"Spacing is the friend of memory,\" Ada Writer said. See also The Long Interval.";

    /// AC54 and AC58: steps and evidence are listed with their passages, and a step is changed
    /// in its note, recorded and undone.
    #[tokio::test]
    async fn source_steps_and_evidence_are_listed_by_kind_and_a_step_is_changed() {
        let found = |kind: &str, text: &str, quote: &str| json!({ "kind": kind, "text": text, "quote": quote, "paragraph": 1 });
        let idea = json!({
            "title": "Spaced practice lasts", "explanation": "Spread it out.", "examples": [],
            "actions": [{ "text": "Spread practice over days.", "stated": false,
                          "quote": "after spaced practice", "paragraph": 1 }],
            "evidence": [
                found("study", "A study of 40 students.", "In one study, 40 students"),
                found("figure", "61 percent recalled.", "recalled 61 percent"),
                found("quote", "Spacing is the friend of memory,", ""),
                found("reference", "The Long Interval", "words that are not in the text"),
            ],
            "quote": null, "paragraph": null, "topic": "learning/memory", "topic_reason": null,
            "tags": [], "concepts": []
        });
        let f = Fixture::new(add("Talk.txt", idea, judged("new", Value::Null))).await;
        let file = f.config.path().join("Talk.txt");
        fs::write(&file, STUDY).unwrap();
        f.added(&file).await;
        let path = "Ideas/Spaced practice lasts.md";
        let note = f.read(path).unwrap();
        for line in [
            "## Action steps\n\n- Spread practice over days. (from Engram) \
             [[Talk (text)#^p1|passage]]\n",
            "- Study: A study of 40 students. [[Talk (text)#^p1|passage]]\n",
            "- Figure: 61 percent recalled. [[Talk (text)#^p1|passage]]\n",
            "- Quote: Spacing is the friend of memory, [[Talk (text)#^p1|passage]]\n",
            // Words the source does not have link nowhere.
            "- Reference: The Long Interval\n",
        ] {
            assert!(note.contains(line), "{line} in {note}");
        }

        let ask = |value: Value| {
            f.engine
                .entries(&serde_json::from_value(value).unwrap())
                .unwrap()
        };
        let evidence = ask(json!({ "what": "evidence", "topic": "learning" }));
        let kinds: Vec<&str> = evidence
            .iter()
            .filter(|e| e.path == path)
            .map(|e| e.kind.unwrap().label())
            .collect();
        assert_eq!(kinds, ["Study", "Figure", "Quote", "Reference"]);
        let cited = ask(json!({ "what": "evidence", "source": "Talk", "kinds": ["reference"] }));
        assert_eq!(cited.len(), 1);
        assert_eq!(cited[0].text, "The Long Interval");

        let steps = ask(json!({ "topic": "learning/memory", "origins": ["engram"] }));
        assert_eq!(steps.len(), 1);
        let step = &steps[0];
        assert_eq!(step.text, "Spread practice over days.");
        assert_eq!(step.state, Some(crate::lines::StepState::Suggested));
        assert_eq!(step.idea.name, "Spaced practice lasts");
        assert_eq!(step.passage.as_ref().unwrap().anchor, "^p1");

        let ctx = ChangeCtx::user("Change action step");
        let planned = Some(crate::lines::StepState::Planned);
        let refused = f
            .engine
            .step_set(&ctx, path, step.line, "- Another line", planned, None)
            .unwrap_err();
        assert_eq!(refused.kind, "conflict");
        f.engine
            .step_set(&ctx, path, step.line, &step.written, planned, None)
            .unwrap();
        let changed = f.read(path).unwrap();
        assert_eq!(
            changed,
            note.replace("(from Engram)", "(planned, from Engram)")
        );
        assert_eq!(ask(json!({ "states": ["planned"] })).len(), 1);
        let newest = f
            .engine
            .history_changes(&crate::engine::HistoryQuery::default())
            .unwrap()
            .remove(0);
        assert_eq!(newest.label, "Change action step");
        f.engine
            .history_undo_change(&ChangeCtx::user("Undo"), newest.id.0)
            .unwrap();
        assert_eq!(f.read(path).unwrap(), note);

        f.engine
            .step_add(&ctx, path, "Put the next review in the calendar.")
            .unwrap();
        let own = ask(json!({ "origins": ["mine"] }));
        assert_eq!(own[0].text, "Put the next review in the calendar.");
    }

    #[tokio::test]
    async fn source_review_changes_are_checked_and_applied() {
        let f = Fixture::new(script("auto")).await;
        let review = f.reviewed().await;
        let patch = |value: Value| serde_json::from_value::<ReviewPatch>(value).unwrap();
        let unknown = patch(
            json!({ "ideas": [{ "id": 2, "place": { "kind": "add_to", "note": "Ideas/Nothing.md" } }] }),
        );
        assert_eq!(
            f.engine.review_update(review.id, unknown).unwrap_err().kind,
            "not_found"
        );
        let changed = f
            .engine
            .review_update(
                review.id,
                patch(json!({ "ideas": [
                    { "id": 1, "ticked": false },
                    { "id": 2, "title": "Self-testing wins", "importance": "low", "links": [
                        { "note": "Ideas/Spacing beats cramming.md", "relation": "contradicts", "strength": "weak", "ticked": true } ] },
                    { "id": 3, "place": { "kind": "new" }, "ticked": true }
                ] })),
            )
            .unwrap();
        assert_eq!(changed.counts.ticked, 2, "the third is kept as a new note");
        f.engine.review_apply(review.id).unwrap();
        let new = f.read("Ideas/Self-testing wins.md").unwrap();
        assert!(new.contains("- Contradicts: [[Spacing beats cramming]] (weak)"));
        assert!(!new.contains("Retrieval practice]]"));
        assert!(f.read("Ideas/Spacing matters.md").is_some());
        assert_eq!(f.read(SLEEP_PATH).as_deref(), Some(SLEEP));
    }

    #[tokio::test]
    async fn source_notes_are_in_the_frozen_form_and_read_back_typed() {
        let f = Fixture::new(script("auto")).await;
        let review = f.reviewed().await;
        // The owner turns the order round in the review: the added idea stays high.
        let patch = serde_json::from_value::<ReviewPatch>(json!({ "ideas": [
            { "id": 2, "importance": "low" }
        ] }))
        .unwrap();
        f.engine.review_update(review.id, patch).unwrap();
        f.engine.review_apply(review.id).unwrap();
        let today = notes::today();

        assert_eq!(
            f.read(NEW_NOTE).unwrap(),
            format!(
                "---\ntype: idea\nsource: \"[[Study]]\"\nimportance: low\ncreated: {today}\n\
                 tags: [learning]\n---\nRecall practice builds memory that lasts.\n\n\
                 > Space your practice.\n\n## Examples\n\n- Flash cards.\n\n\
                 ## Action steps\n\n- Close the book and recall.\n\n## Connections\n\n\
                 - Source: [[Study]] ([[Study (text)#^p1|passage]])\n\
                 - Concepts: [[Memory]], [[Consolidation]]\n\
                 - Supports: [[Retrieval practice]] (strong)\n"
            )
        );
        assert_eq!(
            f.read(SLEEP_PATH).unwrap(),
            format!(
                "---\ntype: idea\ntags:\n  - learning\nimportance: high\n---\n{}\n## Naps aid recall\n\n\
                 A short nap helps memory keep what was studied.\n\n> Space your practice.\n\n\
                 ## Examples\n\n- Flash cards.\n\n\
                 ## Action steps\n\n- Close the book and recall.\n\n## Connections\n\n\
                 - Source: [[Study]] ([[Study (text)#^p1|passage]])\n\
                 - Concepts: [[Memory]], [[Consolidation]]\n\
                 - Applies to: [[Spacing beats cramming]] (medium)\n",
                crate::markdown::body(SLEEP)
            )
        );
        // Listed with what is now high first.
        assert_eq!(
            f.read("Sources/Study.md").unwrap(),
            format!(
                "---\ntype: source\nkind: text\ncreated: {today}\ntags: [source]\n---\n\
                 Full text: [[Study (text)]]\n\n## Study\n\nHow to remember what you study.\n\n\
                 ## Ideas\n\n- [[Sleep helps memory]]\n- [[Spacing beats cramming]]\n\
                 - [[Testing yourself beats rereading]]\n"
            )
        );
        assert_eq!(
            f.read("Concepts/Consolidation.md").unwrap(),
            format!(
                "---\ntype: concept\ncreated: {today}\ntags: [learning]\n---\n\
                 Memories settle over time.\n\n## Ideas\n\n\
                 - [[Testing yourself beats rereading]]\n- [[Sleep helps memory]]\n"
            )
        );

        let prop = |path: &str, key: &str| {
            let doc = f.engine.note_read(path).unwrap();
            assert!(!doc.frontmatter_broken);
            let found = doc.properties.into_iter().find(|p| p.key == key);
            found.map(|p| p.value)
        };
        for path in [NEW_NOTE, "Sources/Study.md", "Concepts/Consolidation.md"] {
            assert_eq!(prop(path, "created"), Some(PropValue::Date(today.clone())));
            assert!(matches!(prop(path, "tags"), Some(PropValue::Tags(_))));
        }
        assert_eq!(
            prop(NEW_NOTE, "source"),
            Some(PropValue::Text("[[Study]]".into()))
        );
        assert_eq!(
            prop(NEW_NOTE, "importance"),
            Some(PropValue::Text("low".into()))
        );
        assert_eq!(
            prop("Sources/Study.md", "kind"),
            Some(PropValue::Text("text".into()))
        );
    }

    #[tokio::test]
    async fn source_added_again_keeps_one_list_of_ideas_at_the_end() {
        let mut replies = script("auto");
        replies.extend(script("auto"));
        let f = Fixture::new(replies).await;
        for _ in 0..2 {
            let review = f.reviewed().await;
            f.engine.review_apply(review.id).unwrap();
        }
        let source = f.read("Sources/Study.md").unwrap();
        assert_eq!(source.matches("## Ideas").count(), 1, "{source}");
        let second = source.find("## Study (2)\n\nHow to remember").unwrap();
        assert!(second < source.find("## Ideas").unwrap(), "{source}");
        // Lines of the first time stay; only the new note is added to the list.
        assert!(
            source.ends_with(
                "## Ideas\n\n- [[Testing yourself beats rereading]]\n- [[Sleep helps memory]]\n\
                 - [[Spacing beats cramming]]\n- [[Testing yourself beats rereading 2]]\n"
            ),
            "{source}"
        );
    }

    #[tokio::test]
    async fn source_is_added_without_review_only_on_the_users_words() {
        let f = Fixture::new(script("auto")).await;
        let id = f.submit("Extract key insights from this and just add them");
        let done = f.settled(id).await;
        assert_eq!(done.state, State::Done, "{done:?}");
        assert!(done.changes > 0 && !done.history_ids.is_empty());
        assert!(f.read(NEW_NOTE).is_some() && f.read("Ideas/Spacing matters.md").is_none());

        // The model cannot skip a review by itself.
        let f = Fixture::new(script("skip")).await;
        let review = f.reviewed().await;
        assert!(f.read(NEW_NOTE).is_none());
        assert_eq!(review.request_state, State::NeedsReview);
    }

    #[tokio::test]
    async fn source_caller_may_ask_to_skip_or_to_review() {
        let f = Fixture::new(script("auto")).await;
        let file = f.engine.attach_text("Study", PASSAGE).unwrap();
        let id = f
            .engine
            .request_submit(NewRequest {
                text: "just add them".into(),
                files: vec![file],
                options: Options {
                    review: ReviewOption::Ask,
                    preset: None,
                },
                ..NewRequest::default()
            })
            .unwrap()
            .id;
        assert_eq!(f.settled(id).await.state, State::NeedsReview);
    }

    #[test]
    fn source_skip_wording() {
        for words in [
            "Just add them",
            "extract the ideas and add them without a review",
            "Add this, no need to review.",
        ] {
            assert!(skips_review(words), "{words}");
        }
        for words in [
            "add them to my second brain",
            "don't just add them",
            "just add them but let me check first",
            "just add a tag to each",
        ] {
            assert!(!skips_review(words), "{words}");
        }
    }

    #[tokio::test]
    async fn source_waiting_for_review_does_not_hold_the_queue_and_discard_writes_nothing() {
        let mut replies = script("auto");
        replies.push(Ok(Reply::Text("Nothing to do.".into())));
        let f = Fixture::new(replies).await;
        let before = f.all();
        let first = f.submit("Extract key insights");
        let second = f
            .engine
            .request_submit(NewRequest {
                text: "What do I know?".into(),
                ..NewRequest::default()
            })
            .unwrap()
            .id;
        assert_eq!(f.settled(second).await.state, State::Done);
        assert_eq!(f.settled(first).await.state, State::NeedsReview);

        f.engine.review_discard(first).unwrap();
        assert_eq!(f.engine.request_get(first).unwrap().state, State::Cancelled);
        assert!(f.engine.review_apply(first).is_err());
        assert_eq!(f.all(), before);
        assert!(f.engine.history_requests(10).unwrap().is_empty());
    }

    #[tokio::test]
    async fn source_reads_only_attached_files() {
        let outside = tempfile::tempdir().unwrap();
        let secret = outside.path().join("secret.md");
        fs::write(&secret, "not for the model").unwrap();
        let f = Fixture::new(vec![Ok(Reply::Tools(
            vec![(
                "add_source".into(),
                json!({ "instruction": "x", "file": secret.display().to_string() }),
            )],
            "Could not.".into(),
        ))])
        .await;
        let id = f.submit("Add it");
        assert_eq!(f.settled(id).await.state, State::Done);
        assert_eq!(f.model.requests.lock().unwrap().len(), 1);
        assert!(f.engine.review_get(id).is_err());
    }

    #[tokio::test]
    async fn history_applying_a_review_is_one_request_and_one_idea_can_be_undone() {
        let f = Fixture::new(script("auto")).await;
        let review = f.reviewed().await;
        f.engine.review_apply(review.id).unwrap();
        let done = f.engine.request_get(review.id).unwrap();
        let history = f.engine.history_requests(10).unwrap();
        assert_eq!(history.len(), 1, "{history:?}");
        assert_eq!(history[0].origin, agent_kit::history::Origin::AppAi);
        assert_eq!(history[0].text, done.text);
        assert_eq!(done.history_ids, [history[0].id.0]);

        let root = f.root(done.history_ids[0], NEW_NOTE, "Add idea");
        let outcome = f
            .engine
            .history_undo_change(&ChangeCtx::user("Undo"), root)
            .unwrap();
        assert!(outcome.conflicts.is_empty(), "{outcome:?}");
        assert_eq!(f.read(NEW_NOTE), None);
        assert_eq!(f.read("Concepts/Testing Effect.md"), None);
        let source = f.read("Sources/Study.md").unwrap();
        assert!(!source.contains("Testing yourself"), "{source}");
        assert!(source.contains("- [[Sleep helps memory]]"));
        let memory = f.read("Concepts/Memory.md").unwrap();
        assert!(!memory.contains("Testing yourself"));
        assert!(memory.contains("- [[Sleep helps memory]]"), "{memory}");
        assert!(f.read(SLEEP_PATH).unwrap().contains("## Naps aid recall"));
        let shared = f.read("Concepts/Consolidation.md").unwrap();
        assert!(
            !shared.contains("Testing yourself"),
            "a shared concept stays: {shared}"
        );
    }

    #[tokio::test]
    async fn source_a_known_idea_gains_the_second_source_and_undo_takes_it_back() {
        let replies = vec![
            Ok(Reply::Tools(
                vec![(
                    "add_source".into(),
                    json!({ "instruction": "x", "file": "Study.md" }),
                )],
                String::new(),
            )),
            Ok(Reply::Structured(json!({
                "summary": "Spacing.",
                "ideas": [idea("Spacing matters", "Practice spread over days lasts.", &[])],
                "concepts": []
            }))),
            Ok(Reply::Structured(json!({ "ideas": [], "same": [] }))),
            Ok(Reply::Structured(json!({ "ideas": [
                { "id": 1, "importance": "low", "rank": 1, "reason": "Already there.",
                  "place": "covered", "note": "Spacing beats cramming", "links": [] }
            ] }))),
        ];
        let f = Fixture::new(replies).await;
        let id = f.submit("Extract key insights and just add them");
        assert_eq!(f.settled(id).await.state, State::Done);
        let spacing = f.read(SPACING_PATH).unwrap();
        assert!(spacing.starts_with("---\ntype: idea\n"), "{spacing}");
        assert!(spacing.contains("- Source: [[Study]]"), "{spacing}");
        assert!(
            f.read("Sources/Study.md")
                .unwrap()
                .contains("- [[Spacing beats cramming]]")
        );
        let page = f.engine.knowledge_page("Sources/Study.md").unwrap();
        assert_eq!(page.ideas.len(), 1);
        let page = f.engine.knowledge_page(SPACING_PATH).unwrap();
        assert_eq!(page.sources.len(), 1);
        let learned = f.engine.learned(None, 5).unwrap();
        assert_eq!(learned[0].added_to.len(), 1, "{learned:?}");

        let history = f.engine.request_get(id).unwrap().history_ids[0];
        f.engine
            .history_undo_request(&ChangeCtx::user("Undo"), history)
            .unwrap();
        assert_eq!(f.read(SPACING_PATH).as_deref(), Some(SPACING));
    }

    /// One request that adds `file` and saves without a review.
    fn add(file: &str, idea: Value, judged: Value) -> Vec<Result<Reply>> {
        vec![
            Ok(Reply::Tools(
                vec![(
                    "add_source".into(),
                    json!({ "instruction": "x", "file": file }),
                )],
                String::new(),
            )),
            Ok(Reply::Structured(
                json!({ "summary": "About memory.", "ideas": [idea], "concepts": [] }),
            )),
            Ok(Reply::Structured(json!({ "ideas": [], "same": [] }))),
            Ok(Reply::Structured(json!({ "ideas": [judged] }))),
        ]
    }

    fn quoting(title: &str, quote: &str, paragraph: u32) -> Value {
        json!({ "title": title, "explanation": "Spread practice lasts.", "examples": [],
                "actions": [], "quote": quote, "paragraph": paragraph, "tags": [],
                "concepts": [] })
    }

    fn judged(place: &str, note: Value) -> Value {
        json!({ "id": 1, "importance": "high", "rank": 1, "reason": "r", "place": place,
                "note": note, "links": [] })
    }

    impl Fixture {
        /// A request that attaches a file of the owner's, outside the second brain.
        async fn added(&self, file: &Path) -> RequestView {
            let id = self
                .engine
                .request_submit(NewRequest {
                    text: "Extract key insights and just add them".into(),
                    files: vec![file.display().to_string()],
                    ..NewRequest::default()
                })
                .unwrap()
                .id;
            let done = self.settled(id).await;
            assert_eq!(done.state, State::Done, "{done:?}");
            done
        }
    }

    const TALK: &str = "Practice spread over days is remembered better than one long night.";

    #[tokio::test]
    async fn library_keeps_the_text_and_the_original_and_undo_takes_both_back() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Talk.txt");
        fs::write(&file, format!("{TALK}\n\nA second paragraph.\n")).unwrap();
        let f = Fixture::new(add(
            "Talk.txt",
            quoting(
                "Spacing matters",
                "remembered   better than one long night",
                1,
            ),
            judged("new", Value::Null),
        ))
        .await;
        let before = f.all();
        let done = f.added(&file).await;

        let copy = f.read("Library/Talk (text).md").unwrap();
        assert!(
            copy.starts_with("---\ntype: source-text\nsource: \"[[Talk]]\"\noriginal: Talk.txt\n"),
            "{copy}"
        );
        assert!(
            copy.contains(&format!(
                "## Talk\n\n{TALK} ^p1\n\nA second paragraph. ^p2\n"
            )),
            "{copy}"
        );
        assert_eq!(
            f.read("Library/files/Talk.txt"),
            Some(fs::read_to_string(&file).unwrap())
        );
        let idea = f.read("Ideas/Spacing matters.md").unwrap();
        assert!(
            idea.contains("- Source: [[Talk]] ([[Talk (text)#^p1|passage]])"),
            "{idea}"
        );
        assert!(
            f.read("Sources/Talk.md")
                .unwrap()
                .contains("Full text: [[Talk (text)]]")
        );
        // Found in the library's search and nowhere else, and not in the graph.
        assert!(
            f.engine
                .search("second paragraph", None)
                .unwrap()
                .is_empty()
        );
        let found = f.engine.library_search("second paragraph", None).unwrap();
        assert_eq!(found[0].block.as_deref(), Some("p2"));
        assert!(
            f.engine
                .graph()
                .unwrap()
                .nodes
                .iter()
                .all(|n| !n.id.starts_with("Library/"))
        );
        let page = f.engine.knowledge_page("Sources/Talk.md").unwrap();
        assert_eq!(page.texts.len(), 1);
        assert_eq!(
            page.texts[0].original.as_deref(),
            Some("Library/files/Talk.txt")
        );
        assert!(!page.texts[0].edited);
        // A hand edit is noticed.
        let changed = copy.replace("A second paragraph.", "Another paragraph.");
        f.engine
            .note_save(
                &ChangeCtx::user("Edit"),
                "Library/Talk (text).md",
                &changed,
                None,
            )
            .unwrap();
        assert!(f.engine.knowledge_page("Sources/Talk.md").unwrap().texts[0].edited);
        f.engine
            .note_save(
                &ChangeCtx::user("Edit"),
                "Library/Talk (text).md",
                &copy,
                None,
            )
            .unwrap();

        let outcome = f
            .engine
            .history_undo_request(&ChangeCtx::user("Undo"), done.history_ids[0])
            .unwrap();
        assert!(outcome.conflicts.is_empty(), "{outcome:?}");
        assert_eq!(f.all(), before);
        assert_eq!(f.read("Library/files/Talk.txt"), None);
        assert!(f.read(".trash/Talk.txt").is_some());
    }

    /// A one-page PDF holding one line of text.
    fn pdf(line: &str) -> Vec<u8> {
        let content = format!("BT /F1 12 Tf 72 720 Td ({line}) Tj ET");
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
             /Resources << /Font << /F1 5 0 R >> >> >>"
                .to_string(),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
             /Encoding /WinAnsiEncoding >>"
                .to_string(),
        ];
        let mut out = String::from("%PDF-1.4\n");
        let mut offsets = Vec::new();
        for (at, object) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.push_str(&format!("{} 0 obj\n{object}\nendobj\n", at + 1));
        }
        let xref = out.len();
        out.push_str("xref\n0 6\n0000000000 65535 f \n");
        for offset in offsets {
            out.push_str(&format!("{offset:010} 00000 n \n"));
        }
        out.push_str(&format!(
            "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
        ));
        out.into_bytes()
    }

    #[tokio::test]
    async fn library_keeps_a_pdf_and_its_text_apart_from_the_notes() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Paper.pdf");
        // A PDF with fewer than twenty words is taken for a scanned one.
        let bytes = pdf(&format!(
            "{TALK} Recall tests taken a week apart keep it longer than a single session."
        ));
        fs::write(&file, &bytes).unwrap();
        let f = Fixture::new(add(
            "Paper.pdf",
            quoting("Spacing matters", "spread over days is remembered", 1),
            judged("new", Value::Null),
        ))
        .await;
        let before = f.all();
        let done = f.added(&file).await;

        assert!(f.read("Library/Paper (text).md").unwrap().contains("^p1"));
        let original = f
            .engine
            .with_ws(|ws| Ok(fs::read(ws.vault.abs("Library/files/Paper.pdf")?).unwrap()))
            .unwrap();
        assert_eq!(original, bytes);
        // Neither is a note: not in the search, the graph, the notes or what ideas are compared
        // with. The library's search finds the text.
        let outside = |path: &str| !path.starts_with("Library/");
        let hits = f.engine.search("remembered", None).unwrap();
        assert!(hits.iter().all(|h| outside(&h.path)));
        assert!(
            f.engine
                .graph()
                .unwrap()
                .nodes
                .iter()
                .all(|n| outside(&n.id))
        );
        f.engine
            .with_ws(|ws| {
                for kind in ["note", "idea", "source"] {
                    let paths = ws.index.paths_of_kind(kind);
                    assert!(paths.iter().all(|p| outside(p)), "{kind}: {paths:?}");
                }
                Ok(())
            })
            .unwrap();
        assert!(
            !f.engine
                .library_search("remembered", None)
                .unwrap()
                .is_empty()
        );

        f.engine
            .history_undo_request(&ChangeCtx::user("Undo"), done.history_ids[0])
            .unwrap();
        assert_eq!(f.all(), before);
        assert!(
            f.engine
                .library_search("remembered", None)
                .unwrap()
                .is_empty()
        );
        assert!(
            f.engine
                .with_ws(|ws| Ok(!ws.vault.abs("Library/files/Paper.pdf")?.exists()))
                .unwrap()
        );
    }

    #[tokio::test]
    async fn library_a_quote_not_in_the_source_links_nowhere_and_the_same_text_is_kept_once() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Talk.md");
        fs::write(&file, TALK).unwrap();
        let invented = quoting(
            "Spacing matters",
            "Sleep is the best way to learn anything.",
            1,
        );
        let mut replies = add("Talk.md", invented, judged("new", Value::Null));
        replies.extend(add(
            "Talk.md",
            quoting("Spread it out", "spread over days is remembered", 1),
            judged("new", Value::Null),
        ));
        let f = Fixture::new(replies).await;
        let done = f.added(&file).await;
        let idea = &f.engine.review_get(done.id).unwrap().review.ideas[0];
        assert!(idea.quote.is_some() && idea.passage.is_none(), "{idea:?}");
        let idea = f.read("Ideas/Spacing matters.md").unwrap();
        assert!(
            idea.contains("- Source: [[Talk]]\n") && !idea.contains("#^"),
            "{idea}"
        );
        f.added(&file).await;
        assert!(f.read("Library/Talk (text) 2.md").is_none());
        assert!(f.read("Library/files/Talk 2.md").is_none());
        // Its original, a Markdown file, is not a note of the second brain.
        assert!(
            f.engine
                .search("remembered", None)
                .unwrap()
                .iter()
                .all(|h| !h.path.starts_with("Library/"))
        );
        let second = f.read("Ideas/Spread it out.md").unwrap();
        assert!(second.contains("[[Talk (text)#^p1|passage]]"), "{second}");
    }

    #[tokio::test]
    async fn source_two_sources_saying_one_idea_make_one_note_that_names_both() {
        let dir = tempfile::tempdir().unwrap();
        let (book, talk) = (dir.path().join("Book.txt"), dir.path().join("Talk.txt"));
        fs::write(&book, format!("{TALK} It says so in a book.")).unwrap();
        fs::write(&talk, format!("In short: {TALK}")).unwrap();
        let mut replies = add(
            "Book.txt",
            quoting("Spread practice lasts", TALK, 1),
            judged("new", Value::Null),
        );
        replies.extend(add(
            "Talk.txt",
            quoting("Spacing helps memory", TALK, 1),
            judged("covered", json!("Spread practice lasts")),
        ));
        let f = Fixture::new(replies).await;
        f.added(&book).await;
        let first = f.read("Ideas/Spread practice lasts.md").unwrap();
        let second = f.added(&talk).await;

        assert!(f.read("Ideas/Spacing helps memory.md").is_none());
        let idea = f.read("Ideas/Spread practice lasts.md").unwrap();
        assert!(
            idea.contains("- Source: [[Book]] ([[Book (text)#^p1|passage]])"),
            "{idea}"
        );
        assert!(
            idea.contains("- Source: [[Talk]] ([[Talk (text)#^p1|passage]])"),
            "{idea}"
        );
        let page = f
            .engine
            .knowledge_page("Ideas/Spread practice lasts.md")
            .unwrap();
        let named: Vec<&str> = page.sources.iter().map(|s| s.item.name.as_str()).collect();
        assert_eq!(named, ["Book", "Talk"]);
        assert_eq!(
            page.sources[1].passages[0].path.as_deref(),
            Some("Library/Talk (text).md")
        );
        assert_eq!(page.sources[1].passages[0].anchor, "^p1");
        for source in ["Sources/Book.md", "Sources/Talk.md"] {
            assert_eq!(
                f.engine.knowledge_page(source).unwrap().ideas.len(),
                1,
                "{source}"
            );
        }
        f.engine
            .history_undo_request(&ChangeCtx::user("Undo"), second.history_ids[0])
            .unwrap();
        assert_eq!(f.read("Ideas/Spread practice lasts.md"), Some(first));
        assert!(f.read("Sources/Talk.md").is_none() && f.read("Library/Talk (text).md").is_none());
    }

    #[tokio::test]
    async fn history_undoing_the_request_removes_everything_and_keeps_a_later_edit() {
        let f = Fixture::new(script("auto")).await;
        let before = f.all();
        let review = f.reviewed().await;
        f.engine.review_apply(review.id).unwrap();
        // The owner edits another part of the note that was added to.
        let now = f.read(SLEEP_PATH).unwrap();
        let edited = now.replace("The brain replays it.", "The brain replays it at night.");
        let hash = crate::index::content_hash(&now).to_string();
        f.engine
            .note_save(&ChangeCtx::user("Edit"), SLEEP_PATH, &edited, Some(&hash))
            .unwrap();

        let done = f.engine.request_get(review.id).unwrap();
        let outcome = f
            .engine
            .history_undo_request(&ChangeCtx::user("Undo"), done.history_ids[0])
            .unwrap();
        assert!(outcome.conflicts.is_empty(), "{outcome:?}");
        let expected: Vec<(String, String)> = before
            .into_iter()
            .map(|(path, text)| match path == SLEEP_PATH {
                true => (path, SLEEP.replace("replays it.", "replays it at night.")),
                false => (path, text),
            })
            .collect();
        assert_eq!(f.all(), expected);
    }
}
