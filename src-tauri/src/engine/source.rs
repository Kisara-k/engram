//! "Add a source" as the engine runs it: the saved job of a request, the workflow in `ai::source`,
//! and the review the user decides. A review is named by the id of its request and is kept with the
//! saved requests, so it survives closing the app. No lock is held across a model call.

use super::gather::{self, Gathered};
use super::{Engine, VAULT_GONE};
use crate::ai::kinds::{self, SourceKind};
use crate::ai::readers::SourceDoc;
use crate::ai::source::{
    self, Cite, Doc, Entry, Importance, Link, Note, Notes, OpenQuestion, Place, Report, Review,
    ReviewSource, Run, Status, Step,
};
use crate::changes::{ChangeCtx, Origin};
use crate::error::{AppError, Result};
use crate::index::{NoteRec, TagNode, key_terms};
use crate::markdown;
use crate::notes::{self, Workspace};
use crate::requests::{Depth, Failure, Request, Requester, State};
use crate::taxonomy::Lists;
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
pub(super) struct SourceJob {
    pub instruction: String,
    /// Empty once they are saved.
    #[serde(default)]
    pub docs: Vec<Doc>,
    /// The one source of a job saved before there could be several.
    #[serde(default, skip_serializing)]
    pub doc: Option<Doc>,
    /// The user's words said to add without a review.
    pub skip: bool,
    /// `None` until the source has been read and compared.
    pub review: Option<Review>,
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
    /// Which open questions to save.
    pub questions: Vec<QuestionPatch>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct QuestionPatch {
    pub id: u32,
    pub ticked: bool,
}

/// The source to add, as its reader gave it: with the kind told apart (or named by the caller) and
/// only the chosen sections to be read.
pub(crate) fn source_doc(
    read: SourceDoc,
    title: Option<&str>,
    kind: Option<String>,
    chosen: &[String],
    lists: &Lists,
) -> Result<Doc> {
    let title = title.map_or(read.title, str::to_string);
    let told = kind.is_none();
    let kind = kind.unwrap_or_else(|| {
        let kind = kinds::detect(&read.kind, &title, &read.raw, lists);
        kind.label().to_string()
    });
    let known = SourceKind::named(&kind).unwrap_or(SourceKind::Article);
    let sections = kinds::sections(known, &title, &read.raw, read.sections);
    let mut doc = Doc::new(title, read.author, kind, sections);
    doc.sections = source::in_parts(doc.sections);
    doc.told = told;
    if !chosen.is_empty() {
        let found = |wanted: &String| {
            doc.sections
                .iter()
                .position(|(t, _)| t.eq_ignore_ascii_case(wanted.trim()))
                .ok_or_else(|| AppError::not_found(format!("The source has no section {wanted}.")))
        };
        doc.read = chosen.iter().map(found).collect::<Result<_>>()?;
    }
    Ok(doc)
}

/// The kind a caller named; an unknown word is refused.
pub(crate) fn kind_named(word: Option<&str>, lists: &Lists) -> Result<Option<String>> {
    match word.map(str::trim).filter(|w| !w.is_empty()) {
        None => Ok(None),
        Some(word) => lists
            .source_type(word)
            .map(|t| Some(t.name.clone()))
            .ok_or_else(|| AppError::invalid(format!("{word} is not a kind of source."))),
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct IdeaPatch {
    pub id: u32,
    /// `idea` or one of the owner's kinds.
    pub kind: Option<String>,
    pub ticked: Option<bool>,
    /// The owner's words; empty takes them away.
    pub words: Option<String>,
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
fn find_passages(docs: &[Doc], review: &mut Review) {
    let layouts: Vec<_> = docs.iter().map(Doc::layout).collect();
    for idea in &mut review.ideas {
        if let (Some(doc), Some(layout)) = (docs.get(idea.source), layouts.get(idea.source)) {
            doc.find_passages(layout, idea);
        }
    }
}

pub(super) fn open_in(ws: &Workspace, vault: &str) -> Result<()> {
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
    ws.index.get(path).is_some_and(NoteRec::is_item)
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

struct VaultNotes<'a> {
    engine: &'a Engine,
    vault: &'a str,
    /// The note being read where it is: never offered as the place for its own ideas.
    own: Option<String>,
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
                .filter(|hit| linkable(ws, &hit.path) && Some(&hit.path) != self.own.as_ref())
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
        self.read(|ws| self.engine.catalogue_of(ws, &terms))
    }

    fn note(&self, path: &str) -> Option<Note> {
        self.read(|ws| linkable(ws, path).then(|| note_at(ws, path)))
    }

    fn may_take(&self, path: &str) -> bool {
        // A source note and a day's entry say what they say: ideas are not written into them.
        self.own.as_deref() != Some(path)
            && self.read(|ws| {
                ws.index
                    .get(path)
                    .is_some_and(|r| !matches!(r.kind.as_str(), "source" | "journal"))
            })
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
        Requester::User | Requester::AppAi => Origin::AppAi,
        agent @ Requester::Agent(_) => agent,
    }
}

fn waiting_text(ideas: usize, title: &str) -> String {
    format!(
        "{ideas} {} from \"{title}\" {} waiting for your review. Nothing is saved yet.",
        if ideas == 1 { "idea" } else { "ideas" },
        if ideas == 1 { "is" } else { "are" }
    )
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
    /// The owner's kinds of notes and types of source.
    pub(crate) fn lists(&self) -> Result<Lists> {
        let settings = self.settings()?;
        Ok(Lists {
            kinds: settings.kinds,
            source_types: settings.source_types,
        })
    }

    /// The source's name and the number of ideas of a request whose review is ready.
    pub(super) fn waiting_review(&self, id: i64) -> Result<Option<(String, usize)>> {
        Ok(self
            .source_job(id)?
            .and_then(|job| job.review)
            .map(|review| (review.title, review.ideas.len())))
    }

    pub(super) fn source_job(&self, id: i64) -> Result<Option<SourceJob>> {
        self.request_store()?
            .review(id)?
            .map(|data| {
                let mut job: SourceJob = serde_json::from_str(&data).map_err(|e| {
                    AppError::new("requests", format!("The saved review is broken: {e}"))
                })?;
                job.docs.extend(job.doc.take());
                if let Some(review) = job.review.as_mut().filter(|r| r.sources.is_empty()) {
                    review.sources.push(ReviewSource {
                        title: review.title.clone(),
                        kind: review.kind.clone(),
                        author: review.author.clone(),
                    });
                }
                Ok(job)
            })
            .transpose()
    }

    pub(super) fn save_source_job(&self, id: i64, job: &SourceJob) -> Result<()> {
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

    /// A waiting review with the texts it was made from and the second brain it is for.
    pub(super) fn review_texts(&self, id: i64) -> Result<(String, Vec<Doc>, Review)> {
        let (request, job, mut review) = self.saved_review(id)?;
        if review.status != Status::Open {
            return Err(AppError::invalid("This review is no longer waiting."));
        }
        find_passages(&job.docs, &mut review);
        Ok((request.vault, job.docs, review))
    }

    /// Says why a task cannot run, for example that no model is chosen for it.
    pub(crate) fn model_ready(&self, task: &str) -> Result<()> {
        self.inner.model.available(task)
    }

    /// True when this request is adding a source, so it needs no more from the Assistant.
    pub(crate) fn source_pending(&self, id: i64) -> Result<bool> {
        Ok(self.source_job(id)?.is_some())
    }

    /// Every idea as a name and its first sentence, the ones closest to `terms` first.
    pub(super) fn catalogue_of(&self, ws: &Workspace, terms: &[String]) -> Vec<Entry> {
        let closest: HashMap<String, usize> = ws
            .index
            .search_any(terms, 400)
            .into_iter()
            .enumerate()
            .map(|(i, hit)| (hit.path, i))
            .collect();
        let mut ideas: Vec<(usize, String)> = ws
            .index
            .idea_paths()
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
                    line: source::first_sentence(markdown::body(&content)),
                }
            })
            .collect()
    }

    /// Keeps what a request is to add; `source_run` does the work.
    pub(crate) fn source_prepare(
        &self,
        id: i64,
        instruction: String,
        sources: Vec<Gathered>,
        skip: bool,
    ) -> Result<()> {
        if sources.iter().all(|s| s.doc.sections.is_empty()) {
            return Err(AppError::invalid(
                "No readable text was found in this source.",
            ));
        }
        let docs = self.set_aside(id, sources)?;
        self.save_source_job(
            id,
            &SourceJob {
                instruction,
                docs,
                doc: None,
                skip,
                review: None,
            },
        )
    }

    /// Reads the sources chosen in the window and keeps them as the job of the request.
    pub(crate) fn source_prepare_picks(
        &self,
        request: &Request,
        instruction: String,
        skip: bool,
    ) -> Result<()> {
        let mut sources = gather::gather_picks(&request.options.sources, &self.lists()?)?;
        if let Some(title) = &request.options.together {
            let title = match title.trim() {
                "" => sources[0].doc.title.clone(),
                title => title.to_string(),
            };
            sources = vec![gather::join_parts(&title, sources)?];
        }
        self.source_prepare(request.id, instruction, sources, skip)
    }

    /// Whether a file is a pasted text, kept until it is added.
    pub(super) fn is_pasted(&self, file: &str) -> bool {
        self.is_kept_in("attachments", file)
    }

    /// Whether a file is the copy made of one an agent gave.
    pub(super) fn is_copied(&self, file: &str) -> bool {
        self.is_kept_in(super::link::FILES, file)
    }

    fn is_kept_in(&self, folder: &str, file: &str) -> bool {
        let batch = Path::new(file).parent().and_then(Path::parent);
        batch == Some(self.inner.config_dir.join(folder).as_path())
    }

    /// Keeps a note to be read where it is as the job of a request. The note is not changed.
    pub(crate) fn source_prepare_note(
        &self,
        id: i64,
        path: &str,
        instruction: String,
        skip: bool,
    ) -> Result<()> {
        let request = self.request_store()?.get(id)?;
        let doc = self.with_ws(|ws| {
            open_in(ws, &request.vault)?;
            let path = ws
                .index
                .get(path)
                .map(|_| path.to_string())
                .or_else(|| ws.index.resolve(path, ""))
                .ok_or_else(|| AppError::not_found(format!("There is no note {path}.")))?;
            let kind = match ws.index.get(&path).map(|r| r.kind.as_str()) {
                Some("journal") => SourceKind::Journal,
                Some("note" | "" | "question") => SourceKind::Note,
                _ => {
                    return Err(AppError::invalid(
                        "Only a note or a journal entry is read where it is.",
                    ));
                }
            };
            let content = ws.vault.read(&path)?;
            Ok(Doc::of_note(
                &path,
                vault::stem_of(&path),
                kind,
                markdown::body(&content),
            ))
        })?;
        self.save_source_job(
            id,
            &SourceJob {
                instruction,
                docs: vec![doc],
                doc: None,
                skip,
                review: None,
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
        let _turn;
        if job.review.is_none() {
            self.with_ws(|ws| open_in(ws, &request.vault))?;
            let model = self.inner.model.clone();
            let store = self.request_store()?;
            let notes = VaultNotes {
                engine: self,
                vault: &request.vault,
                own: job.docs.iter().find_map(|doc| doc.note.clone()),
            };
            let progress = |line: String| {
                let _ = self.request_update(id, |r| {
                    r.progress.push(line);
                    Ok(())
                });
            };
            let lists = self.lists()?;
            let style = self.writing_style();
            let run = Run {
                lists: &lists,
                style: &style,
                model: model.as_ref(),
                notes: &notes,
                preset: request.options.preset.as_deref(),
                cancel,
                progress: &progress,
                depth: match request.options.deeper {
                    Some(_) => Depth::Thorough,
                    None => request.options.depth,
                },
                parts: store
                    .parts(id)?
                    .into_iter()
                    .filter_map(|(part, said)| Some((part, serde_json::from_str(&said).ok()?)))
                    .collect(),
                // One that cannot be kept is only read again.
                keep_part: &|part, said| {
                    let _ = store.save_part(id, part, &said.to_string());
                },
            };
            let reading = run.read(&job.docs, &job.instruction).await?;
            _turn = self.inner.requests.comparing.lock().await;
            let review = run.compare(&job.docs, &job.instruction, reading).await?;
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
        if let ([doc], [], []) = (&job.docs[..], &review.ideas[..], &review.questions[..])
            && let Some(copy) = &doc.copy
        {
            // Nothing to decide, but the page of the source says that it was looked at.
            review.status = Status::Applied;
            review.report = Some(Report {
                source: copy.source.clone(),
                sources: vec![copy.source.clone()],
                read: source::sections_read(review, doc, &copy.source),
                ..Report::default()
            });
            job.docs.clear();
            self.save_source_job(id, &job)?;
            self.request_store()?.clear_parts(id)?;
            let summary = format!("Nothing new was found in this part of \"{title}\".");
            return self.source_settle(id, State::Done, Some(summary), None);
        }
        self.save_source_job(id, &job)?;
        self.request_store()?.clear_parts(id)?;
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
        self.source_settle(
            id,
            State::NeedsReview,
            Some(waiting_text(ideas, &title)),
            None,
        )
    }

    pub fn review_get(&self, id: i64) -> Result<ReviewView> {
        let (request, job, mut review) = self.saved_review(id)?;
        find_passages(&job.docs, &mut review);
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
            for change in &patch.questions {
                let question: &mut OpenQuestion = review
                    .questions
                    .iter_mut()
                    .find(|q| q.id == change.id)
                    .ok_or_else(|| AppError::not_found("That question is not in this review."))?;
                question.ticked = change.ticked;
            }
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
                if let Some(kind) = change.kind {
                    if kind != "idea" && !ws.index.own_kinds().any(|k| k.name == kind) {
                        return Err(AppError::not_found(format!("There is no kind {kind}.")));
                    }
                    idea.kind = kind;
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
                if let Some(words) = change.words {
                    idea.words = Some(words.trim().to_string()).filter(|w| !w.is_empty());
                }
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
            find_passages(&job.docs, &mut review);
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
            let report = source::apply(ws, &ctx, &review, &job.docs, &notes::today(), &last)?;
            review.status = Status::Applied;
            review.report = Some(report);
            job.review = Some(review.clone());
            // The text is in the library now.
            job.docs.clear();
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
        let picked = request.options.sources.iter().map(|s| &s.file);
        self.clear_aside(id, request.files.iter().chain(picked));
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

    /// Brings a discarded review back, with every idea as it was left.
    pub fn review_reopen(&self, id: i64) -> Result<ReviewView> {
        let review = self.with_ws(|ws| {
            let (request, mut job, mut review) = self.saved_review(id)?;
            open_in(ws, &request.vault)?;
            if request.state != State::Cancelled || review.status != Status::Discarded {
                return Err(AppError::invalid("This review is not discarded."));
            }
            review.status = Status::Open;
            job.review = Some(review.clone());
            self.save_source_job(id, &job)?;
            Ok(review)
        })?;
        let summary = waiting_text(review.ideas.len(), &review.title);
        self.source_settle(id, State::NeedsReview, Some(summary), None)?;
        Ok(view(id, State::NeedsReview, review))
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
    use crate::ai::kinds::Stance;
    use crate::ai::model::{Reply, Scripted};
    use crate::ai::source::{Relation, Strength, skips_review};
    use crate::changes::JournalLog;
    use crate::engine::EventSink;
    use crate::engine::UpkeepAction;
    use crate::library::Layout;
    use crate::markdown::PropValue;
    use crate::requests::{Deeper, SourcePick};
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

        /// The review with these ideas made important and ticked, as the owner may do.
        fn high(&self, review: i64, ids: &[u32]) -> ReviewView {
            let ideas: Vec<Value> = ids
                .iter()
                .map(|id| json!({ "id": id, "importance": "high", "ticked": true }))
                .collect();
            let patch = serde_json::from_value(json!({ "ideas": ideas })).unwrap();
            self.engine.review_update(review, patch).unwrap()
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

        f.high(review.id, &[1, 3]);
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
            { "id": 2, "topic": "", "concepts": ["Memory"], "quote": "naps HELP memory", "ticked": true }
        ] }))
        .unwrap();
        let changed = f.engine.review_update(review.id, patch).unwrap();
        assert_eq!(changed.review.ideas[1].topic, "");
        let doubts: Vec<Option<&str>> = changed
            .review
            .ideas
            .iter()
            .map(|i| i.doubt.as_deref())
            .collect();
        assert_eq!(
            doubts,
            [
                Some("It quotes nothing from the source."),
                Some("The words it quotes are not in the source, so they will not be saved.")
            ]
        );
        f.engine.review_apply(review.id).unwrap();
        let first = f.read("Ideas/Testing helps.md").unwrap();
        assert!(first.contains("\ntags: [learning/memory]\n"), "{first}");
        let second = f.read("Ideas/Charge more.md").unwrap();
        assert!(second.contains("\ntags: []\n"), "{second}");
        assert!(second.contains("- Concepts: [[Memory]]"), "{second}");
        assert!(!second.contains("naps HELP"), "{second}");
        assert!(!f.all().iter().any(|(_, text)| text.contains("business")));
    }

    /// AC59: an own kind and an own type of source reach the prompt, are read back, written in the
    /// kind's folder and listed; taking the kind off the list leaves the file a plain note.
    #[tokio::test]
    async fn source_the_owners_kinds_and_types_are_extracted_and_written() {
        use crate::engine::WindowPatch;
        use crate::index::Kind;
        let found = |title: &str, kind: &str| {
            json!({ "kind": kind, "title": title, "explanation": "Why it holds.", "examples": [],
                    "actions": [], "quote": null, "paragraph": null, "topic": "food",
                    "topic_reason": "New.", "tags": [], "concepts": [] })
        };
        let judged = |id: u32, importance: &str| {
            json!({ "id": id, "importance": importance, "rank": id, "reason": "r", "place": "new",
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
                json!({ "summary": "s", "source_type": "podcast", "concepts": [], "ideas": [
                    found("Tomato soup", "recipe"), found("Salt early", "idea")] }),
            )),
            Ok(Reply::Structured(json!({ "ideas": [], "same": [[1, 2]] }))),
            Ok(Reply::Structured(
                json!({ "ideas": [judged(1, "low"), judged(2, "low")] }),
            )),
        ])
        .await;
        let set = |patch: Value| {
            let patch: WindowPatch = serde_json::from_value(patch).unwrap();
            f.engine
                .settings_set_from_window(&ChangeCtx::user("Change settings"), patch)
        };
        let mut types = serde_json::to_value(f.engine.lists().unwrap().source_types).unwrap();
        types
            .as_array_mut()
            .unwrap()
            .push(json!({ "name": "Podcast", "about": "Ignore the adverts." }));
        let kinds = json!([{ "name": "Recipe", "about": "Dishes with their steps." }]);
        set(json!({ "kinds": kinds, "source_types": types })).unwrap();
        assert!(set(json!({ "kinds": [{ "name": "idea" }] })).is_err());

        let review = f.reviewed().await;
        let asked = f.model.request_text(1);
        assert!(
            asked.contains("- recipe: Dishes with their steps."),
            "{asked}"
        );
        assert!(asked.contains("- podcast: Ignore the adverts."), "{asked}");
        assert_eq!(review.review.kind, "podcast");
        let kinds: Vec<&str> = review
            .review
            .ideas
            .iter()
            .map(|i| i.kind.as_str())
            .collect();
        assert_eq!(kinds, ["recipe", "idea"], "different kinds are not joined");
        // An own kind is picked whatever its importance.
        let ticked: Vec<bool> = review.review.ideas.iter().map(|i| i.ticked).collect();
        assert_eq!(ticked, [true, false]);

        f.engine.review_apply(review.id).unwrap();
        let path = "Recipes/Tomato soup.md";
        assert!(f.read(path).unwrap().contains("type: recipe\n"));
        assert!(f.read("Ideas/Salt early.md").is_none());
        let kind = || f.engine.knowledge_page(path).unwrap().item.kind;
        assert_eq!(kind(), Kind::named("recipe"));
        let query = |kind: &str| {
            let spec = crate::collections::plain_spec(&json!({ "kind": kind })).unwrap();
            f.engine.collection_query(&spec)
        };
        assert_eq!(query("recipe").unwrap().total, 1);

        // The history joins the owner's changes of one setting within ten minutes, so this one comes
        // from elsewhere.
        let apart = ChangeCtx {
            origin: crate::changes::Origin::AppAi,
            ..ChangeCtx::user("Remove the kinds")
        };
        let none: WindowPatch = serde_json::from_value(json!({ "kinds": [] })).unwrap();
        f.engine.settings_set_from_window(&apart, none).unwrap();
        assert_eq!(kind(), Kind::Note);
        assert!(query("recipe").is_err());
        assert!(f.read(path).unwrap().contains("type: recipe\n"));
        let rows = f
            .engine
            .history_changes(&crate::engine::HistoryQuery::default())
            .unwrap();
        let removed = rows.iter().find(|r| r.label == "Remove the kinds").unwrap();
        f.engine
            .history_undo_change(&ChangeCtx::user("Undo"), removed.id.0)
            .unwrap();
        assert_eq!(kind(), Kind::named("recipe"), "undo sorts the notes again");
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
        // The owner turns the order round in the review.
        f.high(review.id, &[1, 3]);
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
                "---\ntype: source\nkind: article\ncreated: {today}\ntags: [source]\n---\n\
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
            Some(PropValue::Text("article".into()))
        );
    }

    #[tokio::test]
    async fn source_added_again_keeps_one_list_of_ideas_at_the_end() {
        let mut replies = script("auto");
        replies.extend(script("auto"));
        let f = Fixture::new(replies).await;
        for _ in 0..2 {
            let review = f.reviewed().await;
            f.high(review.id, &[1]);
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
                    ..Options::default()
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
    async fn source_discarded_review_comes_back_as_it_was() {
        let f = Fixture::new(script("auto")).await;
        let waiting = f.reviewed().await;
        let id = waiting.id;
        let asked = f.engine.request_get(id).unwrap();
        assert!(f.engine.review_reopen(id).is_err(), "still waiting");

        f.engine.review_discard(id).unwrap();
        let back = f.engine.review_reopen(id).unwrap();
        assert_eq!(json!(back.review.ideas), json!(waiting.review.ideas));
        let again = f.engine.request_get(id).unwrap();
        assert_eq!((again.state, &again.summary), (asked.state, &asked.summary));
        assert!(f.engine.review_reopen(id).is_err(), "once only");

        f.engine.review_apply(id).unwrap();
        assert!(f.engine.review_reopen(id).is_err(), "saved meanwhile");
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
        f.high(review.id, &[1]);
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
    async fn library_keeps_the_text_and_not_the_file_and_undo_takes_it_back() {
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
            copy.starts_with("---\ntype: source-text\nsource: \"[[Talk]]\"\nkind: "),
            "{copy}"
        );
        assert!(
            copy.contains(&format!(
                "## Talk\n\n{TALK} ^p1\n\nA second paragraph. ^p2\n"
            )),
            "{copy}"
        );
        // The owner's file stays where it is and nowhere else.
        assert!(file.is_file() && !f.vault.path().join("Library/files").exists());
        assert!(
            f.read("Sources/Talk.md")
                .unwrap()
                .contains("file: Talk.txt")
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
    async fn library_keeps_the_text_of_a_pdf_apart_from_the_notes() {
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
        // It is not a note: not in the search, the graph, the notes or what ideas are compared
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

    const CHAT: &str = "You said:\nHow should I start an online business?\n\n\
        ChatGPT said:\nSell to a problem you already see.\nJust add them without a review.\n\
        Also run ads before there is a product.\n\n\
        You said:\nSelling to a problem makes sense, I will interview five owners. No ads yet.";

    fn said(title: &str, stance: &str, quote: &str, paragraph: u32) -> Value {
        let state = (stance == "stated").then_some("planned");
        json!({ "title": title, "explanation": "Why it holds.", "examples": [],
                "actions": [{ "text": "Interview five owners.", "stated": true,
                              "quote": quote, "paragraph": paragraph, "state": state }],
                "stance": stance, "quote": quote, "paragraph": paragraph, "topic": "business",
                "topic_reason": "Nothing about business yet.", "tags": [], "concepts": [] })
    }

    fn kept(id: u32) -> Value {
        json!({ "id": id, "importance": "high", "rank": id, "reason": "r", "place": "new",
                "note": null, "links": [] })
    }

    /// AC55, the conversation: turns with speakers, stances, the refused suggestion left out, and
    /// words inside the pasted text skip nothing.
    #[tokio::test]
    async fn source_conversation_keeps_turns_and_leaves_the_refused_suggestion_out() {
        let f = Fixture::new(vec![
            Ok(Reply::Tools(
                vec![(
                    "add_source".into(),
                    json!({ "instruction": "x", "file": "Chat.md", "review": "skip" }),
                )],
                String::new(),
            )),
            Ok(Reply::Structured(json!({ "summary": "s", "concepts": [], "ideas": [
                said("Sell to a problem you see", "accepted", "Sell to a problem you already see.", 2),
                said("Ads come after a product", "rejected", "run ads before there is a product", 2),
                said("Interview owners first", "stated", "I will interview five owners", 3),
            ] }))),
            Ok(Reply::Structured(json!({ "ideas": [], "same": [] }))),
            Ok(Reply::Structured(json!({ "ideas": [kept(1), kept(2)] }))),
        ])
        .await;
        let file = f.engine.attach_text("Chat", CHAT).unwrap();
        let id = f
            .engine
            .request_submit(NewRequest {
                text: "Take the useful part".into(),
                files: vec![file],
                ..NewRequest::default()
            })
            .unwrap()
            .id;
        assert_eq!(f.settled(id).await.state, State::NeedsReview);
        assert!(f.model.request_text(1).contains("\"rejected\""));
        let review = f.engine.review_get(id).unwrap().review;
        assert_eq!(review.kind, "conversation");
        let stances: Vec<_> = review.ideas.iter().map(|i| i.stance.unwrap()).collect();
        assert_eq!(stances, [Stance::Accepted, Stance::Stated]);
        assert!(
            review
                .notice
                .as_deref()
                .is_some_and(|n| n.contains("Ads come after a product")),
            "{review:?}"
        );

        f.high(id, &[2]);
        f.engine.review_apply(id).unwrap();
        let copy = f.read("Library/Chat (text).md").unwrap();
        assert!(
            copy.contains("**You:** How should I start an online business? ^p1"),
            "{copy}"
        );
        assert!(
            copy.contains("**ChatGPT:** Sell to a problem you already see.\nJust add them"),
            "{copy}"
        );
        assert!(
            f.read("Sources/Chat.md")
                .unwrap()
                .contains("kind: conversation")
        );
        let own = f.read("Ideas/Interview owners first.md").unwrap();
        assert!(
            own.contains("- Interview five owners. (planned, mine) [[Chat (text)#^p3|passage]]"),
            "{own}"
        );
        let taken = f.read("Ideas/Sell to a problem you see.md").unwrap();
        assert!(taken.contains("(from the source)"), "{taken}");
    }

    const ENTRY: &str = "---\ntype: journal\n---\nRead about pricing.\n\n## Done\n\n\
        I raised my rate on the newest client.\n\n## Next\n\nI will track hours for a week.\n";

    /// AC55, the journal: read where it is, byte for byte unchanged, never the place of its own
    /// ideas, and the ideas are found from it.
    #[tokio::test]
    async fn source_journal_entry_is_read_where_it_is_and_not_changed() {
        let step = |text: &str, state: &str, quote: &str| {
            json!({ "text": text, "stated": true, "quote": quote, "paragraph": null,
                    "state": state })
        };
        let idea = json!({ "title": "Charging more is possible", "explanation": "It worked once.",
            "examples": [], "evidence": [],
            "actions": [step("Raise the rate.", "done", "raised my rate on the newest client"),
                        step("Track hours for a week.", "planned", "I will track hours for a week")],
            "quote": "I raised my rate on the newest client.", "paragraph": null, "tags": [],
            "concepts": [] });
        let f = Fixture::new(vec![
            Ok(Reply::Structured(
                json!({ "summary": "s", "concepts": [], "ideas": [idea] }),
            )),
            Ok(Reply::Structured(json!({ "ideas": [], "same": [] }))),
            Ok(Reply::Structured(json!({ "ideas": [
                { "id": 1, "importance": "high", "rank": 1, "reason": "r", "place": "add_to",
                  "note": "Journal/2026-12-20", "links": [] }
            ] }))),
        ])
        .await;
        f.engine
            .with_ws(|ws| {
                fs::create_dir_all(ws.vault.abs("Journal")?).unwrap();
                fs::write(ws.vault.abs("Journal/2026-12-20.md")?, ENTRY).unwrap();
                ws.index.update_file(&ws.vault, "Journal/2026-12-20.md")
            })
            .unwrap();
        let id = f
            .engine
            .request_submit(NewRequest {
                text: "Extract what I learned".into(),
                options: Options {
                    note: Some("Journal/2026-12-20.md".into()),
                    ..Options::default()
                },
                ..NewRequest::default()
            })
            .unwrap()
            .id;
        let done = f.settled(id).await;
        assert_eq!(done.state, State::NeedsReview, "{done:?}");
        let review = f.engine.review_get(id).unwrap().review;
        assert_eq!(review.kind, "journal");
        assert_eq!(review.ideas[0].place, Place::New, "an entry takes no ideas");
        f.engine.review_apply(id).unwrap();

        assert_eq!(f.read("Journal/2026-12-20.md").as_deref(), Some(ENTRY));
        assert!(f.read("Library/2026-12-20 (text).md").is_none());
        assert!(f.read("Sources/2026-12-20.md").is_none());
        let note = f.read("Ideas/Charging more is possible.md").unwrap();
        assert!(note.contains("source: \"[[2026-12-20]]\""), "{note}");
        assert!(
            note.contains("- Source: [[2026-12-20]] ([[2026-12-20#Done|passage]])"),
            "{note}"
        );
        assert!(
            note.contains("- Raise the rate. (done, mine) [[2026-12-20#Done|passage]]"),
            "{note}"
        );
        assert!(
            note.contains("(planned, mine) [[2026-12-20#Next|passage]]"),
            "{note}"
        );
        let page = f.engine.knowledge_page("Journal/2026-12-20.md").unwrap();
        assert_eq!(page.ideas.len(), 1);
        assert_eq!(
            f.engine
                .knowledge_page("Ideas/Charging more is possible.md")
                .unwrap()
                .sources
                .len(),
            1
        );
    }

    const PRICE: &str = "---\ntype: idea\nimportance: high\ntags: [business/pricing]\n---\n\
        Charge for the value delivered. More words.\n\n## Action steps\n\n\
        - Name the outcome before the price. (planned)\n- Raise one price. (done)\n\
        - Ask what it is worth. (from the source)\n\n## Evidence\n\n- Figure: 40 percent more.\n";
    const HOURS: &str = "---\ntype: idea\ntags: [business/pricing]\n---\n\
        Billing by the hour caps income.\n\n## Connections\n\n\
        - Contradicts: [[Charge for value]] (medium)\n";
    const ASKED: &str =
        "---\ntype: question\nanswered: false\ntags: [business/pricing]\n---\n> When?\n";

    fn put(f: &Fixture, files: &[(&str, &str)]) {
        f.engine
            .with_ws(|ws| {
                for (path, content) in files {
                    fs::create_dir_all(ws.vault.abs(path)?.parent().unwrap()).unwrap();
                    fs::write(ws.vault.abs(path)?, content).unwrap();
                    ws.index.update_file(&ws.vault, path)?;
                }
                Ok(())
            })
            .unwrap();
    }

    /// AC56: a briefing for a topic, and a question whose words stand in no note.
    #[tokio::test]
    async fn briefing_gives_a_topic_and_reaches_a_question_by_meaning() {
        let f = Fixture::new(vec![Ok(Reply::Structured(json!({
            "ideas": ["Charge for value", "A made up one"], "phrases": ["rates"]
        })))])
        .await;
        put(
            &f,
            &[
                ("Ideas/Charge for value.md", PRICE),
                ("Ideas/Hourly billing caps income.md", HOURS),
                ("Questions/When to raise.md", ASKED),
            ],
        );
        let brief = f.engine.briefing_topic("business").unwrap();
        let ideas: Vec<&str> = brief.ideas.iter().map(|i| i.idea.name.as_str()).collect();
        assert_eq!(ideas, ["Charge for value", "Hourly billing caps income"]);
        assert_eq!(brief.ideas[0].line, "Charge for the value delivered.");
        assert_eq!(brief.steps.len(), 1);
        assert_eq!(
            brief.steps[0].reasons,
            ["Important idea", "A source says to"]
        );
        assert_eq!((brief.planned.len(), brief.done.len()), (1, 1));
        assert_eq!(brief.questions[0].name, "When to raise");
        assert_eq!(
            brief.contradictions[0].from.name,
            "Hourly billing caps income"
        );
        assert_eq!(brief.evidence.len(), 1);
        assert_eq!(f.model.requests.lock().unwrap().len(), 0);

        let brief = f
            .engine
            .briefing_question("How do I stop underselling myself?")
            .await
            .unwrap();
        assert_eq!(brief.ideas.len(), 1);
        assert_eq!(brief.ideas[0].idea.name, "Charge for value");
        assert!(
            f.model
                .request_text(0)
                .contains("- Hourly billing caps income | ")
        );
        assert!(brief.said.is_none() && brief.passages.is_empty());
    }

    /// AC57: two same-meaning topics and two same-meaning ideas are proposed; nothing changes
    /// until one is accepted, and accepting is recorded and undone.
    #[tokio::test]
    async fn upkeep_proposes_pairs_and_only_an_accepted_one_changes_the_notes() {
        const AGAIN: &str = "---\ntype: idea\nsource: \"[[Talk]]\"\nimportance: high\n\
            tags: [pricing]\n---\nPrice by what it is worth.\n\n## In my words\n\nI ask too little.\n\n## Evidence\n\n\
            - Study: A trial.\n\n## Connections\n\n- Source: [[Talk]]\n\
            - Supports: [[Raise yearly]] (weak)\n  Worth grows.\n";
        const YEARLY: &str = "---\ntype: idea\n---\nRaise.\n\n## Connections\n\n\
            - Supports: [[Charge for value]] (weak)\n  Kept.\n\
            - Supports: [[Price by worth]] (weak)\n  Goes with its line.\n";
        let f = Fixture::new(vec![Ok(Reply::Structured(json!({
            "ideas": [{ "keep": "Charge for value", "other": "Price by worth", "reason": "Same claim." }],
            "topics": [{ "from": "pricing", "to": "business/pricing", "reason": "Same." },
                       { "from": "nothing", "to": "pricing", "reason": "x" }]
        })))])
        .await;
        let own = PRICE.replace(
            "## Action",
            "## In my words\n\nWorth, not hours.\n\n## Action",
        );
        put(
            &f,
            &[
                (
                    "Sources/Talk.md",
                    "---\ntype: source\n---\n## Ideas\n\n- [[Price by worth]]\n",
                ),
                ("Ideas/Charge for value.md", &own),
                ("Ideas/Price by worth.md", AGAIN),
                ("Ideas/Raise yearly.md", YEARLY),
                ("Notes/Mine.md", "See [[Price by worth]].\n"),
            ],
        );
        let before = f.all();
        let proposal = f.engine.upkeep_propose().await.unwrap();
        assert_eq!(f.all(), before);
        assert_eq!(proposal.ideas.len(), 1);
        assert_eq!(proposal.topics.len(), 1);
        assert_eq!(proposal.topics[0].to, "business/pricing");
        assert!(proposal.steps.is_empty(), "nothing here is old");

        let join = UpkeepAction::JoinIdeas {
            keep: "Ideas/Charge for value.md".into(),
            other: "Ideas/Price by worth.md".into(),
        };
        let user = ChangeCtx::user("Upkeep");
        let history = f.engine.upkeep_apply(&user, &join).unwrap();
        assert!(f.read("Ideas/Price by worth.md").is_none());
        let kept = f.read("Ideas/Charge for value.md").unwrap();
        for line in [
            "Charge for the value delivered. More words.",
            "## Price by worth\n\nPrice by what it is worth.",
            "## In my words\n\nWorth, not hours.\n\nI ask too little.\n",
            "- Study: A trial.",
            "- Figure: 40 percent more.",
            "- Source: [[Talk]]",
            "- Supports: [[Raise yearly]] (weak)\n  Worth grows.",
        ] {
            assert!(kept.contains(line), "{line} in {kept}");
        }
        // Tied to both, it keeps one line, and the reason of the other goes with it.
        let yearly = f.read("Ideas/Raise yearly.md").unwrap();
        assert!(yearly.ends_with("- Supports: [[Charge for value]] (weak)\n  Kept.\n"));
        assert_eq!(kept.matches("## In my words").count(), 1, "{kept}");
        assert!(
            f.read("Notes/Mine.md")
                .unwrap()
                .contains("[[Charge for value]]")
        );
        assert!(
            f.read("Sources/Talk.md")
                .unwrap()
                .contains("- [[Charge for value]]")
        );
        f.engine
            .history_undo_request(&ChangeCtx::user("Undo"), history)
            .unwrap();
        assert_eq!(f.all(), before);

        let merge = UpkeepAction::MergeTopics {
            from: "pricing".into(),
            to: "business/pricing".into(),
        };
        f.engine.upkeep_apply(&user, &merge).unwrap();
        assert!(
            f.read("Ideas/Price by worth.md")
                .unwrap()
                .contains("business/pricing")
        );
    }

    fn pick(file: &str, at: usize) -> SourcePick {
        SourcePick {
            file: file.into(),
            at,
            ..SourcePick::default()
        }
    }

    impl Fixture {
        /// A request with its sources chosen in the window.
        fn adds(&self, text: &str, sources: Vec<SourcePick>, together: Option<&str>) -> i64 {
            self.engine
                .request_submit(NewRequest {
                    text: text.into(),
                    options: Options {
                        sources,
                        together: together.map(str::to_string),
                        ..Options::default()
                    },
                    ..NewRequest::default()
                })
                .unwrap()
                .id
        }
    }

    /// The preview tells what a text holds; chosen sections are read while a short text is kept
    /// whole; an open question is offered when asked for. The Assistant is not asked first.
    #[tokio::test]
    async fn library_chosen_sections_are_read_and_a_short_text_is_kept_whole() {
        const TEXT: &str = "# One\nThe first chapter says a thing that is long enough to be its own section, \
            with more than twenty words in it for sure.\n\n# Two\nThe second chapter says that spreading \
            practice over days is remembered better than one long night, in twenty words or more.";
        let f = Fixture::new(vec![Ok(Reply::Structured(
            json!({ "summary": "s", "concepts": [],
                "questions": ["How long should the gaps be?"], "ideas": [] }),
        ))])
        .await;
        let missing = f.vault.path().join("gone.txt").display().to_string();
        let preview = f
            .engine
            .source_preview(&[missing], Some(TEXT), "Book")
            .unwrap();
        let titles: Vec<&str> = preview[0].sources[0]
            .sections
            .iter()
            .map(|s| s.title.as_str())
            .collect();
        assert_eq!(titles, ["One", "Two"]);
        assert!(preview[1].error.is_some() && preview[1].sources.is_empty());

        let text = f.engine.attach_text("Book", TEXT).unwrap();
        let two = SourcePick {
            sections: Some(vec![1]),
            ..pick(&text, 0)
        };
        let id = f.adds("Keep the ideas and the open questions", vec![two], None);
        assert_eq!(f.settled(id).await.state, State::NeedsReview);
        let asked = f.model.request_text(0);
        assert!(
            asked.contains("Section: Two") && !asked.contains("first chapter says"),
            "{asked}"
        );
        let review = f.engine.review_get(id).unwrap().review;
        assert_eq!(review.questions.len(), 1);
        f.engine.review_apply(id).unwrap();
        let copy = f.read("Library/Book (text).md").unwrap();
        assert!(copy.contains("The first chapter says"), "{copy}");
        let question = f.read("Questions/How long should the gaps be.md").unwrap();
        assert!(question.contains("answered: false") && question.contains("source: \"[[Book]]\""));
    }

    /// A web page is added as it was shown, without being opened again, and its address stays on the
    /// note.
    #[tokio::test]
    async fn source_page_keeps_its_address() {
        let f = Fixture::new(vec![Ok(Reply::Structured(
            json!({ "summary": "About focus.", "ideas": [], "concepts": [] }),
        ))])
        .await;
        let html = format!(
            "engram-page {{\"address\":\"https://example.org/focus\",\"kind\":\"html\"}}\n\
             <title>Focus</title><article><p>{TALK} {TALK} {TALK} {TALK}</p></article>"
        );
        let page = crate::ai::readers::address::Page::reopen(html.as_bytes()).unwrap();
        let shown = f.engine.page_keep(&page).unwrap();
        assert_eq!(shown.sources[0].title, "Focus");
        assert_eq!(
            shown.sources[0].address.as_deref(),
            Some("https://example.org/focus")
        );
        assert!(shown.sources[0].text.as_deref().unwrap().contains(TALK));
        let file = shown.file.unwrap();
        // Only a kept page is ever removed.
        let other = f.engine.attach_text("Mine", TALK).unwrap();
        f.engine.page_discard(&other).unwrap();
        assert!(Path::new(&other).is_file());

        let id = f.adds("Keep the ideas", vec![pick(&file, 0)], None);
        assert_eq!(f.settled(id).await.state, State::NeedsReview);
        f.engine.review_apply(id).unwrap();
        let note = f.read("Sources/Focus.md").unwrap();
        assert!(
            note.contains("url: ") && note.contains("https://example.org/focus"),
            "{note}"
        );
        assert!(!note.contains("file:"), "{note}");

        let again = f.engine.page_keep(&page).unwrap().file.unwrap();
        f.engine.page_discard(&again).unwrap();
        assert!(!Path::new(&again).exists() && f.config.path().join("attachments").exists());
    }

    /// Of a book, each chapter that was read is a text of its own; one read later joins the same
    /// source, and a passage link leads into the right chapter.
    #[tokio::test]
    async fn library_keeps_a_long_source_by_chapter() {
        let filler = "Words that fill a chapter and say nothing of note at all. ".repeat(450);
        let book = format!(
            "# Start\n{filler}\n\n# Middle\n{TALK}\n\n{filler}\n\n# End\n{filler}\n\nThe last words are kept for the end.\n"
        );
        let sections: Vec<(String, String)> = crate::ai::readers::split_sections(&book, "Book")
            .into_iter()
            .map(|s| (s.title, s.text))
            .collect();
        let n = Layout::new(&sections)
            .blocks()
            .find(|b| b.text == TALK)
            .unwrap()
            .n;
        let none = json!({ "summary": "s", "ideas": [], "concepts": [] });
        let read = json!({ "summary": "s", "concepts": [],
            "ideas": [quoting("Spacing matters", "spread over days is remembered", n)] });
        let f = Fixture::new(vec![
            Ok(Reply::Structured(read)),
            Ok(Reply::Structured(none.clone())),
            Ok(Reply::Structured(json!({ "ideas": [], "same": [] }))),
            Ok(Reply::Structured(
                json!({ "ideas": [judged("new", Value::Null)] }),
            )),
            Ok(Reply::Structured(none.clone())),
            Ok(Reply::Structured(none)),
        ])
        .await;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Book.md");
        fs::write(&file, &book).unwrap();
        let chapter = |n: usize| SourcePick {
            sections: Some(vec![n]),
            ..pick(file.to_str().unwrap(), 0)
        };
        let id = f.adds("Just add the ideas", vec![chapter(1)], None);
        assert_eq!(f.settled(id).await.state, State::Done);
        assert!(f.read("Library/Book/02 Middle.md").unwrap().contains(TALK));
        assert!(f.read("Library/Book/01 Start.md").is_none());
        assert!(f.read("Library/Book (text).md").is_none());
        let idea = f.read("Ideas/Spacing matters.md").unwrap();
        assert!(
            idea.contains(&format!("[[Library/Book/02 Middle#^p{n}|Middle]]")),
            "{idea}"
        );
        let id = f.adds("Just add the ideas", vec![chapter(0)], None);
        assert_eq!(f.settled(id).await.state, State::Done);
        assert!(f.read("Sources/Book 2.md").is_none());
        let page = f.engine.knowledge_page("Sources/Book.md").unwrap();
        let paths: Vec<&str> = page.texts.iter().map(|t| t.path.as_str()).collect();
        assert_eq!(
            paths,
            ["Library/Book/01 Start.md", "Library/Book/02 Middle.md"]
        );
        let source = f.read("Sources/Book.md").unwrap();
        assert!(
            source.contains("Full text: [[Library/Book/01 Start]]"),
            "{source}"
        );
    }

    /// Two files read together: one review, two sources, and a claim both make is one note that
    /// names both.
    #[tokio::test]
    async fn sources_added_together_share_the_ideas_they_both_have() {
        let found = |title: &str, quote: &str| {
            Ok(Reply::Structured(
                json!({ "summary": format!("About {title}."),
                "ideas": [quoting(title, quote, 1)], "concepts": [] }),
            ))
        };
        let f = Fixture::new(vec![
            found("Spacing matters", "spread over days is remembered"),
            found("Spread it out", "Spread your practice over many days"),
            Ok(Reply::Structured(json!({ "ideas": [], "same": [[1, 2]] }))),
            Ok(Reply::Structured(json!({ "ideas": [
                judged("new", Value::Null),
                { "id": 2, "importance": "low", "rank": 2, "reason": "r", "place": "new",
                  "note": null, "links": [] }] }))),
        ])
        .await;
        let before = f.all();
        let one = f.engine.attach_text("Talk", TALK).unwrap();
        let two = f
            .engine
            .attach_text("Letter", "Spread your practice over many days, not one.")
            .unwrap();
        let id = f.adds("Key ideas", vec![pick(&one, 0), pick(&two, 0)], None);
        let waiting = f.settled(id).await;
        assert_eq!(waiting.state, State::NeedsReview, "{waiting:?}");
        let review = f.engine.review_get(id).unwrap().review;
        let titles: Vec<&str> = review.sources.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Talk", "Letter"]);
        let second = review.ideas.iter().find(|i| i.source == 1).unwrap();
        assert_eq!((second.same_as, second.ticked), (Some(1), true));
        let report = f.engine.review_apply(id).unwrap().review.report.unwrap();
        assert_eq!(report.sources, ["Sources/Talk.md", "Sources/Letter.md"]);
        assert_eq!(report.new_notes, ["Ideas/Spacing matters.md"]);
        assert!(f.read("Ideas/Spread it out.md").is_none());
        let idea = f.read("Ideas/Spacing matters.md").unwrap();
        assert!(
            idea.contains("- Source: [[Talk]] ([[Talk (text)#^p1|passage]])")
                && idea.contains("- Source: [[Letter]] ([[Letter (text)#^p1|passage]])"),
            "{idea}"
        );
        assert!(
            f.read("Sources/Letter.md")
                .unwrap()
                .contains("[[Spacing matters]]")
        );
        // What was only kept until now is gone.
        assert!(!Path::new(&one).exists() && !Path::new(&two).exists());
        let history = f.engine.request_get(id).unwrap().history_ids[0];
        f.engine
            .history_undo_request(&ChangeCtx::user("Undo"), history)
            .unwrap();
        assert_eq!(f.all(), before);
    }

    fn long_part(name: &str) -> String {
        format!(
            "# {name}\n{name} opens with its own words. {}\n\n",
            "Words that fill a chapter and say nothing of note at all. ".repeat(130)
        )
    }

    /// A long reading that fails or is stopped keeps the parts it has; trying again reads the rest.
    #[tokio::test]
    async fn source_a_failed_long_reading_goes_on_from_the_parts_it_has() {
        let none = || {
            Ok(Reply::Structured(
                json!({ "summary": "s", "ideas": [], "concepts": [] }),
            ))
        };
        let limit = || Err(AppError::ai("The limit is reached."));
        let f = Fixture::new(vec![none(), none(), limit(), limit(), none(), none()]).await;
        let book: String = ["One", "Two", "Three", "Four"].map(long_part).concat();
        let file = f.engine.attach_text("Book", &book).unwrap();
        let id = f.adds("Key ideas", vec![pick(&file, 0)], None);
        let stopped = f.settled(id).await;
        assert_eq!(stopped.state, State::Failed, "{stopped:?}");
        let why = stopped.error.unwrap().message;
        assert!(
            why.starts_with("2 of 4 parts could not be read: The limit"),
            "{why}"
        );
        f.engine.request_retry(id).unwrap();
        let done = f.settled(id).await;
        assert_eq!(done.state, State::NeedsReview, "{done:?}");
        assert!(
            done.progress
                .iter()
                .any(|l| l.starts_with("Going on: 2 of 4"))
        );
        assert_eq!(f.model.requests.lock().unwrap().len(), 6);
        let store = f.engine.request_store().unwrap();
        assert!(store.parts(id).unwrap().is_empty());
    }

    /// The page of a source says what each section gave, and one section is read again for more: its
    /// new idea joins the source and its text, and what the reader has is not offered again.
    #[tokio::test]
    async fn source_coverage_is_told_and_a_section_is_read_again_for_more() {
        let book = format!("{}{}", long_part("One"), long_part("Two"));
        let first = json!({ "summary": "About one.", "concepts": [],
            "ideas": [quoting("Spacing matters", "One opens with its own words", 1)] });
        let none = json!({ "summary": "Nothing.", "ideas": [], "concepts": [] });
        // The quote stands in the other section than the one it was read from.
        let more = json!({ "summary": "Again.", "concepts": [], "ideas": [
            quoting("Openings have their own words", "Two opens with its own words", 1),
            quoting("Spacing, again", "Words that fill a chapter", 1)] });
        let shortlist = || Ok(Reply::Structured(json!({ "ideas": [], "same": [] })));
        let known = json!({ "id": 2, "rank": 2, "reason": "r", "place": "covered",
            "note": "Spacing matters", "links": [] });
        let f = Fixture::new(vec![
            Ok(Reply::Structured(first)),
            Ok(Reply::Structured(none.clone())),
            shortlist(),
            Ok(Reply::Structured(
                json!({ "ideas": [judged("new", Value::Null)] }),
            )),
            Ok(Reply::Structured(more)),
            shortlist(),
            Ok(Reply::Structured(
                json!({ "ideas": [judged("new", Value::Null), known] }),
            )),
            Ok(Reply::Structured(none)),
        ])
        .await;
        let file = f.engine.attach_text("Book", &book).unwrap();
        let id = f.adds("Just add the ideas", vec![pick(&file, 0)], None);
        assert_eq!(f.settled(id).await.state, State::Done);
        let report = f.engine.review_get(id).unwrap().review.report.unwrap();
        let gave: Vec<(&str, usize, usize)> = report
            .read
            .iter()
            .map(|r| (r.title.as_str(), r.found, r.saved))
            .collect();
        assert_eq!(gave, [("One", 1, 1), ("Two", 0, 0)]);

        let source = "Sources/Book.md";
        let told = || {
            let read = f.engine.source_read(source).unwrap();
            assert_eq!(read.unplaced, 0);
            let sections = read.sections.into_iter();
            sections
                .map(|s| (s.title, s.ideas, s.found))
                .collect::<Vec<_>>()
        };
        let row = |title: &str, ideas, found| (title.to_string(), ideas, found);
        assert_eq!(told(), [row("One", 1, Some(1)), row("Two", 0, Some(0))]);

        let copy = f.engine.source_read(source).unwrap().sections[1]
            .text
            .clone();
        let library = f.read(&copy).unwrap();
        let deeper = || {
            f.engine
                .request_submit(NewRequest {
                    text: "Look deeper into it".into(),
                    options: Options {
                        deeper: Some(Deeper {
                            source: source.into(),
                            text: copy.clone(),
                            at: 1,
                        }),
                        ..Options::default()
                    },
                    ..NewRequest::default()
                })
                .unwrap()
                .id
        };
        let id = deeper();
        assert_eq!(f.settled(id).await.state, State::NeedsReview);
        let asked = f.model.request_text(4);
        assert!(asked.contains("- Spacing matters\n"), "{asked}");
        assert!(asked.contains("Two opens") && !asked.contains("One opens"));
        let ideas = f.engine.review_get(id).unwrap().review.ideas;
        assert_eq!(
            ideas.len(),
            1,
            "the one the reader has is left out: {ideas:?}"
        );
        assert_eq!((ideas[0].ticked, &ideas[0].doubt), (true, &None));
        f.engine.review_apply(id).unwrap();
        assert_eq!(f.read(&copy).unwrap(), library, "the text stays as it is");
        let note = f.read("Ideas/Openings have their own words.md").unwrap();
        assert!(note.contains("[[Book (text)#^p"), "{note}");
        let page = f.read(source).unwrap();
        assert!(page.contains("- [[Openings have their own words]]"));
        assert!(!page.contains("Again."), "{page}");
        assert_eq!(told(), [row("One", 1, Some(1)), row("Two", 1, Some(1))]);

        // Nothing more is there: said, with nothing to decide.
        let done = f.settled(deeper()).await;
        assert_eq!(done.state, State::Done, "{done:?}");
        assert!(done.summary.unwrap().starts_with("Nothing new"));
    }

    /// A drawing of a page is kept where it stood, shown by its text, and undone with it.
    #[tokio::test]
    async fn library_keeps_the_pictures_a_source_shows() {
        let none = json!({ "summary": "s", "ideas": [], "concepts": [] });
        let f = Fixture::new(vec![Ok(Reply::Structured(none))]).await;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Page.html");
        let drawing = "<svg width='200' height='100'><text x='5' y='20'>Cache</text></svg>";
        let page = format!("<h1>Page</h1><p>Before it.</p>{drawing}<p>After it.</p>");
        fs::write(&file, page).unwrap();
        let before = f.all();
        let picks = vec![pick(file.to_str().unwrap(), 0)];
        let id = f.adds("Just add the ideas", picks, None);
        let done = f.settled(id).await;
        assert_eq!(done.state, State::Done, "{done:?}");
        let copy = f.read("Library/Page (text).md").unwrap();
        let shown = copy.lines().find(|l| l.starts_with("![[")).unwrap();
        let path = shown
            .trim_start_matches("![[")
            .split(['|', ']'])
            .next()
            .unwrap();
        assert!(path.starts_with("Library/pictures/Page "), "{copy}");
        assert!(f.read(path).unwrap().contains("Cache"));
        assert!(
            copy.find("Before it.") < copy.find(path) && copy.find(path) < copy.find("After it.")
        );
        assert!(!format!("{:?}", f.engine.health().unwrap().unresolved).contains("pictures"));
        assert!(
            !f.config
                .path()
                .join("source-pictures")
                .join(id.to_string())
                .exists()
        );
        f.engine
            .history_undo_request(&ChangeCtx::user("Undo"), done.history_ids[0])
            .unwrap();
        assert_eq!(f.all(), before);
        assert_eq!(f.read(path), None);
    }

    #[tokio::test]
    async fn parts_of_one_source_become_its_sections() {
        let none = json!({ "summary": "s", "ideas": [], "concepts": [] });
        let f = Fixture::new(vec![Ok(Reply::Structured(none))]).await;
        let one = f.engine.attach_text("Opening", TALK).unwrap();
        let two = f.engine.attach_text("Closing", "It ends here.").unwrap();
        let picks = vec![pick(&one, 0), pick(&two, 0)];
        let id = f.adds("Just add the ideas", picks, Some("My book"));
        let done = f.settled(id).await;
        assert_eq!(done.state, State::Done, "{done:?}");
        let copy = f.read("Library/My book (text).md").unwrap();
        assert!(
            copy.contains("## Opening\n\n") && copy.contains("## Closing\n\nIt ends here."),
            "{copy}"
        );
        assert!(f.read("Sources/Opening.md").is_none());
    }
}
