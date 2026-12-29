//! What a waiting review would do, shown before anything is saved: the note an idea is added to
//! with the new lines marked, and the passage of the source an idea rests on. The note is worked
//! out by the code that saves a review, run on a copy of the few notes it reads, so what is shown
//! is what saving writes. The second brain itself is only read.

use super::Engine;
use super::source::open_in;
use crate::ai::source::{self, Doc, Place, Review, ReviewIdea};
use crate::changes::{ChangeCtx, NoLog};
use crate::error::{AppError, Result};
use crate::index::NoteRec;
use crate::library;
use crate::markdown::{self, PropValue};
use crate::notes::{self, Workspace};
use crate::vault::{self, Vault};
use serde::Serialize;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;

/// The paragraphs shown before and after the one an idea rests on.
const AROUND: usize = 6;
/// The lines of the note's own beginning that say what it is about.
const OPENING: usize = 3;

/// What a note gains from one idea of a review.
#[derive(Debug, Serialize)]
pub struct Gain {
    pub note: String,
    pub parts: Vec<GainPart>,
    /// Topics it would be filed under as well.
    pub topics: Vec<String>,
    /// Its importance would become high.
    pub raised: bool,
}

/// Lines of the note that follow each other, all there already or all new.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct GainPart {
    pub added: bool,
    pub text: String,
    /// Text of the note was left out before this.
    pub gap: bool,
}

/// The place in the source an idea was taken from.
#[derive(Debug, Serialize)]
pub struct Passage {
    pub source: String,
    pub section: String,
    pub page: Option<u32>,
    /// Whether the idea's quote was found. If not, this is the start of the section it came from.
    pub found: bool,
    pub paragraphs: Vec<PassageText>,
}

#[derive(Debug, Serialize)]
pub struct PassageText {
    pub n: u32,
    pub text: String,
    /// The one the quote is in.
    pub here: bool,
}

/// A folder that goes when it is no longer needed.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn idea_of(review: &Review, id: u32) -> Result<&ReviewIdea> {
    review
        .ideas
        .iter()
        .find(|i| i.id == id)
        .ok_or_else(|| AppError::not_found("That idea is not in this review."))
}

/// The review with this idea alone. Others stay by name only where they share one of its concepts,
/// as a new concept is kept when two ideas name it.
fn only(review: &Review, id: u32) -> Result<Review> {
    let mut idea = idea_of(review, id)?.clone();
    idea.ticked = true;
    idea.same_as = None;
    let key = |name: &String| vault::sanitize_name(name).to_lowercase();
    let named: HashSet<String> = idea.concepts.iter().map(key).collect();
    let sharing = review
        .picked()
        .filter(|i| i.id != id && i.concepts.iter().any(|c| named.contains(&key(c))))
        .map(|other| ReviewIdea {
            place: Place::New,
            same_as: None,
            links: Vec::new(),
            examples: Vec::new(),
            actions: Vec::new(),
            evidence: Vec::new(),
            ..other.clone()
        });
    let mut one = review.clone();
    one.ideas = std::iter::once(idea).chain(sharing).collect();
    one.questions.clear();
    for section in &mut one.sections {
        section.summary.clear();
    }
    Ok(one)
}

/// The notes saving this review reads: those it names, those another name could mean, and the
/// source when the library holds it already.
fn needed(ws: &Workspace, review: &Review, docs: &[Doc]) -> HashSet<String> {
    let mut paths: HashSet<String> = docs.iter().filter_map(|d| d.note.clone()).collect();
    for idea in &review.ideas {
        if let Place::AddTo { note } | Place::Covered { note } = &idea.place {
            paths.insert(note.clone());
        }
        paths.extend(idea.links.iter().map(|l| l.note.clone()));
        let named = idea.concepts.iter().map(|c| vault::sanitize_name(c));
        paths.extend(named.filter_map(|name| ws.index.resolve(&name, "Concepts/x.md")));
    }
    for doc in docs.iter().filter(|d| d.note.is_none()) {
        let (whole, plain) = (
            doc.fingerprint(),
            library::hash(&doc.layout().body(|_| true)),
        );
        let says = |r: &NoteRec, key: &str, value: &str| matches!(r.prop(key), Some(PropValue::Text(held)) if held == value);
        for held in ws.index.records().filter(|r| r.is_library()) {
            if says(held, "whole", &whole) || says(held, "sha256", &plain) {
                paths.insert(held.path.clone());
                paths.extend(ws.index.linked_by(held, "source").map(|s| s.path.clone()));
            }
        }
    }
    let titles = review.sources.iter().map(|s| s.title.as_str());
    let names: HashSet<String> = titles
        .chain([review.title.as_str()])
        .map(|title| vault::sanitize_name(title).to_lowercase())
        .chain(paths.iter().map(|p| vault::stem_of(p).to_lowercase()))
        .collect();
    let alike = ws
        .index
        .records()
        .filter(|r| names.contains(&r.stem.to_lowercase()));
    paths.extend(alike.map(|r| r.path.clone()));
    paths.retain(|path| ws.index.get(path).is_some());
    paths
}

/// A note after a change that only adds lines, cut to what is new, the headings it stands under,
/// the lines beside it and how the note begins.
fn parts(before: &str, after: &str) -> Vec<GainPart> {
    let old: Vec<&str> = before.lines().filter(|l| !l.trim().is_empty()).collect();
    let new: Vec<&str> = after.lines().collect();
    let full: Vec<usize> = (0..new.len())
        .filter(|&i| !new[i].trim().is_empty())
        .collect();
    let mut next = 0;
    let mut added = vec![false; full.len()];
    for (at, &i) in full.iter().enumerate() {
        if old.get(next) == Some(&new[i]) {
            next += 1;
        } else {
            added[at] = true;
        }
    }
    let mut shown = vec![false; full.len()];
    let mut heading = None;
    for at in 0..full.len() {
        if new[full[at]].starts_with('#') {
            heading = Some(at);
        }
        if at < OPENING {
            shown[at] = true;
        }
        if added[at] {
            for near in [heading, Some(at), at.checked_sub(1), Some(at + 1)] {
                if let Some(near) = near.filter(|&n| n < full.len()) {
                    shown[near] = true;
                }
            }
        }
    }
    let mut out: Vec<GainPart> = Vec::new();
    let mut last: Option<usize> = None;
    for at in (0..full.len()).filter(|&at| shown[at]) {
        let gap = last.map_or(at > 0, |l| l + 1 != at);
        match out.last_mut().filter(|p| !gap && p.added == added[at]) {
            Some(part) => {
                // The blank lines between stay, as they part paragraphs.
                let from = last.map_or(full[at], |l| full[l] + 1);
                for line in &new[from..=full[at]] {
                    part.text.push('\n');
                    part.text.push_str(line);
                }
            }
            None => out.push(GainPart {
                added: added[at],
                text: new[full[at]].to_string(),
                gap,
            }),
        }
        last = Some(at);
    }
    out
}

fn important(ws: &Workspace, path: &str) -> bool {
    ws.index.get(path).is_some_and(|r| {
        matches!(r.prop("importance"), Some(PropValue::Text(s)) if s.eq_ignore_ascii_case("high"))
    })
}

fn tags_of(ws: &Workspace, path: &str) -> Vec<String> {
    ws.index.get(path).map_or(Vec::new(), |r| r.tags.clone())
}

impl Engine {
    /// What the note an idea is added to would gain. Nothing is written to the second brain.
    pub fn review_gain(&self, id: i64, idea: u32) -> Result<Gain> {
        let (brain, mut docs, review) = self.review_texts(id)?;
        let review = only(&review, idea)?;
        let note = match &idea_of(&review, idea)?.place {
            Place::AddTo { note } | Place::Covered { note } => note.clone(),
            Place::New => return Err(AppError::invalid("This idea becomes a note of its own.")),
        };
        // They do not show in a note's text.
        for doc in &mut docs {
            doc.pictures.clear();
        }
        let folder = self.inner.config_dir.join("previews").join(format!(
            "{}-{}",
            std::process::id(),
            self.next_id("gain")
        ));
        std::fs::create_dir_all(&folder)?;
        let folder = Scratch(folder);
        let copy = Vault::open(&folder.0)?;
        // The lock is held only while the notes are copied.
        let mut trial = self.with_ws(|ws| {
            open_in(ws, &brain)?;
            if ws.index.get(&note).is_none() {
                return Err(AppError::not_found(format!("{note} is no longer there.")));
            }
            for path in needed(ws, &review, &docs) {
                copy.create_new(&path, &ws.vault.read(&path)?)?;
            }
            let index = ws.index.rebuilt(&copy)?;
            let mut trial = Workspace::open(copy, Arc::new(NoLog::default()))?;
            trial.index = index;
            Ok(trial)
        })?;
        let before = trial.vault.read(&note)?;
        let (tags, high) = (tags_of(&trial, &note), important(&trial, &note));
        let ctx = ChangeCtx::user("Preview");
        source::apply(&mut trial, &ctx, &review, &docs, &notes::today(), &|| None)?;
        let after = trial.vault.read(&note)?;
        let mut topics = tags_of(&trial, &note);
        topics.retain(|t| !tags.contains(t));
        Ok(Gain {
            parts: parts(markdown::body(&before), markdown::body(&after)),
            topics,
            raised: !high && important(&trial, &note),
            note,
        })
    }

    /// The text around the words an idea rests on, before the source is in the library.
    pub fn review_passage(&self, id: i64, idea: u32) -> Result<Passage> {
        let (_, docs, review) = self.review_texts(id)?;
        let idea = idea_of(&review, idea)?;
        let doc = docs
            .get(idea.source)
            .ok_or_else(|| AppError::not_found("The text of this source is no longer there."))?;
        let layout = doc.layout();
        let here = idea.passage.and_then(|n| layout.block(n));
        let section = here.map_or_else(
            || {
                doc.sections
                    .iter()
                    .position(|(title, _)| *title == idea.section)
                    .unwrap_or(0)
            },
            |b| b.section,
        );
        let blocks: Vec<_> = layout.blocks().filter(|b| b.section == section).collect();
        let at = here.and_then(|h| blocks.iter().position(|b| b.n == h.n));
        let from = at.unwrap_or(0).saturating_sub(AROUND);
        let to = (at.unwrap_or(AROUND) + AROUND + 1).min(blocks.len());
        Ok(Passage {
            source: doc.title.clone(),
            section: doc
                .sections
                .get(section)
                .map_or(String::new(), |(title, _)| title.clone()),
            page: here.or(blocks.first().copied()).and_then(|b| b.page),
            found: here.is_some(),
            paragraphs: blocks[from..to]
                .iter()
                .map(|b| PassageText {
                    n: b.n,
                    text: b.text.clone(),
                    here: here.is_some_and(|h| h.n == b.n),
                })
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::model::{Reply, Scripted};
    use crate::changes::JournalLog;
    use crate::engine::{EventSink, ReviewPatch};
    use crate::requests::{NewRequest, State};
    use serde_json::{Value, json};
    use std::fs;
    use std::time::Duration;
    use tempfile::TempDir;

    struct Silent;

    impl EventSink for Silent {
        fn emit(&self, _name: &str, _payload: Value) {}
    }

    const REST: &str = "Ideas/Rest.md";
    const HELD: &str = "---\ntype: idea\n---\nRest helps memory.\n\n## Connections\n\n- Supports: [[Work]] (weak)\n";
    const TEXT: &str = "A first paragraph.\n\nShort naps help memory a lot.\n\nA last paragraph.";

    struct Fixture {
        engine: Engine,
        brain: TempDir,
        config: TempDir,
        review: i64,
    }

    /// A review of two ideas that share a new concept: one added to a note, one new.
    async fn waiting() -> Fixture {
        let (brain, config) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        fs::create_dir_all(brain.path().join("Ideas")).unwrap();
        fs::write(brain.path().join(REST), HELD).unwrap();
        fs::write(
            brain.path().join("Ideas/Work.md"),
            "---\ntype: idea\n---\nWork.\n",
        )
        .unwrap();
        let idea = |title: &str, quote: &str| {
            json!({ "title": title, "explanation": "A nap of ten minutes is enough.",
                    "examples": ["A pilot."], "actions": [], "quote": quote,
                    "paragraph": 2, "tags": ["sleep"], "concepts": ["Consolidation"] })
        };
        let judged = |id: u32, place: &str, note: Value| {
            json!({ "id": id, "importance": "high", "rank": id, "reason": "r", "place": place,
                    "note": note, "links": [] })
        };
        let replies = vec![
            Ok(Reply::Tools(
                vec![(
                    "add_source".into(),
                    json!({ "instruction": "x", "file": "Study.md" }),
                )],
                String::new(),
            )),
            Ok(Reply::Structured(json!({
                "summary": "Naps.",
                "ideas": [idea("Naps", "Short naps help memory a lot"), idea("Pauses", "Nowhere in the text at all")],
                "concepts": []
            }))),
            Ok(Reply::Structured(json!({ "ideas": [], "same": [] }))),
            Ok(Reply::Structured(json!({ "ideas": [
                judged(1, "add_to", json!("Rest")), judged(2, "new", Value::Null)
            ] }))),
        ];
        let log = Arc::new(JournalLog::new(config.path().to_path_buf()));
        let engine = Engine::new(config.path().into(), "test", Arc::new(Silent), log)
            .with_model(Arc::new(Scripted::with(replies)));
        engine
            .vault_open(&ChangeCtx::user("Open"), brain.path().to_str().unwrap())
            .await
            .unwrap();
        engine.start_requests();
        let file = engine.attach_text("Study", TEXT).unwrap();
        let review = engine
            .request_submit(NewRequest {
                text: "Add the key insights".into(),
                files: vec![file],
                ..NewRequest::default()
            })
            .unwrap()
            .id;
        for _ in 0..2000 {
            if engine.request_get(review).unwrap().state == State::NeedsReview {
                return Fixture {
                    engine,
                    brain,
                    config,
                    review,
                };
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("{:?}", engine.request_get(review).unwrap());
    }

    impl Fixture {
        fn read(&self, path: &str) -> String {
            fs::read_to_string(self.brain.path().join(path)).unwrap()
        }

        fn idea(&self, title: &str) -> u32 {
            let review = self.engine.review_get(self.review).unwrap().review;
            review.ideas.iter().find(|i| i.title == title).unwrap().id
        }

        fn words(&self, idea: u32, words: &str) {
            let patch = json!({ "ideas": [{ "id": idea, "words": words, "ticked": true }] });
            let patch: ReviewPatch = serde_json::from_value(patch).unwrap();
            self.engine.review_update(self.review, patch).unwrap();
        }
    }

    #[tokio::test]
    async fn review_preview_is_what_saving_writes_and_writes_nothing_itself() {
        let f = waiting().await;
        let (naps, pauses) = (f.idea("Naps"), f.idea("Pauses"));
        f.words(naps, " Nap  when tired. ");
        f.words(pauses, "# Stop now");
        let history = f.engine.history_requests(10).unwrap().len();

        let gain = f.engine.review_gain(f.review, naps).unwrap();
        assert_eq!(gain.note, REST);
        assert_eq!(gain.topics, ["sleep"]);
        assert!(gain.raised);
        let added: Vec<&str> = gain
            .parts
            .iter()
            .filter(|p| p.added)
            .flat_map(|p| p.text.lines())
            .filter(|l| !l.is_empty())
            .collect();
        assert!(
            added.contains(&"## In my words") && added.contains(&"Nap when tired."),
            "{added:?}"
        );
        assert!(
            added.contains(&"- Concepts: [[Consolidation]]"),
            "{added:?}"
        );
        assert!(!added.contains(&"Rest helps memory."), "{added:?}");

        assert_eq!(f.read(REST), HELD);
        assert!(!f.brain.path().join("Sources").exists());
        assert_eq!(f.engine.history_requests(10).unwrap().len(), history);
        let left = fs::read_dir(f.config.path().join("previews")).unwrap();
        assert_eq!(left.count(), 0);
        assert!(f.engine.review_gain(f.review, pauses).is_err());

        f.engine.review_apply(f.review).unwrap();
        let saved = f.read(REST);
        let new: Vec<&str> = parts(markdown::body(HELD), markdown::body(&saved))
            .iter()
            .filter(|p| p.added)
            .flat_map(|p| p.text.lines().collect::<Vec<_>>())
            .filter(|l| !l.is_empty())
            .map(|l| saved.lines().find(|s| *s == l).unwrap())
            .collect();
        assert_eq!(new, added);
        let pauses = f.read("Ideas/Pauses.md");
        assert!(
            pauses.contains("\n## In my words\n\n\\# Stop now\n\n## Examples\n"),
            "{pauses}"
        );
        assert!(f.engine.review_gain(f.review, naps).is_err());
    }

    #[tokio::test]
    async fn review_passage_is_read_from_the_waiting_source() {
        let f = waiting().await;
        let passage = f.engine.review_passage(f.review, f.idea("Naps")).unwrap();
        assert!(passage.found);
        let here: Vec<&str> = passage
            .paragraphs
            .iter()
            .filter(|p| p.here)
            .map(|p| p.text.as_str())
            .collect();
        assert_eq!(here, ["Short naps help memory a lot."]);
        assert_eq!(passage.paragraphs.len(), 3);
        let passage = f.engine.review_passage(f.review, f.idea("Pauses")).unwrap();
        assert!(!passage.found && passage.paragraphs.iter().all(|p| !p.here));
        assert_eq!(passage.paragraphs.len(), 3);
    }

    fn part(added: bool, text: &str, gap: bool) -> GainPart {
        GainPart {
            added,
            text: text.into(),
            gap,
        }
    }

    #[test]
    fn review_preview_shows_new_lines_in_their_place_and_cuts_the_rest() {
        let before =
            "Claim.\n\nMore.\n\nA.\n\nB.\n\nC.\n\nD.\n\n## Connections\n\n- Source: [[Old]]\n";
        let after = "Claim.\n\nMore.\n\nA.\n\nB.\n\nC.\n\nD.\n\n## In my words\n\nMine.\n\n## Connections\n\n- Source: [[Old]]\n- Source: [[New]]\n";
        assert_eq!(
            parts(before, after),
            [
                part(false, "Claim.\n\nMore.\n\nA.", false),
                part(false, "D.", true),
                part(true, "## In my words\n\nMine.", false),
                part(false, "## Connections\n\n- Source: [[Old]]", false),
                part(true, "- Source: [[New]]", false),
            ]
        );
    }

    #[test]
    fn review_preview_of_no_change_marks_nothing() {
        assert_eq!(parts("A.\n", "A.\n"), [part(false, "A.", false)]);
    }
}
