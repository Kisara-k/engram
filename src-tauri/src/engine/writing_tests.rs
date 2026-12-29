//! R52 and AC60: the writing guidelines reach every prompt whose answer the reader reads.

use super::{Engine, EventSink, SettingsPatch};
use crate::ai::model::{Reply, Scripted};
use crate::ai::writing::{DEFAULT_STYLE, MAX_STYLE};
use crate::changes::{ChangeCtx, JournalLog};
use crate::requests::{NewRequest, Options, State};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use tempfile::TempDir;

struct Quiet;

impl EventSink for Quiet {
    fn emit(&self, _name: &str, _payload: Value) {}
}

const MARK: &str = "Writing style.";

async fn open(model: Arc<Scripted>) -> (Engine, [TempDir; 2]) {
    let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let vault = dirs[1].path();
    std::fs::create_dir_all(vault.join("Ideas")).unwrap();
    for (name, text) in [
        ("Habits need a cue", "A cue starts a habit."),
        ("Cues start habits", "A habit begins at a cue."),
    ] {
        std::fs::write(
            vault.join(format!("Ideas/{name}.md")),
            format!("---\ntype: idea\n---\n{text}\n"),
        )
        .unwrap();
    }
    std::fs::write(vault.join("Notes.md"), "Habits need a cue and a reward.").unwrap();
    let log = Arc::new(JournalLog::new(dirs[0].path().into()));
    let engine = Engine::new(dirs[0].path().into(), "test", Arc::new(Quiet), log).with_model(model);
    engine
        .vault_open(&ChangeCtx::user("Open"), vault.to_str().unwrap())
        .await
        .unwrap();
    engine.start_requests();
    (engine, dirs)
}

fn set(engine: &Engine, style: &str) -> crate::error::Result<()> {
    let patch = SettingsPatch {
        writing_style: Some(style.into()),
        ..SettingsPatch::default()
    };
    engine
        .settings_set(&ChangeCtx::user("Change settings"), patch)
        .map(drop)
}

async fn run(engine: &Engine, new: NewRequest) {
    let id = engine.request_submit(new).unwrap().id;
    for _ in 0..2000 {
        let state = engine.request_get(id).unwrap().state;
        if !matches!(state, State::Waiting | State::Running) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("request {id} did not settle");
}

fn said(text: &str) -> crate::error::Result<Reply> {
    Ok(Reply::Text(text.into()))
}

fn form(value: Value) -> crate::error::Result<Reply> {
    Ok(Reply::Structured(value))
}

/// The system text of the last request whose system text starts so.
fn system(model: &Scripted, start: &str) -> String {
    let requests = model.requests.lock().unwrap();
    let found = requests.iter().rev().find(|r| r.system.starts_with(start));
    found
        .unwrap_or_else(|| panic!("no request: {start}"))
        .system
        .clone()
}

/// One call of everything that asks a model, and whether each got the guidelines.
async fn every_prompt(style: Option<&str>) {
    let idea = |title: &str| json!({ "title": title, "explanation": "A cue comes first." });
    let model = Arc::new(Scripted::with(vec![
        // The note read as a source: extraction, the look through all ideas, the comparison.
        form(
            json!({ "summary": "About cues.", "ideas": [idea("Cues come first"), idea("Rewards close a habit")], "concepts": [] }),
        ),
        form(json!({ "ideas": [], "same": [] })),
        form(json!({ "ideas": [] })),
        // The Assistant, connections, a briefing, upkeep.
        said("Done."),
        said("{\"connections\": []}"),
        form(json!({ "ideas": [], "phrases": [] })),
        form(json!({ "ideas": [], "topics": [] })),
    ]));
    let (engine, _dirs) = open(model.clone()).await;
    if let Some(style) = style {
        set(&engine, style).unwrap();
    }
    let read = NewRequest {
        text: "Key ideas".into(),
        options: Options {
            note: Some("Notes.md".into()),
            ..Options::default()
        },
        ..NewRequest::default()
    };
    run(&engine, read).await;
    let asked = NewRequest {
        text: "Tidy up".into(),
        ..NewRequest::default()
    };
    run(&engine, asked).await;
    engine.suggest_connections("Notes.md").await.unwrap();
    engine
        .briefing_question("What starts a habit?")
        .await
        .unwrap();
    engine.upkeep_propose().await.unwrap();

    let expected = style.unwrap_or(DEFAULT_STYLE);
    let written = [
        "You turn a passage",
        "You compare new ideas",
        "You are the Assistant",
        "You find real connections",
        "You tidy a reader's",
    ];
    for start in written {
        let system = system(&model, start);
        match expected.is_empty() {
            true => assert!(!system.contains(MARK), "{start}"),
            false => assert!(
                system.contains(MARK) && system.ends_with(expected),
                "{start}"
            ),
        }
    }
    // These two answer with names, numbers and search words only.
    for start in [
        "You find which of the reader's ideas each",
        "You find which of the reader's ideas bear",
    ] {
        assert!(!system(&model, start).contains(MARK), "{start}");
    }
}

#[tokio::test]
async fn writing_guidelines_reach_every_prompt_the_reader_reads() {
    every_prompt(None).await;
}

#[tokio::test]
async fn writing_empty_guidelines_add_nothing() {
    every_prompt(Some("")).await;
}

#[tokio::test]
async fn writing_changed_guidelines_are_used_at_once() {
    every_prompt(Some("Write like a ship's log.")).await;
}

#[tokio::test]
async fn writing_the_assistant_changes_the_guidelines_and_it_is_undone() {
    let model = Arc::new(Scripted::with(vec![
        Ok(Reply::Tools(
            vec![(
                "set_setting".into(),
                json!({ "patch": { "writing_style": "Use short words." } }),
            )],
            "Changed.".into(),
        )),
        said("A cue."),
    ]));
    let (engine, _dirs) = open(model.clone()).await;
    let asked = NewRequest {
        text: "Write with short words from now on".into(),
        ..NewRequest::default()
    };
    run(&engine, asked).await;
    assert_eq!(engine.writing_style(), "Use short words.");
    let next = NewRequest {
        text: "What starts a habit?".into(),
        ..NewRequest::default()
    };
    run(&engine, next).await;
    let last = model
        .requests
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .system
        .clone();
    assert!(last.ends_with("\n\nUse short words."), "{last}");
    let changed = engine.history_requests(10).unwrap();
    engine
        .history_undo_request(&ChangeCtx::user("Undo"), changed[0].id.0)
        .unwrap();
    assert_eq!(engine.writing_style(), DEFAULT_STYLE);
}

#[tokio::test]
async fn writing_guidelines_are_restored_cleared_and_bounded() {
    let (engine, dirs) = open(Arc::new(Scripted::default())).await;
    let held = || engine.settings().unwrap().writing_style;
    assert_eq!(held(), None);
    set(&engine, "  Be plain.  ").unwrap();
    assert_eq!(held().as_deref(), Some("Be plain."));
    set(&engine, "").unwrap();
    assert_eq!(held().as_deref(), Some(""));
    assert_eq!(engine.writing_style(), "");
    set(&engine, "Default").unwrap();
    assert_eq!(held(), None);
    // The built-in text given as it is stays the built-in one.
    set(&engine, DEFAULT_STYLE).unwrap();
    assert_eq!(held(), None);
    assert!(set(&engine, &"a".repeat(MAX_STYLE + 1)).is_err());
    assert_eq!(held(), None);
    let info = serde_json::to_value(engine.app_info().unwrap()).unwrap();
    assert_eq!(info["writing_style"], json!(DEFAULT_STYLE));
    assert_eq!(info["settings"]["writing_style"], Value::Null);
    // A settings file of an earlier version has the built-in ones.
    std::fs::write(dirs[0].path().join("settings.json"), "{}").unwrap();
    let old = crate::settings::Settings::load(dirs[0].path()).unwrap();
    assert_eq!(old.style(), DEFAULT_STYLE);
}
