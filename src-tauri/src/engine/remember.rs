//! Ideas the owner keeps in mind (`keep_in_mind: true` on the note, set by one click and by nothing
//! else) and the up to three questions a day about them. The note carries only the property; the
//! questions and their days are the app's own (`book`).

mod book;
mod spacing;

use super::{Engine, open_vault_error};
use crate::ai::model;
use crate::ai::remember::{self as ask, About, Material};
use crate::changes::{self, ChangeCtx};
use crate::error::{AppError, Result};
use crate::index::{Index, NoteRec};
use crate::knowledge::{self, ItemRef, Passage};
use crate::markdown::{self, PropValue, Relation, Strength};
use crate::notes::{NoteDoc, Workspace};
use crate::props;
use crate::vault::stem_of;
pub use book::Recalled;
use book::{Book, InMind, Question};
use chrono::{Days, NaiveDate};
use serde::Serialize;

const KEEP: &str = "keep_in_mind";
/// An idea this young may be joined to one that is kept, without being kept itself.
const RECENT: Days = Days::new(30);
/// Questions written ahead at a time.
const AHEAD: usize = 3;
/// What the model reads of one idea, and what is shown of it.
const READ: usize = 3000;
const SHOWN: usize = 1200;

/// The question that is up, with what "Show" shows.
#[derive(Debug, Clone, Serialize)]
pub struct Recall {
    pub question: String,
    /// The idea asked about, then the one it is joined with.
    pub ideas: Vec<RecallIdea>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecallIdea {
    pub item: ItemRef,
    /// Its text up to the first heading, as Markdown.
    pub text: String,
    pub source: Option<ItemRef>,
    pub passage: Option<Passage>,
}

fn is_kept(rec: &NoteRec) -> bool {
    rec.kind_of().like_idea()
        && match rec.prop(KEEP) {
            Some(PropValue::Checkbox(on)) => *on,
            Some(PropValue::Text(text)) => text.eq_ignore_ascii_case("true"),
            _ => false,
        }
}

/// A newer idea stands in its place.
fn is_replaced(rec: &NoteRec) -> bool {
    rec.prop("superseded_by").is_some_and(|v| !v.is_empty())
}

fn in_mind(index: &Index) -> Vec<InMind> {
    index
        .records()
        .filter(|rec| is_kept(rec))
        .map(|rec| InMind {
            path: rec.path.clone(),
            hash: rec.hash,
            topics: rec.tags.clone(),
            askable: !is_replaced(rec),
        })
        .collect()
}

fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

/// The text of an idea before its first heading, or under it when nothing stands before.
fn lead(content: &str) -> String {
    let body: Vec<&str> = markdown::body(content).lines().collect();
    let mut text = String::new();
    let mut fenced = false;
    let mut from = 0;
    for (at, line) in body.iter().enumerate() {
        fenced ^= line.trim_start().starts_with("```");
        let heading =
            !fenced && line.starts_with('#') && line.trim_start_matches('#').starts_with(' ');
        if heading {
            text = markdown::text_of(&body[from..at], SHOWN + 1);
            if !text.trim().is_empty() {
                break;
            }
            from = at + 1;
        }
    }
    if text.trim().is_empty() {
        text = markdown::text_of(&body[from..], SHOWN + 1);
    }
    let text = text.trim();
    if text.chars().count() <= SHOWN {
        return text.to_string();
    }
    let cut: String = text.chars().take(SHOWN).collect();
    let end = cut.rfind(char::is_whitespace).unwrap_or(cut.len());
    format!("{}…", cut[..end].trim_end())
}

/// The idea without its connections, which the question must not ask about.
fn material(ws: &Workspace, path: &str) -> Result<Material> {
    let content = ws.vault.read(path)?;
    let mut inside = false;
    let kept: Vec<&str> = markdown::body(&content)
        .lines()
        .filter(|line| {
            if line.starts_with('#') {
                let name = line.trim_matches(|c: char| c == '#' || c.is_whitespace());
                inside = name.eq_ignore_ascii_case("connections");
            }
            !inside
        })
        .collect();
    Ok(Material {
        name: stem_of(path).to_string(),
        text: markdown::text_of(&kept, READ).trim().to_string(),
    })
}

/// How a second idea bears on the first, with the relation as the first one's.
fn relation_to(index: &Index, path: &str, other: &str) -> Option<Relation> {
    let found = index.ties_of(path);
    let tie = found.iter().find(|t| t.other.path == other)?;
    Some(tie.relation)
}

/// The idea a question about this one is joined with: one it contradicts, else one it is strongly
/// tied to, that is kept in mind too or is recent. Not when that one's question joins the two
/// already, and not after a question was refused.
fn partner(index: &Index, book: &Book, path: &str, today: NaiveDate) -> Option<String> {
    if book.ideas.get(path).is_some_and(|k| !k.refused.is_empty()) {
        return None;
    }
    let recent = |rec: &NoteRec| match rec.prop("created") {
        Some(PropValue::Date(day)) => day
            .parse::<NaiveDate>()
            .is_ok_and(|day| day + RECENT >= today),
        _ => false,
    };
    let joined = |other: &str| {
        let question = book.ideas.get(other).and_then(|k| k.question.as_ref());
        question.is_some_and(|q| q.with.as_deref() == Some(path))
    };
    index
        .ties_of(path)
        .into_iter()
        .filter(|t| match t.relation {
            Relation::Contradicts => true,
            Relation::Source | Relation::Concept => false,
            _ => t.strength == Some(Strength::Strong),
        })
        .filter(|t| t.other.path != path && t.other.kind_of().like_idea())
        .filter(|t| !is_replaced(t.other) && (is_kept(t.other) || recent(t.other)))
        .filter(|t| !joined(&t.other.path))
        .min_by_key(|t| {
            (
                t.relation != Relation::Contradicts,
                t.strength,
                t.other.path.as_str(),
            )
        })
        .map(|t| t.other.path.clone())
}

/// The question to ask about an idea now: the written one while both of its ideas are there, else
/// a plain one.
fn question_for(index: &Index, book: &Book, path: &str, today: NaiveDate) -> Question {
    let entry = book.ideas.get(path);
    if let Some(question) = entry.and_then(|k| k.question.as_ref())
        && question
            .with
            .as_ref()
            .is_none_or(|w| index.get(w).is_some())
    {
        return question.clone();
    }
    let with = partner(index, book, path, today);
    let other = with
        .as_deref()
        .and_then(|other| Some((stem_of(other), relation_to(index, path, other)?)));
    Question {
        text: ask::plain(stem_of(path), other, entry.map_or(0, |k| k.refused.len())),
        with,
    }
}

fn shown(ws: &Workspace, path: &str) -> Option<RecallIdea> {
    let index = &ws.index;
    let rec = index.get(path)?;
    let sources = index.sources_of(rec);
    let from = sources
        .iter()
        .find(|(_, passages)| !passages.is_empty())
        .or(sources.first());
    Some(RecallIdea {
        item: knowledge::item_ref(rec),
        text: lead(&ws.vault.read(path).ok()?),
        source: from.map(|(source, _)| knowledge::item_ref(source)),
        passage: from
            .and_then(|(_, passages)| passages.first())
            .map(|link| knowledge::passage(index, link, path))
            .filter(|passage| passage.path.is_some()),
    })
}

/// The question that is up, or the next one put up.
fn view(ws: &Workspace, book: &mut Book, today: NaiveDate) -> Option<Recall> {
    let index = &ws.index;
    let kept = in_mind(index);
    book.sync(&kept, |path| index.get(path).is_some(), today);
    let path = book.pick(&kept, today)?;
    let up = book.day.now.as_ref().map(|now| now.question.clone());
    let gone = |q: &Question| q.with.as_ref().is_some_and(|w| index.get(w).is_none());
    let question = match up {
        Some(question) if !gone(&question) => question,
        _ => {
            let question = question_for(index, book, &path, today);
            book.put_up(&path, question.clone(), today);
            question
        }
    };
    let ideas = std::iter::once(&path)
        .chain(&question.with)
        .filter_map(|p| shown(ws, p))
        .collect();
    Some(Recall {
        question: question.text,
        ideas,
    })
}

/// The ideas that may come up by tomorrow and have no written question.
fn unwritten(index: &Index, book: &Book, today: NaiveDate) -> Vec<String> {
    in_mind(index)
        .into_iter()
        .filter(|idea| idea.askable)
        .filter(|idea| {
            book.ideas.get(&idea.path).is_some_and(|entry| {
                entry.due <= today + Days::new(1)
                    && entry
                        .question
                        .as_ref()
                        .is_none_or(|q| q.with.as_ref().is_some_and(|w| index.get(w).is_none()))
            })
        })
        .take(AHEAD)
        .map(|idea| idea.path)
        .collect()
}

impl Engine {
    /// Reads the book, saving it when it was changed. The open folder is locked meanwhile, so no
    /// two of these meet.
    fn with_book<T>(&self, f: impl FnOnce(&Workspace, &mut Book) -> Result<T>) -> Result<T> {
        self.with_ws(|ws| {
            let folder = changes::vault_data(&self.inner.config_dir, ws.vault.root());
            let file = folder.join("remember.json");
            let mut book = Book::load(&file)?;
            let before = book.clone();
            let out = f(ws, &mut book)?;
            if book != before {
                book.save(&file)?;
            }
            Ok(out)
        })
    }

    /// Keeps an idea in mind, or stops. One history entry; its question is written meanwhile.
    pub fn remember_keep(&self, ctx: &ChangeCtx, path: &str, keep: bool) -> Result<NoteDoc> {
        let name = stem_of(path);
        let text = match keep {
            true => format!("Kept {name} in mind"),
            false => format!("Stopped asking about {name}"),
        };
        let doc = self.grouped(ctx, &text, |ctx| {
            self.write(|ws| {
                let doc = ws.read(path)?;
                let rec = ws.index.get(&doc.meta.path);
                if keep && !rec.is_some_and(|r| r.kind_of().like_idea()) {
                    return Err(AppError::invalid("Only an idea can be kept in mind."));
                }
                let value = keep.then_some(PropValue::Checkbox(true));
                let content = props::set(&doc.content, KEEP, value)?;
                if content == doc.content {
                    return Ok(doc);
                }
                ws.save(ctx, &doc.meta.path, &content, Some(&doc.hash))
            })
        })?;
        if keep {
            // The note is what counts; the book takes it in on the next look as well.
            let _ = self.with_book(|ws, book| {
                let kept = in_mind(&ws.index);
                book.sync(&kept, |path| ws.index.get(path).is_some(), today());
                Ok(())
            });
            self.write_questions(vec![doc.meta.path.clone()]);
        }
        Ok(doc)
    }

    /// The question to think about now; none when today's are done or nothing is kept in mind.
    pub fn remember_next(&self) -> Result<Option<Recall>> {
        self.recall(|_| Ok(()))
    }

    /// Takes the answer to the question that is up and gives the next one.
    pub fn remember_answer(&self, path: &str, outcome: Recalled) -> Result<Option<Recall>> {
        self.recall(|book| {
            book.answer(path, outcome, today());
            Ok(())
        })
    }

    /// Asks another question about the idea that is up: the owner's own, or a new one.
    pub async fn remember_question(
        &self,
        path: &str,
        text: Option<&str>,
    ) -> Result<Option<Recall>> {
        if let Some(text) = text {
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            if text.is_empty() {
                return Err(AppError::invalid("A question needs words."));
            }
            return self.recall(|book| {
                put_in_place(book, path, Question { text, with: None });
                Ok(())
            });
        }
        let up = self.with_book(|_, book| {
            let up = book.is_up(path);
            book.refuse(path);
            Ok(up)
        })?;
        if up && !self.write_question(path).await {
            // Without a model, or with no good answer from it, a plain one does.
            self.with_book(|ws, book| {
                let question = question_for(&ws.index, book, path, today());
                if let Some(now) = book.day.now.as_mut().filter(|now| now.path == path) {
                    now.question = question;
                }
                Ok(())
            })?;
        }
        self.recall(|_| Ok(()))
    }

    fn recall(&self, change: impl FnOnce(&mut Book) -> Result<()>) -> Result<Option<Recall>> {
        let today = today();
        let (view, ahead) = self.with_book(|ws, book| {
            change(book)?;
            let view = view(ws, book, today);
            Ok((view, unwritten(&ws.index, book, today)))
        })?;
        self.write_questions(ahead);
        Ok(view)
    }

    /// Has the missing questions written in the background, each asked for once in a run.
    fn write_questions(&self, mut paths: Vec<String>) {
        if paths.is_empty() || self.inner.model.available(model::ASSISTANT).is_err() {
            return;
        }
        let (Some(vault), Ok(runtime)) = (self.open_vault(), tokio::runtime::Handle::try_current())
        else {
            return;
        };
        {
            let mut asked = self.inner.questions.lock().unwrap();
            paths.retain(|path| asked.insert(format!("{vault}|{path}")));
        }
        let engine = self.clone();
        runtime.spawn(async move {
            for path in paths {
                engine.write_question(&path).await;
            }
        });
    }

    /// Has the model write the question of one idea. False when there is none to use.
    async fn write_question(&self, path: &str) -> bool {
        if self.inner.model.available(model::ASSISTANT).is_err() {
            return false;
        }
        let prepared = self.with_book(|ws, book| {
            let with = partner(&ws.index, book, path, today());
            let other = match &with {
                Some(other) => relation_to(&ws.index, path, other)
                    .map(|relation| Ok::<_, AppError>((material(ws, other)?, relation)))
                    .transpose()?,
                None => None,
            };
            let about = About {
                idea: material(ws, path)?,
                with: other,
            };
            let refused = book.ideas.get(path).map(|k| k.refused.clone());
            let vault = ws.vault.root().to_path_buf();
            Ok((vault, about, with, refused.unwrap_or_default()))
        });
        let Ok((vault, about, with, refused)) = prepared else {
            return false;
        };
        let model = self.inner.model.as_ref();
        let Some(text) = ask::write(model, &about, &refused, &self.writing_style()).await else {
            return false;
        };
        self.with_book(|ws, book| {
            if ws.vault.root() != vault {
                return Err(open_vault_error());
            }
            // One the owner wrote meanwhile stays.
            let replaced = refused != book.ideas.get(path).map_or(&[][..], |k| &k.refused);
            let written = book.ideas.get(path).is_some_and(|k| k.question.is_some());
            if replaced || written && !lost(&ws.index, book, path) {
                return Ok(());
            }
            let question = Question { text, with };
            // The one being thought about does not change under the reader, except on request.
            let up = book.day.now.as_ref().filter(|now| now.path == path);
            if up.is_some_and(|now| refused.contains(&now.question.text)) {
                put_in_place(book, path, question);
            } else if let Some(entry) = book.ideas.get_mut(path) {
                entry.question = Some(question);
            }
            Ok(())
        })
        .is_ok()
    }
}

/// The written question joins an idea that is gone.
fn lost(index: &Index, book: &Book, path: &str) -> bool {
    let question = book.ideas.get(path).and_then(|k| k.question.as_ref());
    question
        .and_then(|q| q.with.as_ref())
        .is_some_and(|with| index.get(with).is_none())
}

/// Makes this the idea's question, and the one that is up when the idea is.
fn put_in_place(book: &mut Book, path: &str, question: Question) {
    if let Some(entry) = book.ideas.get_mut(path) {
        entry.question = Some(question.clone());
    }
    if let Some(now) = book.day.now.as_mut().filter(|now| now.path == path) {
        now.question = question;
    }
}

#[cfg(test)]
mod tests;
