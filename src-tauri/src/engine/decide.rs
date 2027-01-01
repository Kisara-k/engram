//! Deciding from what is known. A decision is an ordinary note in `Notes/`: `decision: open` or
//! `made`, an optional `look_back` day, and sections of plain lists the owner may edit:
//!
//! - `- **Rent**: What it says. [[Idea]] [[Study (text)#^p12|passage]]` under For, Against, Missing
//! - the same without the option for what is about all of them
//!
//! The ideas come from the briefing on the question; one more request sorts them. The owner's own
//! words in the note are never replaced: looking again only adds lines, and takes out only lines it
//! wrote itself that are no longer true.

use super::{Engine, open_vault_error};
use crate::ai::ask::question_name;
use crate::ai::decide::{self, MAX_OPTIONS, Material, Side, Sorted};
use crate::ai::model;
use crate::ai::source::{append_under_heading, first_sentence};
use crate::changes::ChangeCtx;
use crate::error::{AppError, Result};
use crate::index::{NoteRec, key_terms};
use crate::markdown::{self, PropValue};
use crate::notes::{self, Workspace};
use crate::{lines, props};
use chrono::{Local, NaiveDate, NaiveDateTime, TimeZone};
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::HashSet;

const OPTIONS: &str = "Options";
const FOR: &str = "For";
const AGAINST: &str = "Against";
const DISAGREE: &str = "Where the notes disagree";
const MISSING: &str = "Missing";
const STEPS: &str = "Next steps";
const CHOICE: &str = "My choice";
const OUTCOME: &str = "How it turned out";
/// Ideas found by words, when no model sorted them.
const FOUND: &str = "Ideas on this";

/// Said on a side of an option that has no point, so that a one-sided note shows it.
const NOTHING: &str = "Nothing in your notes.";
const NOTHING_AT_ALL: &str = "Your notes hold nothing about this yet.";
const ONE_IDEA: &str = "Everything here rests on one idea.";

/// A line after the question that is longer belongs to the question.
const OPTION_CHARS: usize = 80;
/// Any place in `Notes/`, from which links are written.
const FROM: &str = "Notes/x.md";
const WHEN: &str = "%Y-%m-%dT%H:%M:%S";

#[derive(Debug, Clone, Serialize)]
pub struct DecisionRow {
    pub path: String,
    pub question: String,
    pub made: bool,
    pub look_back: Option<String>,
    /// Its look-back day has come.
    pub due: bool,
    /// The first line of the owner's choice.
    pub choice: String,
}

/// A line of one of the lists, as Markdown without its marker and option.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DecisionLine {
    pub option: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Decision {
    #[serde(flatten)]
    pub row: DecisionRow,
    pub options: Vec<String>,
    pub pros: Vec<DecisionLine>,
    pub cons: Vec<DecisionLine>,
    pub disagree: Vec<String>,
    pub missing: Vec<DecisionLine>,
    pub steps: Vec<String>,
    pub found: Vec<String>,
    /// What the owner wrote after the first line of their choice.
    pub why: String,
    pub outcome: Vec<String>,
}

/// What starting or looking again did.
#[derive(Debug, Clone, Serialize)]
pub struct Decided {
    pub path: String,
    /// Lines added to a note that was looked at again.
    pub added: usize,
    /// What the owner should know about how it was put together.
    pub said: Option<String>,
    /// The number of the request that added the lines, to undo it.
    pub request: Option<i64>,
}

/// The question and the options written on the lines after it.
fn read_words(text: &str) -> (String, Vec<String>) {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let mut question = lines.next().unwrap_or_default().to_string();
    let mut options: Vec<String> = Vec::new();
    for line in lines {
        let name = decide::option_name(line);
        if line.chars().count() > OPTION_CHARS {
            question = format!("{question} {line}");
        } else if !name.is_empty()
            && options.len() < MAX_OPTIONS
            && !options.iter().any(|o| o.eq_ignore_ascii_case(&name))
        {
            options.push(name);
        }
    }
    (question, options)
}

/// `**Rent**: text` as the option and its text.
fn read_line(line: &str) -> DecisionLine {
    let line = strip_marker(line);
    let named = line.strip_prefix("**").and_then(|rest| {
        let (name, text) = rest.split_once("**")?;
        let text = text.trim_start().strip_prefix(':')?;
        Some((name.trim().trim_end_matches(':').to_string(), text.trim()))
    });
    match named {
        Some((name, text)) if !name.is_empty() => DecisionLine {
            option: Some(name),
            text: text.to_string(),
        },
        _ => DecisionLine {
            option: None,
            text: line.to_string(),
        },
    }
}

fn strip_marker(line: &str) -> &str {
    let line = line.trim();
    line.split_once([' ', '\t'])
        .map_or("", |(_, rest)| rest.trim())
}

fn write_line(option: Option<&str>, text: &str) -> String {
    match option.filter(|o| !o.is_empty()) {
        Some(option) => format!("- **{option}**: {text}"),
        None => format!("- {text}"),
    }
}

fn listed(content: &str, heading: &str) -> Vec<DecisionLine> {
    markdown::list_lines_under(content, heading)
        .into_iter()
        .map(|(_, line)| read_line(line))
        .filter(|line| !line.text.is_empty())
        .collect()
}

fn items(content: &str, heading: &str) -> Vec<String> {
    markdown::list_lines_under(content, heading)
        .into_iter()
        .map(|(_, line)| strip_marker(line).to_string())
        .filter(|line| !line.is_empty())
        .collect()
}

/// The lines of a section, from after its heading to before the next one of its level.
fn section(content: &str, heading: &str) -> Option<std::ops::Range<usize>> {
    let headings = markdown::parse(content).headings;
    let at = headings
        .iter()
        .position(|h| h.text.eq_ignore_ascii_case(heading))?;
    let end = headings[at + 1..]
        .iter()
        .find(|h| h.level <= headings[at].level)
        .map_or(content.lines().count(), |h| h.line - 1);
    Some(headings[at].line..end)
}

fn section_text(content: &str, heading: &str) -> String {
    section(content, heading).map_or_else(String::new, |range| {
        let lines: Vec<&str> = content.lines().collect();
        lines[range].join("\n").trim().to_string()
    })
}

/// Puts `text` in place of what the section holds; the section is added when it is missing.
fn set_section(content: &str, heading: &str, text: &str) -> String {
    let Some(range) = section(content, heading) else {
        let lines: Vec<String> = text.lines().map(str::to_string).collect();
        return append_under_heading(content, heading, &lines);
    };
    let end = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut lines: Vec<&str> = content.lines().collect();
    let last = range.end == lines.len();
    let mut new = vec![""];
    new.extend(text.lines());
    if !last {
        new.push("");
    }
    lines.splice(range, new);
    lines.join(end) + end
}

/// Takes out the list line of a section that reads exactly `line`.
fn drop_line(content: &str, heading: &str, line: &str) -> String {
    let found = markdown::list_lines_under(content, heading)
        .into_iter()
        .find(|(_, written)| written.trim_end() == line)
        .map(|(at, _)| at);
    match found {
        Some(at) => content
            .split_inclusive('\n')
            .enumerate()
            .filter(|(i, _)| i + 1 != at)
            .map(|(_, line)| line)
            .collect(),
        None => content.to_string(),
    }
}

fn state(rec: &NoteRec) -> Option<bool> {
    match rec.prop("decision")? {
        PropValue::Text(s) if s.eq_ignore_ascii_case("open") => Some(false),
        PropValue::Text(s) if s.eq_ignore_ascii_case("made") => Some(true),
        _ => None,
    }
}

fn is_date(text: &str) -> bool {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").is_ok()
}

/// The question as it was asked: quoted at the top when the note's name cannot hold it.
fn question_of(rec: &NoteRec, content: &str) -> String {
    let quoted: Vec<&str> = markdown::body(content)
        .lines()
        .map(str::trim)
        .skip_while(|l| l.is_empty())
        .take_while(|l| l.starts_with('>'))
        .map(|l| l.trim_start_matches('>').trim())
        .collect();
    match quoted.is_empty() {
        true => rec.stem.clone(),
        false => quoted.join(" "),
    }
}

fn row(rec: &NoteRec, content: &str) -> Option<DecisionRow> {
    let made = state(rec)?;
    let look_back = match rec.prop("look_back") {
        Some(PropValue::Date(day)) => Some(day.clone()),
        _ => None,
    };
    Some(DecisionRow {
        path: rec.path.clone(),
        question: question_of(rec, content),
        made,
        due: made && look_back.as_ref().is_some_and(|day| *day <= notes::today()),
        look_back,
        choice: section_text(content, CHOICE)
            .lines()
            .next()
            .unwrap_or_default()
            .trim()
            .to_string(),
    })
}

fn held(ws: &Workspace, path: &str) -> Result<(DecisionRow, String)> {
    let missing = || AppError::not_found(format!("{path} is not a decision."));
    let rec = ws.index.get(path).ok_or_else(missing)?;
    let content = ws.vault.read(path)?;
    let row = row(rec, &content).ok_or_else(missing)?;
    Ok((row, content))
}

fn read(row: DecisionRow, content: &str) -> Decision {
    let choice = section_text(content, CHOICE);
    Decision {
        row,
        options: items(content, OPTIONS),
        pros: listed(content, FOR),
        cons: listed(content, AGAINST),
        disagree: items(content, DISAGREE),
        missing: listed(content, MISSING),
        steps: items(content, STEPS),
        found: items(content, FOUND),
        why: choice
            .split_once('\n')
            .map_or("", |(_, why)| why.trim())
            .to_string(),
        outcome: items(content, OUTCOME),
    }
}

/// An idea's line as plain words, with the passage it links.
fn plain(line: &str) -> (String, Option<String>) {
    let passage = lines::read_evidence(line)
        .and_then(|e| e.passage)
        .or_else(|| lines::read_step(line).and_then(|s| s.passage));
    let mut text = String::new();
    let mut rest = line;
    while let Some((before, after)) = rest.split_once("[[") {
        let Some((inner, tail)) = after.split_once("]]") else {
            break;
        };
        text.push_str(before);
        let shown = inner.rsplit('|').next().unwrap_or(inner);
        if !shown.eq_ignore_ascii_case("passage") {
            text.push_str(shown);
        }
        rest = tail;
    }
    text.push_str(rest);
    (text.trim_end().to_string(), passage)
}

fn idea_material(ws: &Workspace, path: &str) -> Option<Material> {
    let rec = ws.index.get(path)?;
    let content = ws.vault.read(path).ok()?;
    let sources = ws.index.sources_of(rec);
    let passage = sources
        .iter()
        .flat_map(|(_, passages)| passages)
        .next()
        .and_then(|p| p.split('|').next())
        .map(|p| p.trim_end_matches('\\').to_string());
    Some(Material {
        name: rec.stem.clone(),
        link: ws.index.link_text_for(path, FROM),
        sources: sources.iter().map(|(s, _)| s.stem.clone()).collect(),
        lines: markdown::body(&content)
            .lines()
            .take_while(|l| {
                let heading = l.trim_start_matches('#');
                heading.len() == l.len() || !heading.trim().eq_ignore_ascii_case("connections")
            })
            .filter(|l| !l.trim().is_empty())
            .map(plain)
            .collect(),
        passage,
    })
}

/// Ideas for a decision and what the briefing said on the way.
#[derive(Default)]
struct Gathered {
    paths: Vec<String>,
    material: Vec<Material>,
    /// Marked as contradicting, by their place in `material`.
    contradict: Vec<(usize, usize)>,
    said: Option<String>,
}

/// What a note needs to know of what it holds before lines are added.
#[derive(Default)]
struct Counts {
    pros: usize,
    cons: usize,
    links: HashSet<String>,
}

/// What is said about an option, or about all of them alike.
fn counts(content: &str, option: Option<&str>) -> Counts {
    let mut found = Counts::default();
    let mut count = |heading: &str| {
        let mut n = 0;
        for line in listed(content, heading) {
            let same =
                line.option.as_deref().map(str::to_lowercase) == option.map(str::to_lowercase);
            if same && line.text != NOTHING {
                n += 1;
                let links = markdown::scan_links(&line.text, 0);
                found.links.extend(links.first().map(|l| l.target.clone()));
            }
        }
        n
    };
    (found.pros, found.cons) = (count(FOR), count(AGAINST));
    found
}

/// Says where an option has nothing on a side or rests on one idea, and takes that back when it is
/// no longer so. It is said on the first sorting and for a `fresh` option only: later, the owner
/// may have taken it out.
fn say_gaps(mut content: String, first: bool, fresh: &[String]) -> String {
    let options = items(&content, OPTIONS);
    let general = counts(&content, None);
    let mut any = general.pros + general.cons;
    // Without options the points themselves have two sides.
    let alone = (options.is_empty() && any > 0).then_some(None);
    for option in options.iter().map(|o| Some(o.as_str())).chain(alone) {
        let found = counts(&content, option);
        any += found.pros + found.cons;
        let new = first || option.is_some_and(|o| fresh.iter().any(|f| f == o));
        for (heading, n) in [(FOR, found.pros), (AGAINST, found.cons)] {
            let line = write_line(option, NOTHING);
            if n > 0 {
                content = drop_line(&content, heading, &line);
            } else if new {
                content = append_under_heading(&content, heading, &[line]);
            }
        }
        let line = write_line(option, ONE_IDEA);
        if found.links.len() > 1 {
            content = drop_line(&content, MISSING, &line);
        } else if new && found.links.len() == 1 {
            content = append_under_heading(&content, MISSING, &[line]);
        }
    }
    let line = write_line(None, NOTHING_AT_ALL);
    if any > 0 || !items(&content, FOUND).is_empty() {
        content = drop_line(&content, MISSING, &line);
    } else if first {
        content = append_under_heading(&content, MISSING, &[line]);
    }
    content
}

/// Adds what was sorted to the note; `first` for a note that no model has sorted yet. Returns the
/// text and how many points were added.
fn add(content: &str, sorted: &Sorted, first: bool, fresh: &[String]) -> (String, usize) {
    let mut text = content.to_string();
    let mut added = 0;
    let mut put = |text: &mut String, heading: &str, line: String| {
        let there = markdown::list_lines_under(text, heading)
            .iter()
            .any(|(_, l)| l.trim_end() == line);
        if !there {
            *text = append_under_heading(text, heading, &[line]);
            added += 1;
        }
    };
    let name = |option: Option<usize>| option.map(|i| sorted.options[i].as_str());
    if items(&text, OPTIONS).is_empty() {
        let names: Vec<String> = sorted
            .options
            .iter()
            .filter(|o| !o.is_empty())
            .map(|o| write_line(None, o))
            .collect();
        if !names.is_empty() {
            text = append_under_heading(&text, OPTIONS, &names);
        }
    }
    for point in &sorted.points {
        let heading = match point.side {
            Side::For => FOR,
            Side::Against => AGAINST,
        };
        let line = write_line(
            name(point.option),
            &format!("{} {}", point.text, point.links),
        );
        put(&mut text, heading, line);
    }
    if !sorted.disagree.is_empty() {
        text = with_section(&text, DISAGREE, MISSING);
    }
    for line in &sorted.disagree {
        put(&mut text, DISAGREE, write_line(None, line));
    }
    if first && items(&text, MISSING).is_empty() {
        for (option, line) in &sorted.missing {
            text = append_under_heading(&text, MISSING, &[write_line(name(*option), line)]);
        }
    }
    if first && items(&text, STEPS).is_empty() {
        for line in &sorted.steps {
            text = append_under_heading(&text, STEPS, &[write_line(None, line)]);
        }
    }
    (say_gaps(text, first, fresh), added)
}

/// The note before anything is known: every section in its place.
fn blank(question: &str, options: &[String]) -> String {
    let mut note = format!(
        "---\ndecision: open\ncreated: {}\ntags: []\n---\n\n",
        notes::today()
    );
    if question_name(question) != question.trim_end_matches(['?', '.']) {
        note.push_str(&format!("> {question}\n\n"));
    }
    for heading in [OPTIONS, FOR, AGAINST, MISSING, STEPS, CHOICE] {
        note.push_str(&format!("## {heading}\n\n"));
        if heading == OPTIONS && !options.is_empty() {
            for option in options {
                note.push_str(&format!("- {option}\n"));
            }
            note.push('\n');
        }
    }
    note.trim_end().to_string() + "\n"
}

/// The note with an empty section in front of another, unless it has the section.
fn with_section(content: &str, heading: &str, before: &str) -> String {
    let (None, Some(next)) = (section(content, heading), section(content, before)) else {
        return content.to_string();
    };
    let mut lines: Vec<String> = content.lines().map(str::to_string).collect();
    let at = next.start - 1;
    lines.splice(at..at, [format!("## {heading}"), String::new()]);
    lines.join(if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }) + "\n"
}

/// When an item last changed, in milliseconds.
fn changed(ws: &Workspace, path: &str) -> i64 {
    ws.index.get(path).map_or(0, |r| r.mtime)
}

impl Engine {
    pub fn decisions(&self) -> Result<Vec<DecisionRow>> {
        self.with_ws(|ws| {
            let mut found: Vec<(bool, Reverse<i64>, DecisionRow)> = ws
                .index
                .records()
                .filter(|r| r.is_item() && state(r).is_some())
                .filter_map(|r| {
                    let row = row(r, &ws.vault.read(&r.path).ok()?)?;
                    Some((row.made, Reverse(r.ctime), row))
                })
                .collect();
            found.sort_by(|a, b| (a.0, a.1, &a.2.path).cmp(&(b.0, b.1, &b.2.path)));
            Ok(found.into_iter().map(|(_, _, row)| row).collect())
        })
    }

    pub fn decision(&self, path: &str) -> Result<Decision> {
        self.with_ws(|ws| {
            let (row, content) = held(ws, path)?;
            Ok(read(row, &content))
        })
    }

    /// The ideas a question is about, by meaning with a model, by shared words without one. `keep`
    /// says which of them count.
    async fn gather(
        &self,
        question: &str,
        options: &[String],
        keep: impl Fn(&Workspace, &str) -> bool,
    ) -> Result<Gathered> {
        let asked = match options.is_empty() {
            true => question.to_string(),
            false => format!("{question} ({})", options.join("; ")),
        };
        let briefing = match self.inner.model.available(model::ADD_SOURCE) {
            Ok(()) => self.briefing_question(&asked).await?,
            Err(_) => {
                let paths = self.with_ws(|ws| {
                    let hits = ws.index.search_any(&key_terms(&asked), 40);
                    Ok(hits
                        .into_iter()
                        .map(|h| h.path)
                        .take(15)
                        .collect::<Vec<_>>())
                })?;
                self.briefing_ideas(&asked, &paths)?
            }
        };
        self.with_ws(|ws| {
            let mut found = Gathered {
                said: briefing.said,
                ..Default::default()
            };
            for path in &briefing.paths {
                // What a newer idea took the place of says nothing any more.
                let replaced = ws
                    .index
                    .get(path)
                    .is_some_and(|r| r.link_prop("superseded_by").is_some());
                if !replaced
                    && keep(ws, path)
                    && let Some(idea) = idea_material(ws, path)
                {
                    found.paths.push(path.clone());
                    found.material.push(idea);
                }
            }
            let at = |path: &str| found.paths.iter().position(|p| p == path);
            found.contradict = briefing
                .contradictions
                .iter()
                .filter_map(|c| Some((at(&c.from.path)?, at(&c.to.path)?)))
                .collect();
            for hit in &briefing.passages {
                let Some(block) = &hit.block else { continue };
                let text = ws
                    .index
                    .section(&hit.path, Some(&format!("^{block}")), 1500)
                    .map(|s| s.text)
                    .unwrap_or_default();
                if keep(ws, &hit.path) && !text.is_empty() {
                    let name = ws.index.link_text_for(&hit.path, FROM);
                    found.material.push(Material {
                        name: hit.name.clone(),
                        passage: Some(format!("{name}#^{block}")),
                        lines: vec![(text, None)],
                        ..Default::default()
                    });
                }
            }
            Ok(found)
        })
    }

    /// `None` with a reason when no model could sort.
    async fn sort(
        &self,
        question: &str,
        options: &[String],
        found: &Gathered,
        written: &[String],
    ) -> (Option<Sorted>, Option<String>) {
        if let Err(e) = self.inner.model.available(model::ADD_SOURCE) {
            return (
                None,
                Some(format!("The ideas are not sorted: {}", e.message)),
            );
        }
        let mut request = decide::request(
            question,
            options,
            &found.material,
            &found.contradict,
            written,
        );
        request.system = crate::ai::writing::guided(&request.system, &self.writing_style());
        let outcome = self.inner.model.answer(model::ADD_SOURCE, request).await;
        match outcome
            .and_then(|a| decide::read_answer(a.structured, &a.text, options, &found.material))
        {
            Ok(sorted) => (Some(sorted), found.said.clone()),
            Err(e) => (
                None,
                Some(format!("The ideas are not sorted: {}", e.message)),
            ),
        }
    }

    /// Makes the note of a new decision from what the notes say.
    pub async fn decision_start(&self, ctx: &ChangeCtx, text: &str) -> Result<Decided> {
        let (question, options) = read_words(text);
        let base = question_name(&question);
        if question.is_empty() {
            return Err(AppError::invalid("Write what you are deciding."));
        }
        let vault = self.open_vault().ok_or_else(open_vault_error)?;
        let began = Local::now().format(WHEN).to_string();
        let found = self.gather(&question, &options, |_, _| true).await?;
        let (sorted, said) = self.sort(&question, &options, &found, &[]).await;
        let path = self.grouped(ctx, &format!("Gathered for \"{base}\""), |ctx| {
            self.write(|ws| {
                if ws.vault.root().display().to_string() != vault {
                    return Err(open_vault_error());
                }
                let mut note = blank(&question, &options);
                match &sorted {
                    Some(sorted) => {
                        note = add(&note, sorted, true, &[]).0;
                        note = props::set(&note, "looked", Some(PropValue::DateTime(began)))?;
                    }
                    None => note = with_found(ws, &note, &found.paths),
                }
                let mut name = base.clone();
                let mut n = 2;
                while ws.index.resolve(&name, FROM).is_some()
                    || ws.vault.exists(&format!("Notes/{name}.md"))
                {
                    name = format!("{base} {n}");
                    n += 1;
                }
                ws.create(ctx, "Notes", &name, &note)
            })
        })?;
        Ok(Decided {
            path,
            added: 0,
            said,
            request: None,
        })
    }

    /// Adds what ideas say that are new or changed since the note was last put together. A line the
    /// owner took out stays out as long as its idea is as it was.
    pub async fn decision_look_again(&self, ctx: &ChangeCtx, path: &str) -> Result<Decided> {
        let vault = self.open_vault().ok_or_else(open_vault_error)?;
        let began = Local::now().format(WHEN).to_string();
        let (decision, looked, fresh, news) = self.with_ws(|ws| {
            let (row, content) = held(ws, path)?;
            let looked = match ws.index.get(path).and_then(|r| r.prop("looked")) {
                Some(PropValue::DateTime(at)) => NaiveDateTime::parse_from_str(at, WHEN)
                    .ok()
                    .and_then(|at| Local.from_local_datetime(&at).earliest())
                    .map(|at| at.timestamp_millis()),
                _ => None,
            };
            let looked = looked.unwrap_or(0);
            let decision = read(row, &content);
            // An option the owner added since is looked up in everything.
            let fresh: Vec<String> =
                decision
                    .options
                    .iter()
                    .filter(|o| {
                        looked > 0
                            && !decision.pros.iter().chain(&decision.cons).any(|l| {
                                l.option.as_ref().is_some_and(|n| n.eq_ignore_ascii_case(o))
                            })
                    })
                    .cloned()
                    .collect();
            let news = !fresh.is_empty()
                || ws
                    .index
                    .records()
                    .any(|r| r.kind_of().like_idea() && r.mtime >= looked);
            Ok((decision, looked, fresh, news))
        })?;
        let first = looked == 0;
        let nothing = |said| Decided {
            path: path.to_string(),
            added: 0,
            said,
            request: None,
        };
        if !news {
            return Ok(nothing(None));
        }
        let question = &decision.row.question;
        let mut found = self
            .gather(question, &decision.options, |ws, idea| {
                !fresh.is_empty() || changed(ws, idea) >= looked
            })
            .await?;
        if found.material.is_empty() && !first && fresh.is_empty() {
            return Ok(nothing(found.said.take()));
        }
        let written: Vec<String> = [&decision.pros, &decision.cons]
            .into_iter()
            .flatten()
            .filter(|l| l.text != NOTHING)
            .map(|l| match &l.option {
                Some(option) => format!("{option}: {}", l.text),
                None => l.text.clone(),
            })
            .collect();
        let (sorted, said) = self
            .sort(question, &decision.options, &found, &written)
            .await;
        let label = format!("Looked again at \"{}\"", crate::vault::stem_of(path));
        let (added, request) = self.grouped(ctx, &label, |ctx| {
            self.write(|ws| {
                if ws.vault.root().display().to_string() != vault {
                    return Err(open_vault_error());
                }
                // Read again: the owner may have written in it meanwhile.
                let (_, content) = held(ws, path)?;
                let (new, added) = match &sorted {
                    Some(sorted) => {
                        let mut new = unsaid(ws, &content, sorted, &found.paths);
                        new.points.retain(|p| {
                            let of = p.option.map(|i| &new.options[i]);
                            of.is_some_and(|o| fresh.contains(o))
                                || found
                                    .paths
                                    .get(p.idea)
                                    .is_none_or(|i| changed(ws, i) >= looked)
                        });
                        let content = without_found(ws, &content, sorted, &found.paths);
                        let (new, added) = add(&content, &new, first, &fresh);
                        let at = Some(PropValue::DateTime(began));
                        (props::set(&new, "looked", at)?, added)
                    }
                    None => {
                        let new = with_found(ws, &content, &found.paths);
                        let count = |c: &str| items(c, FOUND).len();
                        let added = count(&new) - count(&content);
                        (new, added)
                    }
                };
                if new != content {
                    ws.replace_file(ctx, path, &new)?;
                    ws.index.update_file(&ws.vault, path)?;
                }
                Ok((added, ctx.request))
            })
        })?;
        Ok(Decided {
            path: path.to_string(),
            added,
            said,
            request,
        })
    }

    /// Writes the owner's choice, why, and the day to look back.
    pub fn decision_choose(
        &self,
        ctx: &ChangeCtx,
        path: &str,
        choice: &str,
        why: &str,
        look_back: Option<&str>,
    ) -> Result<()> {
        let choice = choice.split_whitespace().collect::<Vec<_>>().join(" ");
        if choice.is_empty() {
            return Err(AppError::invalid("Write what you choose."));
        }
        if look_back.is_some_and(|day| !is_date(day)) {
            return Err(AppError::invalid("Choose a day to look back."));
        }
        let text = match why.trim() {
            "" => choice,
            why => format!("{choice}\n\n{why}"),
        };
        self.change(ctx, path, "Decided", |content| {
            let content = set_section(content, CHOICE, &text);
            let content = props::set(&content, "decision", Some(PropValue::Text("made".into())))?;
            let day = look_back.map(|day| PropValue::Date(day.to_string()));
            props::set(&content, "look_back", day)
        })
        .map(|_| ())
    }

    /// Writes how a decision turned out under today's date; its look-back day is done with.
    /// Gives the number of the request.
    pub fn decision_turned_out(
        &self,
        ctx: &ChangeCtx,
        path: &str,
        text: &str,
    ) -> Result<Option<i64>> {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            return Err(AppError::invalid("Write how it turned out."));
        }
        let line = format!("- {}: {text}", notes::today());
        self.change(ctx, path, "How it turned out:", |content| {
            let content = append_under_heading(content, OUTCOME, &[line]);
            props::set(&content, "look_back", None)
        })
    }

    /// Puts off the day to look back. Gives the number of the request.
    pub fn decision_later(&self, ctx: &ChangeCtx, path: &str, day: &str) -> Result<Option<i64>> {
        if !is_date(day) {
            return Err(AppError::invalid("Choose a day to look back."));
        }
        self.change(ctx, path, "Look back later:", |content| {
            props::set(content, "look_back", Some(PropValue::Date(day.to_string())))
        })
    }

    fn change(
        &self,
        ctx: &ChangeCtx,
        path: &str,
        label: &str,
        edit: impl FnOnce(&str) -> Result<String>,
    ) -> Result<Option<i64>> {
        let label = format!("{label} \"{}\"", crate::vault::stem_of(path));
        self.grouped(ctx, &label, |ctx| {
            self.write(|ws| {
                let (_, content) = held(ws, path)?;
                let new = edit(&content)?;
                if new != content {
                    ws.replace_file(ctx, path, &new)?;
                    ws.index.update_file(&ws.vault, path)?;
                }
                Ok(ctx.request)
            })
        })
    }
}

/// The line an idea found by words gets.
fn found_line(ws: &Workspace, path: &str) -> String {
    let content = ws.vault.read(path).unwrap_or_default();
    let (first, _) = plain(&first_sentence(markdown::body(&content)));
    let link = ws.index.link_text_for(path, FROM);
    format!("- [[{link}]] {first}").trim_end().to_string()
}

fn linked(ws: &Workspace, content: &str, from: &str) -> HashSet<String> {
    markdown::parse(content)
        .links
        .iter()
        .filter_map(|l| ws.index.resolve(&l.target, from))
        .collect()
}

/// The note with the ideas it does not name yet, unsorted, before the owner's choice.
fn with_found(ws: &Workspace, content: &str, paths: &[String]) -> String {
    let there = linked(ws, content, FROM);
    let lines: Vec<String> = paths
        .iter()
        .filter(|p| !there.contains(*p))
        .map(|p| found_line(ws, p))
        .collect();
    if lines.is_empty() {
        return match there.is_empty() {
            true => say_gaps_unsorted(content),
            false => content.to_string(),
        };
    }
    let content = drop_line(content, MISSING, &write_line(None, NOTHING_AT_ALL));
    append_under_heading(&with_section(&content, FOUND, FOR), FOUND, &lines)
}

fn say_gaps_unsorted(content: &str) -> String {
    let line = write_line(None, NOTHING_AT_ALL);
    match items(content, MISSING).is_empty() {
        true => append_under_heading(content, MISSING, &[line]),
        false => content.to_string(),
    }
}

/// The note without the lines that listed an idea unsorted and that it now has sorted. A line the
/// owner changed stays.
fn without_found(ws: &Workspace, content: &str, sorted: &Sorted, paths: &[String]) -> String {
    let mut text = content.to_string();
    for path in sorted.points.iter().filter_map(|p| paths.get(p.idea)) {
        text = drop_line(&text, FOUND, &found_line(ws, path));
    }
    if text != content
        && let Some(range) = section(&text, FOUND)
        && section_text(&text, FOUND).is_empty()
    {
        text = text
            .split_inclusive('\n')
            .enumerate()
            .filter(|(i, _)| !(range.start - 1..range.end).contains(i))
            .map(|(_, line)| line)
            .collect();
    }
    text
}

/// Only the points whose idea does not yet speak on that side of that option.
fn unsaid(ws: &Workspace, content: &str, sorted: &Sorted, paths: &[String]) -> Sorted {
    let mut out = sorted.clone();
    out.points.retain(|point| {
        let heading = match point.side {
            Side::For => FOR,
            Side::Against => AGAINST,
        };
        let option = point.option.map(|i| sorted.options[i].as_str());
        let Some(path) = paths.get(point.idea) else {
            return true;
        };
        !listed(content, heading).iter().any(|line| {
            line.option.as_deref().map(str::to_lowercase) == option.map(str::to_lowercase)
                && markdown::scan_links(&line.text, 0)
                    .iter()
                    .any(|l| ws.index.resolve(&l.target, FROM).as_ref() == Some(path))
        })
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::model::Scripted;
    use crate::engine::properties::testing::{Fixture, ctx};
    use serde_json::json;
    use std::fs::{File, FileTimes};
    use std::sync::Arc;
    use std::time::{Duration, SystemTime};

    const FREE: (&str, &str) = (
        "Ideas/Renting keeps you free.md",
        "---\ntype: idea\n---\nWho is renting can leave within three months.\n\n## Evidence\n\n- Study: Forty percent moved for work. [[Homes (text)#^p14|passage]]\n\n## Connections\n\n- Contradicts: [[Owners stay put]] (strong)\n",
    );
    const STAY: (&str, &str) = (
        "Ideas/Owners stay put.md",
        "---\ntype: idea\n---\nPeople who buy move half as often as before.\n",
    );
    const OLD: (&str, &str) = (
        "Ideas/Buying always pays.md",
        "---\ntype: idea\nsuperseded_by: \"[[Owners stay put]]\"\n---\nTo buy pays in every case.\n",
    );
    const NOTE: &str = "Notes/Should I rent or buy.md";

    fn pick(names: &[&str]) -> Result<String> {
        Ok(json!({ "ideas": names, "phrases": [] }).to_string())
    }

    fn sorting(points: serde_json::Value) -> Result<String> {
        Ok(
            json!({ "options": ["Rent", "Buy"], "points": points, "disagree": [],
                   "missing": [{ "option": 2, "text": "What a loan costs you." }],
                   "steps": ["Ask the bank for an offer."] })
            .to_string(),
        )
    }

    fn rent_point() -> serde_json::Value {
        json!({ "option": 1, "side": "for", "idea": 1, "quote": "Forty percent moved for work",
                "text": "You can follow work." })
    }

    async fn fixture(
        notes: &[(&str, &str)],
        replies: Vec<Result<String>>,
    ) -> (Fixture, Arc<Scripted>) {
        let model = Arc::new(Scripted::replying(replies));
        (Fixture::with_model(notes, model.clone()).await, model)
    }

    /// Sets when a file changed, and has the engine read it again.
    fn date(f: &Fixture, path: &str, ahead: i64) {
        let at = match ahead < 0 {
            true => SystemTime::now() - Duration::from_secs(ahead.unsigned_abs()),
            false => SystemTime::now() + Duration::from_secs(ahead as u64),
        };
        f.engine
            .with_ws(|ws| {
                let file = File::options()
                    .write(true)
                    .open(ws.vault.abs(path)?)
                    .unwrap();
                file.set_times(FileTimes::new().set_modified(at)).unwrap();
                drop(file);
                ws.index.remove(path)?;
                ws.index.update_file(&ws.vault, path)?;
                Ok(())
            })
            .unwrap();
    }

    #[tokio::test]
    async fn decide_makes_a_plain_note_that_shows_its_basis_and_its_gaps() {
        let (f, model) = fixture(
            &[FREE, STAY, OLD],
            vec![
                pick(&[
                    "Renting keeps you free",
                    "Buying always pays",
                    "Owners stay put",
                ]),
                sorting(json!([rent_point()])),
            ],
        )
        .await;
        let done = f
            .engine
            .decision_start(&ctx(), "Should I rent or buy?")
            .await
            .unwrap();
        assert_eq!(done.path, NOTE);
        let note = f.read(NOTE);
        for part in [
            "decision: open\n",
            "## Options\n\n- Rent\n- Buy\n",
            "## For\n\n- **Rent**: You can follow work. [[Renting keeps you free]] [[Homes (text)#^p14|passage]]\n- **Buy**: Nothing in your notes.\n",
            "## Against\n\n- **Rent**: Nothing in your notes.\n- **Buy**: Nothing in your notes.\n",
            "- **Buy**: What a loan costs you.\n- **Rent**: Everything here rests on one idea.\n",
            "## Next steps\n\n- Ask the bank for an offer.\n",
        ] {
            assert!(note.contains(part), "{part}\n---\n{note}");
        }
        assert!(note.ends_with("## My choice\n"), "{note}");
        // What a newer idea replaced is not offered; a marked contradiction is told.
        let asked = model.request_text(1);
        assert!(!asked.contains("Buying always pays") && !asked.contains("Contradicts:"));
        assert!(asked.contains("ideas 1 and 2 as contradicting"), "{asked}");
        assert_eq!(f.requests().len(), 1);
        f.engine
            .history_undo_request(&ctx(), f.requests()[0].0)
            .unwrap();
        assert!(f.engine.decisions().unwrap().is_empty());
    }

    #[tokio::test]
    async fn decide_one_sided_notes_say_so_also_without_options() {
        let answer = json!({ "options": [], "disagree": [], "missing": [], "steps": [], "points": [{
            "option": 0, "side": "for", "idea": 1, "quote": "can leave within three months",
            "text": "You can leave soon." }] });
        let (f, _) = fixture(
            &[FREE],
            vec![pick(&["Renting keeps you free"]), Ok(answer.to_string())],
        )
        .await;
        let done = f.engine.decision_start(&ctx(), "Renting").await.unwrap();
        let found = f.engine.decision(&done.path).unwrap();
        assert_eq!(
            (found.pros.len(), found.cons[0].text.as_str()),
            (1, NOTHING)
        );
        assert_eq!(found.missing[0].text, ONE_IDEA);
    }

    #[tokio::test]
    async fn decide_without_a_model_lists_the_ideas_found_by_words() {
        let mut model = Scripted::replying(vec![]);
        model.unavailable = Some(AppError::new("no_model", "No model is chosen."));
        let f = Fixture::with_model(&[FREE, STAY, OLD], Arc::new(model)).await;
        let e = &f.engine;
        let done = e
            .decision_start(&ctx(), "Renting?\n- Rent\n- Buy")
            .await
            .unwrap();
        assert!(done.said.unwrap().contains("No model is chosen."));
        let found = e.decision(&done.path).unwrap();
        assert_eq!(found.options, ["Rent", "Buy"]);
        assert!(found.pros.is_empty() && found.cons.is_empty() && found.missing.is_empty());
        assert_eq!(
            found.found,
            [
                "[[Renting keeps you free]] Who is renting can leave within three months.",
                "[[Owners stay put]] People who buy move half as often as before."
            ]
        );
        let none = e.decision_start(&ctx(), "Zebra stripes").await.unwrap();
        assert_eq!(
            e.decision(&none.path).unwrap().missing[0].text,
            NOTHING_AT_ALL
        );
    }

    #[tokio::test]
    async fn decide_looking_again_adds_what_is_new_and_keeps_the_owners_edits() {
        let against = json!({ "option": 1, "side": "against", "idea": 1,
            "quote": "move half as often", "text": "You move more often than owners." });
        let share = json!({ "option": 3, "side": "for", "idea": 1,
            "quote": "Forty percent moved for work", "text": "Sharing keeps you as free." });
        let (f, model) = fixture(
            &[FREE],
            vec![
                pick(&["Renting keeps you free"]),
                sorting(json!([rent_point()])),
                pick(&["Renting keeps you free", "Owners stay put"]),
                sorting(json!([against])),
                pick(&["Renting keeps you free"]),
                sorting(json!([rent_point(), share])),
            ],
        )
        .await;
        date(&f, FREE.0, -60);
        let e = &f.engine;
        e.decision_start(&ctx(), "Should I rent or buy?")
            .await
            .unwrap();
        let again = e.decision_look_again(&ctx(), NOTE).await.unwrap();
        assert_eq!((again.added, model.requests.lock().unwrap().len()), (0, 2));

        // The owner takes a line out, writes one and a heading of their own.
        let mine = f
            .read(NOTE)
            .replace("- **Rent**: You can follow work. [[Renting keeps you free]] [[Homes (text)#^p14|passage]]\n", "")
            .replace("## Next steps", "- What my sister thinks\n\n## Family\n\nThey vote rent.\n\n## Next steps");
        e.note_save(&ctx(), NOTE, &mine, None).unwrap();
        e.note_create(
            &ctx(),
            "Ideas",
            "Owners stay put",
            None,
            Some(STAY.1.into()),
        )
        .unwrap();
        date(&f, STAY.0, 5);
        let again = e.decision_look_again(&ctx(), NOTE).await.unwrap();
        assert_eq!(again.added, 1);
        let note = f.read(NOTE);
        assert!(!note.contains("You can follow work"), "{note}");
        assert!(note.contains("- What my sister thinks\n\n## Family\n\nThey vote rent.\n"));
        assert!(note.contains(
            "## Against\n\n- **Buy**: Nothing in your notes.\n- **Rent**: You move more often than owners. [[Owners stay put]]\n"
        ), "{note}");
        // Only the idea that is new was sorted.
        assert!(!model.request_text(3).contains("Renting keeps you free"));
        assert_eq!(note.matches("What a loan costs you.").count(), 1);

        // An option added by hand is looked up in all ideas; what was taken out stays out.
        date(&f, STAY.0, -60);
        e.note_save(
            &ctx(),
            NOTE,
            &note.replace("- Buy\n", "- Buy\n- Share\n"),
            None,
        )
        .unwrap();
        let before = f.read(NOTE);
        let again = e.decision_look_again(&ctx(), NOTE).await.unwrap();
        assert_eq!(again.added, 1);
        let note = f.read(NOTE);
        // The lines go and come back as one.
        let undone = e
            .history_undo_request(&ctx(), again.request.unwrap())
            .unwrap();
        assert_eq!(f.read(NOTE), before);
        e.history_undo_request(&ctx(), undone.request.0).unwrap();
        assert_eq!(f.read(NOTE), note);
        assert!(
            note.contains("- **Share**: Sharing keeps you as free. [[Renting keeps you free]]")
        );
        assert!(
            note.contains("- **Share**: Nothing in your notes."),
            "{note}"
        );
        assert!(!note.contains("You can follow work"), "{note}");
    }

    #[tokio::test]
    async fn decide_the_choice_and_how_it_turned_out_are_written_in_the_note() {
        let body = "---\ndecision: open\n---\n\n> Rent: or buy?\n\n## My choice\n\nOld words\n\n## Later\n\nKept.\n";
        let f = Fixture::new(&[
            ("Notes/Home.md", body),
            ("Notes/Plain.md", "x"),
            (
                "Notes/A.md",
                "---\ndecision: made\nlook_back: 2999-01-01\n---\n",
            ),
        ])
        .await;
        let e = &f.engine;
        let choose =
            |why: &str, day| e.decision_choose(&ctx(), "Notes/Home.md", " Rent ", why, day);
        assert_eq!(choose("", Some("soon")).unwrap_err().kind, "invalid");
        choose("Free.\n\nAnd cheap.", Some("2020-01-02")).unwrap();
        let note = f.read("Notes/Home.md");
        assert!(
            note.contains("decision: made\nlook_back: 2020-01-02\n"),
            "{note}"
        );
        assert!(
            note.contains("## My choice\n\nRent\n\nFree.\n\nAnd cheap.\n\n## Later\n\nKept.\n")
        );
        let found = e.decision("Notes/Home.md").unwrap();
        assert_eq!(
            (found.row.choice.as_str(), found.why.as_str()),
            ("Rent", "Free.\n\nAnd cheap.")
        );
        assert_eq!(found.row.question, "Rent: or buy?");
        let due: Vec<(String, bool)> = e
            .decisions()
            .unwrap()
            .into_iter()
            .map(|r| (r.path, r.due))
            .collect();
        assert_eq!(due.len(), 2);
        assert!(due.contains(&("Notes/Home.md".into(), true)));
        assert!(due.contains(&("Notes/A.md".into(), false)));

        // Each answer gives its request, which takes back that answer alone.
        let before = f.read("Notes/Home.md");
        let later = e
            .decision_later(&ctx(), "Notes/Home.md", "2099-01-31")
            .unwrap();
        let put_off = e.decision("Notes/Home.md").unwrap().row;
        assert_eq!(
            (put_off.look_back.as_deref(), put_off.due),
            (Some("2099-01-31"), false)
        );
        e.history_undo_request(&ctx(), later.unwrap()).unwrap();
        assert_eq!(f.read("Notes/Home.md"), before);
        let wrote = e
            .decision_turned_out(&ctx(), "Notes/Home.md", "Too soon")
            .unwrap();
        e.history_undo_request(&ctx(), wrote.unwrap()).unwrap();
        assert_eq!(f.read("Notes/Home.md"), before);

        e.decision_turned_out(&ctx(), "Notes/Home.md", "Good so far")
            .unwrap();
        let found = e.decision("Notes/Home.md").unwrap();
        assert_eq!(found.outcome, [format!("{}: Good so far", notes::today())]);
        assert!(!found.row.due && found.row.look_back.is_none());
        for (id, _, _) in f
            .requests()
            .into_iter()
            .filter(|r| !r.1.starts_with("Undo"))
        {
            e.history_undo_request(&ctx(), id).unwrap();
        }
        assert_eq!(f.read("Notes/Home.md"), body);
        assert_eq!(e.decision("Notes/Plain.md").unwrap_err().kind, "not_found");
    }
}
