//! The account of what was learned, read from the journal: per request that added knowledge, what
//! it added. Nothing is recorded for it; a change that was undone, and a note that is gone, are
//! not counted.

use crate::commands::{Learned, Who};
use crate::error::Result;
use crate::index::{Index, ItemRef, Kind, NoteRec};
use crate::knowledge::item_ref;
use crate::markdown::{self, Relation};
use agent_kit::history::{ChangeRow, Filter, Journal, Origin, RequestRow};
use std::collections::{HashMap, HashSet};

/// How many connection lines a text holds.
fn connection_lines(text: &str) -> usize {
    let lines: HashSet<usize> = markdown::ties(text).iter().map(|t| t.line).collect();
    lines.len()
}

/// The lines under a connection that say why it holds: part of it, not something of their own.
fn reason_lines(text: &str) -> HashSet<&str> {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    markdown::ties(text)
        .iter()
        .flat_map(|t| t.line..t.end)
        .filter_map(|at| lines.get(at).copied())
        .collect()
}

/// How many `Source` lines a text holds.
fn source_lines(text: &str) -> usize {
    markdown::ties(text)
        .iter()
        .filter(|t| t.relation == Relation::Source)
        .count()
}

/// The lines `after` has beyond `before`, when it only added lines; `None` when it changed or
/// removed any. Blank lines and frontmatter are not compared.
fn inserted<'a>(before: &str, after: &'a str) -> Option<Vec<&'a str>> {
    fn lines(text: &str) -> impl Iterator<Item = &str> {
        markdown::body(text)
            .lines()
            .map(str::trim_end)
            .filter(|l| !l.is_empty())
    }
    let mut old = lines(before).peekable();
    let added = lines(after)
        .filter(|line| old.next_if_eq(line).is_none())
        .collect();
    old.peek().is_none().then_some(added)
}

/// False for what only ties notes together: a heading, a connection line, a listed link.
fn says_something(line: &str) -> bool {
    let line = line.trim();
    let listed = line.strip_prefix("- ").is_some_and(|item| {
        item.starts_with("[[") && item.ends_with("]]") && item.matches("[[").count() == 1
    });
    !(line.starts_with('#') && line.trim_start_matches('#').starts_with(' ')
        || listed
        || !markdown::ties(&format!("## Connections\n{line}\n")).is_empty())
}

#[derive(Default)]
struct Tally {
    at: String,
    source: Option<ItemRef>,
    sources: usize,
    created: HashSet<String>,
    ideas: usize,
    concepts: usize,
    questions: usize,
    added_to: Vec<ItemRef>,
    connections: usize,
}

impl Tally {
    /// Counts one change; `rows` must come oldest first.
    fn add(&mut self, journal: &Journal, rec: &NoteRec, row: &ChangeRow) -> Result<()> {
        let kind = rec.kind_of();
        let knowledge = matches!(
            kind,
            Kind::Source | Kind::Idea | Kind::Own(_) | Kind::Concept | Kind::Question
        );
        if row.created {
            if !knowledge || !self.created.insert(rec.path.clone()) {
                return Ok(());
            }
            match kind {
                Kind::Source => {
                    self.source.get_or_insert_with(|| item_ref(rec));
                    self.sources += 1;
                }
                Kind::Idea | Kind::Own(_) => self.ideas += 1,
                Kind::Concept => self.concepts += 1,
                _ => self.questions += 1,
            }
            // Erased texts are gone; the note still counts.
            if let (_, Some(after)) = journal.texts(row.id)? {
                self.connections += connection_lines(&after);
            }
        } else {
            let (Some(before), Some(after)) = journal.texts(row.id)? else {
                return Ok(());
            };
            let Some(new) = inserted(&before, &after) else {
                return Ok(());
            };
            let connections = connection_lines(&after).saturating_sub(connection_lines(&before));
            // A plain note counts when an idea was added to it, which brings its connections.
            if !knowledge && (kind != Kind::Note || connections == 0) {
                return Ok(());
            }
            self.connections += connections;
            // A further source of an idea that was there adds to it, though only a line says so.
            let gained = kind.like_idea() && source_lines(&after) > source_lines(&before);
            let reasons = reason_lines(&after);
            let told = |line: &str| !reasons.contains(line) && says_something(line);
            if (gained || new.into_iter().any(told))
                && !self.created.contains(&rec.path)
                && !self.added_to.iter().any(|a| a.path == rec.path)
            {
                self.added_to.push(item_ref(rec));
            } else if connections == 0 {
                return Ok(());
            }
        }
        self.at = row.at.clone().max(std::mem::take(&mut self.at));
        Ok(())
    }

    fn learned(self, request: &RequestRow) -> Option<Learned> {
        let nothing = self.source.is_none()
            && self.ideas + self.concepts + self.questions + self.connections == 0
            && self.added_to.is_empty();
        (!nothing).then(|| Learned {
            request: request.id.0,
            title: request.text.clone(),
            when: chrono::DateTime::parse_from_rfc3339(&self.at)
                .map(|at| at.timestamp_millis())
                .unwrap_or_default(),
            who: match request.origin {
                Origin::User => Who::User,
                Origin::Agent(_) => Who::Agent,
                Origin::AppAi => Who::Assistant,
            },
            source: self.source,
            sources: self.sources,
            new_ideas: self.ideas,
            added_to: self.added_to,
            concepts: self.concepts,
            connections: self.connections,
        })
    }
}

/// The requests that added knowledge, the latest first. With `about`, only those that created or
/// changed one of these notes.
pub fn account(
    journal: &Journal,
    index: &Index,
    about: Option<&HashSet<String>>,
    limit: usize,
) -> Result<Vec<Learned>> {
    let requests: HashMap<i64, RequestRow> = journal
        .requests(usize::MAX)?
        .into_iter()
        // Bringing an earlier text back teaches nothing new.
        .filter(|r| !r.text.starts_with("Restore: "))
        .map(|r| (r.id.0, r))
        .collect();
    // Newest first, so that the requests come in the order of their latest change.
    let mut order = Vec::new();
    let mut changes: HashMap<i64, Vec<ChangeRow>> = HashMap::new();
    for row in journal.list(Filter::default())? {
        let Some(request) = row.request else { continue };
        let counts = row.target.kind == "note"
            && row.undoes.is_none()
            && row.undone_by.is_none()
            && row.moved_from.is_none()
            && !row.deleted;
        if counts {
            let rows = changes.entry(request.0).or_default();
            if rows.is_empty() {
                order.push(request.0);
            }
            rows.push(row);
        }
    }
    let mut out = Vec::new();
    for id in order {
        if out.len() >= limit {
            break;
        }
        let (Some(request), Some(rows)) = (requests.get(&id), changes.get(&id)) else {
            continue;
        };
        if about.is_some_and(|paths| !rows.iter().any(|r| paths.contains(&r.target.id))) {
            continue;
        }
        let mut tally = Tally::default();
        for row in rows.iter().rev() {
            if let Some(rec) = index.get(&row.target.id).filter(|r| r.is_item()) {
                tally.add(journal, rec, row)?;
            }
        }
        out.extend(tally.learned(request));
    }
    Ok(out)
}
