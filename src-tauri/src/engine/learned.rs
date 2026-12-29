//! What was learned, Home, and the line added to today's journal entry.

use super::Engine;
use crate::changes::ChangeCtx;
use crate::commands::{Home, Learned, Waiting, WaitingFor};
use crate::error::{AppError, Result};
use crate::knowledge;
use crate::learned;
use crate::markdown;
use crate::notes;
use crate::requests::State;
use std::collections::HashSet;

/// How much of the account Home shows.
const HOME_LEARNED: usize = 8;
/// How many ideas Home offers to revisit.
const HOME_REVISIT: usize = 3;
/// The heading of a journal entry that lines are added under, when the entry has it.
const JOURNAL_HEADING: &str = "Notes";

/// The entry with `text` as its own paragraph: at the end of its `Notes` section, else at the end.
fn add_to_entry(content: &str, text: &str) -> String {
    let mut lines: Vec<&str> = content.lines().collect();
    let headings = markdown::parse(content).headings;
    let section = headings
        .iter()
        .position(|h| h.text.eq_ignore_ascii_case(JOURNAL_HEADING));
    let mut at = section
        .and_then(|i| {
            let level = headings[i].level;
            headings[i + 1..].iter().find(|h| h.level <= level)
        })
        .map_or(lines.len(), |next| next.line - 1);
    while at > 0 && lines[at - 1].trim().is_empty() {
        at -= 1;
    }
    let mut new: Vec<&str> = Vec::new();
    if at > 0 {
        new.push("");
    }
    new.extend(text.lines());
    if lines.get(at).is_some_and(|l| !l.trim().is_empty()) {
        new.push("");
    }
    lines.splice(at..at, new);
    let end = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut out = lines.join(end);
    out.push_str(end);
    out
}

impl Engine {
    /// What requests added, the latest first. With a `path`, those that created or changed that
    /// source and its ideas.
    pub fn learned(&self, path: Option<&str>, limit: usize) -> Result<Vec<Learned>> {
        let journals = self
            .inner
            .log
            .history()
            .ok_or_else(|| AppError::new("history", "No history is kept."))?;
        let journal = journals.vault()?;
        self.with_ws(|ws| {
            let about = path.map(|path| {
                let mut about: HashSet<String> = ws
                    .index
                    .source_ideas()
                    .remove(path)
                    .into_iter()
                    .flatten()
                    .collect();
                about.insert(path.to_string());
                about
            });
            learned::account(&journal, &ws.index, about.as_ref(), limit)
        })
    }

    /// The requests of this location that wait for the user, the latest first.
    fn waiting(&self) -> Result<Vec<Waiting>> {
        let location = self.with_ws(|ws| Ok(ws.vault.root().display().to_string()))?;
        let requests = self.request_store()?.list(&location, usize::MAX)?;
        Ok(requests
            .into_iter()
            .filter_map(|r| {
                let (what, review) = match r.state {
                    State::NeedsReview => (
                        WaitingFor::Review,
                        r.review_ref.as_deref().and_then(|id| id.parse().ok()),
                    ),
                    State::NeedsAnswer => (WaitingFor::Question, None),
                    _ => return None,
                };
                // A review is named by its source; a broken one falls back to what was asked.
                let source = match what {
                    WaitingFor::Review => self.waiting_review(r.id).ok().flatten(),
                    WaitingFor::Question => None,
                };
                let asked = r.user_words.trim().lines().next().unwrap_or_default();
                Some(Waiting {
                    request: r.id,
                    ideas: source.as_ref().map(|(_, ideas)| *ideas),
                    title: source.map_or_else(|| asked.to_string(), |(title, _)| title),
                    what,
                    review,
                })
            })
            .collect())
    }

    /// Everything Home shows, from the saved requests, the history and the notes.
    pub fn knowledge_home(&self) -> Result<Home> {
        let waiting = self.waiting()?;
        let learned = self.learned(None, HOME_LEARNED)?;
        self.with_ws(|ws| {
            let offered = self.offered(ws, HOME_REVISIT)?;
            Ok(Home {
                waiting,
                trying: offered.trying,
                ask: offered.ask,
                learned,
                revisit: offered.revisit,
                open_questions: knowledge::open_questions(&ws.index),
                counts: knowledge::counts(&ws.index),
            })
        })
    }

    /// Adds `text` to today's journal entry, creating the entry, and returns its path. Each call is
    /// its own entry in the history, so it can be undone alone.
    pub fn journal_add(&self, ctx: &ChangeCtx, text: &str) -> Result<String> {
        let text = text.trim_start_matches(['\r', '\n']).trim_end();
        if text.is_empty() {
            return Err(AppError::invalid("Type something to add to the journal."));
        }
        self.grouped(ctx, "Added to the journal", |ctx| {
            self.write(|ws| {
                let date = notes::today();
                let path = format!("Journal/{date}.md");
                let content = if ws.vault.exists(&path) {
                    ws.vault.read(&path)?
                } else {
                    notes::template("journal", &date)
                };
                ws.replace_file(ctx, &path, &add_to_entry(&content, text))?;
                ws.index.update_file(&ws.vault, &path)?;
                Ok(path)
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::model::{Reply, Scripted};
    use crate::changes::JournalLog;
    use crate::commands::Who;
    use crate::engine::{EventSink, HistoryQuery, ReviewView};
    use crate::knowledge::Kind;
    use crate::requests::NewRequest;
    use serde_json::{Value, json};
    use std::fs;
    use std::sync::Arc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    use tempfile::TempDir;

    struct Silent;

    impl EventSink for Silent {
        fn emit(&self, _name: &str, _payload: Value) {}
    }

    const SLEEP: &str = "Ideas/Sleep helps memory.md";
    const NEW_IDEA: &str = "Ideas/Testing yourself beats rereading.md";
    const SOURCE: &str = "Sources/Study.md";

    /// The Assistant's call, the extraction and the judgement of one added source: a new idea, one
    /// added to an existing idea, and a concept the two share.
    fn script() -> Vec<crate::error::Result<Reply>> {
        let idea = |title: &str| {
            json!({ "title": title, "explanation": "Memory is kept by using it.",
                    "examples": [], "actions": [], "quote": "", "tags": ["learning"],
                    "concepts": ["Consolidation"] })
        };
        let extraction = json!({
            "summary": "How to remember what you study.",
            "ideas": [idea("Naps aid recall"), idea("Testing yourself beats rereading")],
            "concepts": [{ "name": "Consolidation", "definition": "Memories settle." }]
        });
        let judgement = json!({ "ideas": [
            { "id": 1, "importance": "high", "rank": 2, "reason": "Extends it.",
              "place": "add_to", "note": "Ideas/Sleep helps memory", "links": [] },
            { "id": 2, "importance": "high", "rank": 1, "reason": "New evidence.",
              "place": "new", "note": null, "links": [
                { "note": "Sleep helps memory", "relation": "supports", "strength": "strong" } ] }
        ] });
        vec![
            Ok(Reply::Tools(
                vec![(
                    "add_source".into(),
                    json!({ "instruction": "Key insights", "file": "Study.md", "review": "auto" }),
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
        vault: TempDir,
        _config: TempDir,
    }

    impl Fixture {
        async fn new(notes: &[(&str, &str)], replies: Vec<crate::error::Result<Reply>>) -> Fixture {
            let vault = tempfile::tempdir().unwrap();
            let config = tempfile::tempdir().unwrap();
            for (path, content) in notes {
                let path = vault.path().join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, content).unwrap();
            }
            let log = Arc::new(JournalLog::new(config.path().to_path_buf()));
            let engine = Engine::new(config.path().into(), "test", Arc::new(Silent), log)
                .with_model(Arc::new(Scripted::with(replies)));
            engine
                .vault_open(&ChangeCtx::user("Open"), vault.path().to_str().unwrap())
                .await
                .unwrap();
            engine.start_requests();
            Fixture {
                engine,
                vault,
                _config: config,
            }
        }

        /// Submits the source and waits for its review.
        async fn reviewed(&self) -> ReviewView {
            let file = self
                .engine
                .attach_text("Study", "Naps help. Test.")
                .unwrap();
            let id = self
                .engine
                .request_submit(NewRequest {
                    text: "Add the key insights\nof this".into(),
                    files: vec![file],
                    ..NewRequest::default()
                })
                .unwrap()
                .id;
            for _ in 0..2000 {
                if self.engine.request_get(id).unwrap().state == State::NeedsReview {
                    return self.engine.review_get(id).unwrap();
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            panic!("no review");
        }

        fn read(&self, path: &str) -> String {
            fs::read_to_string(self.vault.path().join(path)).unwrap()
        }

        fn undo(&self, request: i64, path: &str, label: &str) {
            let change = self
                .engine
                .history_changes(&HistoryQuery {
                    request: Some(request),
                    ..Default::default()
                })
                .unwrap()
                .into_iter()
                .find(|r| r.target.id == path && r.label == label)
                .unwrap();
            self.engine
                .history_undo_change(&ChangeCtx::user("Undo"), change.id.0)
                .unwrap();
        }
    }

    fn numbers(l: &Learned) -> (usize, usize, usize, usize) {
        (l.new_ideas, l.added_to.len(), l.concepts, l.connections)
    }

    #[tokio::test]
    async fn learned_an_added_source_is_counted_and_follows_undo() {
        let f = Fixture::new(
            &[
                (SLEEP, "---\ntype: idea\n---\nSleep fixes memory.\n"),
                (
                    "Ideas/Other.md",
                    "---\ntype: idea\n---\nBread needs flour.\n",
                ),
            ],
            script(),
        )
        .await;
        let review = f.reviewed().await;

        let home = f.engine.knowledge_home().unwrap();
        assert!(home.learned.is_empty());
        let waiting = &home.waiting[0];
        assert_eq!(
            (
                waiting.what,
                waiting.review,
                waiting.title.as_str(),
                waiting.ideas
            ),
            (
                WaitingFor::Review,
                Some(review.id),
                review.review.title.as_str(),
                Some(review.review.ideas.len())
            )
        );

        let every = serde_json::from_value(json!({ "tick_all": true })).unwrap();
        f.engine.review_update(review.id, every).unwrap();
        f.engine.review_apply(review.id).unwrap();
        f.engine
            .agent_access_set(&ChangeCtx::user("Change settings"), false)
            .unwrap();
        let home = f.engine.knowledge_home().unwrap();
        assert!(home.waiting.is_empty());
        assert_eq!(home.counts[&Kind::Source], 1);
        assert_eq!(home.learned.len(), 1, "{:?}", home.learned);
        let learned = &home.learned[0];
        assert_eq!(learned.source.as_ref().unwrap().path, SOURCE);
        assert_eq!(learned.added_to[0].path, SLEEP);
        assert_eq!(learned.who, Who::Assistant);
        assert_eq!(learned.title, "Add the key insights");
        assert!(learned.when > 0);
        // Source and Concepts of each idea, and one Supports.
        assert_eq!(numbers(learned), (1, 1, 1, 5), "{}", f.read(SLEEP));
        let request = learned.request;

        let of_source = f.engine.learned(Some(SOURCE), 10).unwrap();
        assert_eq!(numbers(&of_source[0]), (1, 1, 1, 5));
        assert_eq!(f.engine.learned(Some(NEW_IDEA), 10).unwrap().len(), 1);
        assert!(
            f.engine
                .learned(Some("Ideas/Other.md"), 10)
                .unwrap()
                .is_empty()
        );
        assert!(f.engine.learned(None, 0).unwrap().is_empty());

        // Changing a line is not adding knowledge.
        f.engine
            .note_save(
                &ChangeCtx::user("Edit"),
                NEW_IDEA,
                &f.read(NEW_IDEA).replace("using it", "using it often"),
                None,
            )
            .unwrap();
        assert_eq!(f.engine.learned(None, 10).unwrap().len(), 1);

        f.undo(request, SLEEP, "Add to note");
        let after = f.engine.learned(None, 10).unwrap();
        assert_eq!(numbers(&after[0]), (1, 0, 1, 3), "{}", f.read(SLEEP));

        let outcome = f
            .engine
            .history_undo_request(&ChangeCtx::user("Undo"), request)
            .unwrap();
        // The new idea was edited since: it is a conflict, so it stays and is still counted.
        assert!(!outcome.conflicts.is_empty());
        let left = f.engine.learned(None, 10).unwrap();
        assert_eq!(left.len(), 1);
        assert!(left[0].source.is_none(), "{left:?}");
        assert_eq!(left[0].new_ideas, 1);
    }

    #[tokio::test]
    async fn learned_home_lists_what_to_revisit_and_the_open_questions() {
        let idea = "---\ntype: idea\ncreated: 1970-01-01\nimportance: high\n---\nx\n";
        let low = "---\ntype: idea\nimportance: low\n---\nx\n";
        let names = ["A", "B", "C", "D", "E", "F"];
        let mut notes: Vec<(String, &str)> = names
            .iter()
            .map(|n| (format!("Ideas/{n}.md"), idea))
            .collect();
        notes.push(("Ideas/Low.md".into(), low));
        notes.push((
            "Questions/Open.md".into(),
            "---\ntype: question\nanswered: false\n---\n",
        ));
        notes.push((
            "Questions/Done.md".into(),
            "---\ntype: question\nanswered: true\n---\n",
        ));
        let notes: Vec<(&str, &str)> = notes.iter().map(|(p, c)| (p.as_str(), *c)).collect();
        let f = Fixture::new(&notes, Vec::new()).await;
        // All unchanged for years, F the longest.
        for (age, name) in names.iter().enumerate() {
            let at: SystemTime = UNIX_EPOCH + Duration::from_secs(86_400 * (20 - age as u64));
            fs::File::options()
                .write(true)
                .open(f.vault.path().join(format!("Ideas/{name}.md")))
                .unwrap()
                .set_modified(at)
                .unwrap();
        }
        f.engine
            .vault_open(&ChangeCtx::user("Open"), f.vault.path().to_str().unwrap())
            .await
            .unwrap();
        let home = f.engine.knowledge_home().unwrap();
        let offered = || -> Vec<String> {
            let home = f.engine.knowledge_home().unwrap();
            home.revisit.into_iter().map(|r| r.idea.item.name).collect()
        };
        assert_eq!(offered(), ["F", "E", "D"]);
        assert_eq!(
            home.revisit[0].reason,
            "Marked high, not changed for over a year"
        );
        // Opening one, having seen one and declining one each bring another.
        f.engine.idea_opened("Ideas/F.md").unwrap();
        f.engine.revisit_answer("Ideas/E.md", None).unwrap();
        assert_eq!(offered(), ["D", "C", "B"]);
        f.engine
            .revisit_answer("Ideas/D.md", Some(knowledge::Why::Dormant))
            .unwrap();
        assert_eq!(offered(), ["C", "B", "A"]);
        let open: Vec<&str> = home
            .open_questions
            .iter()
            .map(|q| q.name.as_str())
            .collect();
        assert_eq!(open, ["Open"]);
        assert!(home.learned.is_empty() && home.waiting.is_empty());
    }

    #[tokio::test]
    async fn home_shows_what_is_tried_and_keeps_what_came_of_it_as_the_owners() {
        let note = "---\ntype: idea\n---\nx\n\n## Action steps\n\n- Read in bed (from the source) \
                    [[S (text)#^p1|passage]]\n- Later\n\n## Connections\n\n- Supports: [[B]] (weak)\n";
        let f = Fixture::new(&[("Ideas/A.md", note)], Vec::new()).await;
        let ctx = ChangeCtx::user("Change action step");
        assert!(f.engine.knowledge_home().unwrap().trying.is_empty());
        let step = &f.engine.entries(&Default::default()).unwrap()[0];
        let said = "When I go to bed, I will read";
        f.engine
            .step_set(
                &ctx,
                &step.path,
                step.line,
                &step.written,
                Some(crate::lines::StepState::Planned),
                Some(said),
            )
            .unwrap();
        let home = f.engine.knowledge_home().unwrap();
        assert_eq!(home.trying.len(), 1);
        let step = &home.trying[0];
        assert_eq!(step.text, said);
        assert!(home.ask.is_none(), "not on the day it was planned");

        let outcome = |written: &str| {
            f.engine.step_outcome(
                &ChangeCtx::user("Kept what came of a step"),
                &step.path,
                step.line,
                written,
                false,
                "Fell asleep",
            )
        };
        assert_eq!(outcome("- Other").unwrap_err().kind, "conflict");
        outcome(&step.written).unwrap();
        let after = f.read("Ideas/A.md");
        let day = notes::today();
        for part in [
            "- When I go to bed, I will read (done, from the source) [[S (text)#^p1|passage]]\n- Later\n",
            &format!(
                "## Evidence\n\n- My experience: It did not work: {said}. Fell asleep. ({day})\n\n## Connections"
            ),
        ] {
            assert!(after.contains(part), "{part} in {after}");
        }
        let home = f.engine.knowledge_home().unwrap();
        assert!(home.trying.is_empty() && home.ask.is_none());

        // One undo takes both back, and the step stays planned.
        let changes = f.engine.history_changes(&HistoryQuery::default()).unwrap();
        f.engine
            .history_undo_change(&ChangeCtx::user("Undo"), changes[0].id.0)
            .unwrap();
        assert!(!f.read("Ideas/A.md").contains("My experience"));
        assert_eq!(f.engine.knowledge_home().unwrap().trying.len(), 1);
    }

    #[tokio::test]
    async fn home_a_plan_is_drafted_by_the_model_and_checked() {
        let note = "---\ntype: idea\n---\nCues start habits.\n\n## Action steps\n\n- Meditate\n";
        let reply =
            |when: &str, then: &str| Ok(Reply::Structured(json!({ "when": when, "then": then })));
        let f = Fixture::new(
            &[("Ideas/A.md", note)],
            vec![
                reply("When I pour my  coffee,", "I will meditate for a minute."),
                reply("", "meditate"),
                Err(AppError::ai("No.")),
                Err(AppError::ai("No.")),
            ],
        )
        .await;
        let draft = async || f.engine.step_draft("Ideas/A.md", "Meditate").await.unwrap();
        let first = draft().await.unwrap();
        assert_eq!(
            (first.when.as_str(), first.then.as_str()),
            ("I pour my coffee", "meditate for a minute")
        );
        // Nothing usable and a failing model leave the form to the owner.
        assert_eq!(draft().await, None);
        assert_eq!(draft().await, None);
        assert_eq!(f.read("Ideas/A.md"), note);
    }

    #[tokio::test]
    async fn learned_each_journal_line_is_added_and_undone_alone() {
        let f = Fixture::new(&[], Vec::new()).await;
        let user = ChangeCtx::user("Added to the journal");
        assert!(f.engine.journal_add(&user, " \n ").is_err());
        let path = f.engine.journal_add(&user, "First thought\n").unwrap();
        let date = notes::today();
        assert_eq!(path, format!("Journal/{date}.md"));
        f.engine.journal_add(&user, "Second [[thought]]").unwrap();
        assert_eq!(
            f.read(&path),
            format!(
                "---\ntype: journal\ncreated: {date}\n---\n\n## Notes\n\nFirst thought\n\n\
                 Second [[thought]]\n\n\n## Read and watched\n\n"
            )
        );
        assert_eq!(f.engine.note_read(&path).unwrap().meta.kind, "journal");
        assert!(f.engine.learned(None, 10).unwrap().is_empty());

        let lines = f.engine.history_requests(10).unwrap();
        assert_eq!(lines.len(), 2, "{lines:?}");
        f.engine
            .history_undo_request(&ChangeCtx::user("Undo"), lines[0].id.0)
            .unwrap();
        assert!(f.read(&path).contains("First thought"));
        assert!(!f.read(&path).contains("Second"));
    }

    #[test]
    fn learned_a_line_goes_to_the_end_of_an_entry_without_the_heading() {
        assert_eq!(
            add_to_entry("---\r\ntype: journal\r\n---\r\nOld\r\n\r\n", "New"),
            "---\r\ntype: journal\r\n---\r\nOld\r\n\r\nNew\r\n\r\n"
        );
        assert_eq!(add_to_entry("", "New"), "New\n");
        assert_eq!(
            add_to_entry("## Notes\n### Morning\nx\n## Read", "New"),
            "## Notes\n### Morning\nx\n\nNew\n\n## Read\n"
        );
    }
}
