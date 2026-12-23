//! Action steps and evidence across the second brain: one list, read from the idea notes, and the
//! writes of single lines. The notes hold everything; nothing is kept beside them.

use super::Engine;
use crate::changes::ChangeCtx;
use crate::error::{AppError, Result};
use crate::index::Index;
use crate::knowledge::{self, ItemRef, Passage};
use crate::lines::{self, ActionStep, Evidence, EvidenceKind, StepOrigin, StepState};
use crate::markdown::{self, PropValue};
use crate::notes::Workspace;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;

const STEPS: &str = "Action steps";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    #[default]
    Steps,
    Evidence,
}

/// What to list. An empty filter lets everything through.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct EntryQuery {
    pub what: What,
    /// A topic with everything below it.
    pub topic: Option<String>,
    /// A source, by path or name: what it gave.
    pub source: Option<String>,
    /// One idea, by path or name.
    pub idea: Option<String>,
    /// These ideas, by path.
    pub ideas: Option<Vec<String>>,
    pub states: Vec<StepState>,
    pub origins: Vec<StepOrigin>,
    pub kinds: Vec<EvidenceKind>,
}

/// One step or piece of evidence, with where it stands.
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    /// The idea note.
    pub path: String,
    /// The line of the note, from 1.
    pub line: usize,
    /// The line as written; a change names it, so that a note edited meanwhile is not changed.
    pub written: String,
    pub text: String,
    pub state: Option<StepState>,
    pub origin: Option<StepOrigin>,
    pub kind: Option<EvidenceKind>,
    pub passage: Option<Passage>,
    pub idea: ItemRef,
    pub sources: Vec<ItemRef>,
    pub topics: Vec<String>,
    /// Why it stands where it does in the list.
    pub reasons: Vec<String>,
}

/// The one a name or path means; an unknown one is refused.
fn named(index: &Index, what: &str) -> Result<String> {
    if index.get(what).is_some() {
        return Ok(what.to_string());
    }
    let name = what.trim_start_matches("[[").trim_end_matches("]]");
    index
        .resolve(name, "")
        .ok_or_else(|| AppError::not_found(format!("{what} is not in your second brain.")))
}

/// The idea notes the query is about, by path.
fn ideas_of(index: &Index, query: &EntryQuery) -> Result<Vec<String>> {
    let mut ideas = index.paths_of_kind("idea");
    if let Some(topic) = query.topic.as_deref().filter(|t| !t.trim().is_empty()) {
        let under = index.notes_with_tag(topic);
        ideas.retain(|path| under.contains(path));
    }
    if let Some(source) = query.source.as_deref() {
        let from = index
            .source_ideas()
            .remove(&named(index, source)?)
            .unwrap_or_default();
        ideas.retain(|path| from.contains(path));
    }
    if let Some(idea) = query.idea.as_deref() {
        let idea = named(index, idea)?;
        ideas.retain(|path| *path == idea);
    }
    if let Some(wanted) = &query.ideas {
        ideas.retain(|path| wanted.contains(path));
    }
    ideas.sort();
    Ok(ideas)
}

pub(super) fn entries(ws: &Workspace, query: &EntryQuery) -> Result<Vec<Entry>> {
    let index = &ws.index;
    let mut out: Vec<(u8, u32, Entry)> = Vec::new();
    for path in ideas_of(index, query)? {
        let Some(rec) = index.get(&path) else {
            continue;
        };
        let content = ws.vault.read(&path)?;
        let sources: Vec<ItemRef> = index
            .sources_of(rec)
            .into_iter()
            .map(|(source, _)| knowledge::item_ref(source))
            .collect();
        let important = matches!(
            rec.prop("importance"),
            Some(PropValue::Text(s)) if s.eq_ignore_ascii_case("high")
        );
        let entry = |line: usize, written: &str, text: String, passage: Option<String>| Entry {
            path: path.clone(),
            line,
            written: written.trim_end_matches('\r').to_string(),
            text,
            state: None,
            origin: None,
            kind: None,
            passage: passage.map(|link| knowledge::passage(index, &link, &path)),
            idea: knowledge::item_ref(rec),
            sources: sources.clone(),
            topics: rec
                .tags
                .iter()
                .filter(|t| *t != "source")
                .cloned()
                .collect(),
            reasons: Vec::new(),
        };
        match query.what {
            What::Steps => {
                for (line, written) in markdown::list_lines_under(&content, STEPS) {
                    let Some(step) = lines::read_step(written) else {
                        continue;
                    };
                    let asked = (query.states.is_empty() || query.states.contains(&step.state))
                        && (query.origins.is_empty()
                            || step.origin.is_some_and(|o| query.origins.contains(&o)));
                    if !asked {
                        continue;
                    }
                    let mut score = 0;
                    let mut reasons = Vec::new();
                    if important {
                        score += 4;
                        reasons.push("Important idea".to_string());
                    }
                    if sources.len() > 1 {
                        score += 2 * (sources.len() as u32 - 1);
                        reasons.push(format!("{} sources back it", sources.len()));
                    }
                    match step.origin {
                        Some(StepOrigin::Mine) => {
                            score += 1;
                            reasons.push("Your own".into());
                        }
                        Some(StepOrigin::Source) => {
                            score += 1;
                            reasons.push("A source says to".into());
                        }
                        _ => {}
                    }
                    // What was decided on comes first, what is finished with last.
                    let group = match step.state {
                        StepState::Planned => 0,
                        StepState::Suggested => 1,
                        StepState::Done => 2,
                        StepState::Dropped => 3,
                    };
                    let mut found = entry(line, written, step.text, step.passage);
                    found.state = Some(step.state);
                    found.origin = step.origin;
                    found.reasons = reasons;
                    out.push((group, score, found));
                }
            }
            What::Evidence => {
                for heading in ["Evidence", "Examples"] {
                    for (line, written) in markdown::list_lines_under(&content, heading) {
                        let Some(Evidence {
                            kind,
                            text,
                            passage,
                        }) = lines::read_evidence(written)
                        else {
                            continue;
                        };
                        let kind =
                            kind.or((heading == "Examples").then_some(EvidenceKind::Example));
                        if !query.kinds.is_empty()
                            && !kind.is_some_and(|k| query.kinds.contains(&k))
                        {
                            continue;
                        }
                        let mut found = entry(line, written, text, passage);
                        found.kind = kind;
                        let group = kind.map_or(u8::MAX, |k| k as u8);
                        out.push((group, 0, found));
                    }
                }
            }
        }
    }
    out.sort_by_key(|(group, score, entry)| {
        (*group, Reverse(*score), entry.path.clone(), entry.line)
    });
    Ok(out.into_iter().map(|(_, _, entry)| entry).collect())
}

/// The idea note at `path`; other files take no steps.
fn idea_content(ws: &Workspace, path: &str) -> Result<String> {
    if !ws.index.get(path).is_some_and(|r| r.kind == "idea") {
        return Err(AppError::invalid("Action steps belong to an idea."));
    }
    ws.vault.read(path)
}

fn write(ws: &mut Workspace, ctx: &ChangeCtx, path: &str, text: &str) -> Result<()> {
    ws.replace_file(ctx, path, text)?;
    ws.index.update_file(&ws.vault, path)?;
    Ok(())
}

impl Engine {
    /// Steps or evidence, the most worth attention first.
    pub fn entries(&self, query: &EntryQuery) -> Result<Vec<Entry>> {
        self.with_ws(|ws| entries(ws, query))
    }

    /// Changes the state or the text of one step, named by its line and the text on it. Returns
    /// the new line.
    pub fn step_set(
        &self,
        ctx: &ChangeCtx,
        path: &str,
        line: usize,
        expected: &str,
        state: Option<StepState>,
        text: Option<&str>,
    ) -> Result<String> {
        let moved = || {
            AppError::new(
                "conflict",
                "The note has changed since this step was listed. List the steps again.",
            )
        };
        self.write(|ws| {
            let content = idea_content(ws, path)?;
            let listed = markdown::list_lines_under(&content, STEPS)
                .iter()
                .any(|(at, _)| *at == line);
            let mut lines: Vec<String> = content.split('\n').map(str::to_string).collect();
            let at = line.checked_sub(1).ok_or_else(moved)?;
            let old = lines.get(at).ok_or_else(moved)?;
            let end = if old.ends_with('\r') { "\r" } else { "" };
            let old = old.trim_end_matches('\r');
            if !listed || old != expected {
                return Err(moved());
            }
            let mut step = lines::read_step(old).ok_or_else(moved)?;
            if let Some(state) = state {
                step.state = state;
            }
            if let Some(text) = text {
                step.text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                if step.text.is_empty() {
                    return Err(AppError::invalid("A step needs words."));
                }
            }
            let new = lines::rewrite_step(old, &step).ok_or_else(moved)?;
            if new != old {
                lines[at] = format!("{new}{end}");
                write(ws, ctx, path, &lines.join("\n"))?;
            }
            Ok(new)
        })
    }

    /// Adds a step of the owner's own to an idea.
    pub fn step_add(&self, ctx: &ChangeCtx, path: &str, text: &str) -> Result<()> {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            return Err(AppError::invalid("A step needs words."));
        }
        let line = lines::write_step(&ActionStep {
            text,
            state: StepState::Suggested,
            origin: Some(StepOrigin::Mine),
            passage: None,
        });
        self.write(|ws| {
            let content = idea_content(ws, path)?;
            let new = crate::ai::source::append_under_heading(&content, STEPS, &[line]);
            write(ws, ctx, path, &new)
        })
    }
}
