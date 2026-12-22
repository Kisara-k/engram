//! The engine without Tauri: what each write records, that it records before writing, and what it
//! tells listeners.

use super::*;
use crate::ai::ingest::{Idea, Proposal, SectionResult};
use crate::ai::readers::Section;
use crate::changes::{Change, ChangeCtx, Origin};
use serde_json::json;
use std::fs;
use std::path::Path;

#[derive(Default)]
struct Sink(Mutex<Vec<(String, Value)>>);

impl EventSink for Sink {
    fn emit(&self, name: &str, payload: Value) {
        self.0.lock().unwrap().push((name.to_string(), payload));
    }
}

impl Sink {
    /// The events for the engine's own writes since the last call; the watcher's are left out.
    fn take(&self) -> Vec<(String, Value)> {
        std::mem::take(&mut *self.0.lock().unwrap())
            .into_iter()
            .filter(|(_, payload)| payload["source"] != "disk")
            .collect()
    }
}

#[derive(Debug, PartialEq)]
enum Entry {
    Change(Change),
    Move(String, String, String),
}

/// Keeps what it is told and checks, while being told, that the disk still holds the old state.
struct Recorder {
    vault: PathBuf,
    config: PathBuf,
    entries: Mutex<Vec<(i64, Entry)>>,
    retracted: Mutex<Vec<i64>>,
}

impl Recorder {
    fn push(&self, entry: Entry) -> Result<i64> {
        let mut entries = self.entries.lock().unwrap();
        let id = entries.len() as i64 + 1;
        entries.push((id, entry));
        Ok(id)
    }

    fn all(&self) -> Vec<(i64, Entry)> {
        std::mem::take(&mut *self.entries.lock().unwrap())
    }

    /// The records since the last call, none of which may have been retracted.
    fn take(&self) -> Vec<Entry> {
        let retracted = self.retracted.lock().unwrap().clone();
        self.all()
            .into_iter()
            .inspect(|(id, entry)| assert!(!retracted.contains(id), "retracted: {entry:?}"))
            .map(|(_, entry)| entry)
            .collect()
    }
}

impl ChangeLog for Recorder {
    fn record(&self, _ctx: &ChangeCtx, change: &Change) -> Result<i64> {
        let path = self.vault.join(&change.id);
        let on_disk = match change.kind.as_str() {
            "note" => fs::read_to_string(&path).ok(),
            "folder" => path.is_dir().then(String::new),
            _ => fs::read_to_string(self.config.join("settings.json"))
                .ok()
                .map(|text| serde_json::from_str::<Value>(&text).unwrap()[&change.id].to_string())
                .or_else(|| change.before.clone()),
        };
        assert_eq!(on_disk, change.before, "recorded too late: {}", change.id);
        self.push(Entry::Change(change.clone()))
    }

    fn retract(&self, id: i64) {
        self.retracted.lock().unwrap().push(id);
    }

    fn record_move(&self, _ctx: &ChangeCtx, kind: &str, from: &str, to: &str) -> Result<i64> {
        assert!(self.vault.join(from).exists(), "recorded too late: {from}");
        assert!(!self.vault.join(to).exists(), "recorded too late: {to}");
        self.push(Entry::Move(kind.into(), from.into(), to.into()))
    }
}

struct Fixture {
    engine: Engine,
    events: Arc<Sink>,
    log: Arc<Recorder>,
    vault: tempfile::TempDir,
    _config: tempfile::TempDir,
}

impl Fixture {
    async fn new(notes: &[(&str, &str)]) -> Fixture {
        let vault = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        for (path, content) in notes {
            let path = vault.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        let events = Arc::new(Sink::default());
        let log = Arc::new(Recorder {
            vault: vault.path().to_path_buf(),
            config: config.path().to_path_buf(),
            entries: Mutex::default(),
            retracted: Mutex::default(),
        });
        let engine = Engine::new(
            config.path().to_path_buf(),
            "engram-engine-test",
            events.clone(),
            log.clone(),
        );
        engine
            .vault_open(&ctx(), vault.path().to_str().unwrap())
            .await
            .unwrap();
        Fixture {
            engine,
            events,
            log,
            vault,
            _config: config,
        }
    }

    fn read(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.vault.path().join(path)).ok()
    }

    fn root(&self) -> &Path {
        self.vault.path()
    }

    /// A finished ingestion job, as extraction would leave it.
    fn finished_job(&self, sections_text: Vec<Section>) {
        self.engine.inner.jobs.lock().unwrap().insert(
            "job".into(),
            ingest::Job {
                title: "S".into(),
                author: None,
                kind: "text".into(),
                status: "done",
                total: 1,
                sections: Vec::new(),
                sections_text,
                cancel: CancellationToken::new(),
            },
        );
    }
}

fn ctx() -> ChangeCtx {
    ChangeCtx::user("test")
}

fn assistant() -> ChangeCtx {
    ChangeCtx {
        origin: Origin::AppAi,
        ..ctx()
    }
}

fn change(kind: &str, id: &str, before: Option<&str>, after: Option<&str>) -> Entry {
    Entry::Change(Change {
        kind: kind.into(),
        id: id.into(),
        before: before.map(Into::into),
        after: after.map(Into::into),
    })
}

fn note(id: &str, before: Option<&str>, after: Option<&str>) -> Entry {
    change("note", id, before, after)
}

fn moved(kind: &str, from: &str, to: &str) -> Entry {
    Entry::Move(kind.into(), from.into(), to.into())
}

fn vault_changed(paths: &[&str], full: bool) -> Vec<(String, Value)> {
    vec![(
        "vault-changed".into(),
        json!({ "paths": paths, "full": full, "source": "app" }),
    )]
}

fn proposal() -> Proposal {
    Proposal {
        title: "S".into(),
        author: None,
        kind: "text".into(),
        sections: vec![SectionResult {
            title: "One".into(),
            summary: "Sum.".into(),
            ideas: vec![Idea {
                title: "Depth pays".into(),
                body: "Body.".into(),
                quote: None,
                tags: Vec::new(),
                concepts: vec!["Cal Newport".into(), "Focus".into()],
                related: Vec::new(),
                accepted: true,
            }],
            concepts: Vec::new(),
            error: None,
        }],
    }
}

fn section() -> Vec<Section> {
    vec![Section {
        title: "One".into(),
        text: "Original.".into(),
    }]
}

#[tokio::test]
async fn engine_records_notes_and_tells_listeners() {
    let f = Fixture::new(&[("A.md", "[[B]]"), ("Ideas/B.md", "b")]).await;
    // Opening a vault changes the settings.
    assert_eq!(f.log.take().len(), 2);
    f.events.take();
    let engine = &f.engine;

    engine
        .note_create(&ctx(), "Ideas", "New", None, Some("x".into()))
        .unwrap();
    assert_eq!(f.log.take(), vec![note("Ideas/New.md", None, Some("x"))]);
    assert_eq!(f.events.take(), vault_changed(&["Ideas/New.md"], false));

    engine
        .note_save(&assistant(), "Ideas/New.md", "y", None)
        .unwrap();
    assert_eq!(
        f.log.take(),
        vec![note("Ideas/New.md", Some("x"), Some("y"))]
    );
    assert_eq!(f.events.take(), vault_changed(&["Ideas/New.md"], false));

    // The user's own save does not name the note: the open editor already holds that text.
    let doc = engine.note_read("Ideas/New.md").unwrap();
    engine
        .note_save(&ctx(), "Ideas/New.md", "y2", Some(&doc.hash))
        .unwrap();
    assert_eq!(
        f.log.take(),
        vec![note("Ideas/New.md", Some("y"), Some("y2"))]
    );
    assert_eq!(f.events.take(), vault_changed(&[], false));

    engine.note_append(&ctx(), "Ideas/New.md", "z").unwrap();
    assert_eq!(
        f.log.take(),
        vec![note("Ideas/New.md", Some("y2"), Some("y2\nz"))]
    );
    assert_eq!(f.events.take(), vault_changed(&["Ideas/New.md"], false));

    engine
        .note_rename(&ctx(), "Ideas/B.md", "Ideas/C.md")
        .unwrap();
    assert_eq!(
        f.log.take(),
        vec![
            moved("note", "Ideas/B.md", "Ideas/C.md"),
            note("A.md", Some("[[B]]"), Some("[[C]]")),
        ]
    );
    assert_eq!(
        f.events.take(),
        vault_changed(&["A.md", "Ideas/B.md", "Ideas/C.md"], false)
    );

    engine.note_delete(&ctx(), "Ideas/C.md").unwrap();
    assert_eq!(f.log.take(), vec![note("Ideas/C.md", Some("b"), None)]);
    assert_eq!(f.events.take(), vault_changed(&["Ideas/C.md"], false));

    let daily = engine.daily_note(&ctx()).unwrap();
    let written = f.read(&daily).unwrap();
    assert_eq!(f.log.take(), vec![note(&daily, None, Some(&written))]);
    assert_eq!(f.events.take(), vault_changed(&[&daily], false));
}

#[tokio::test]
async fn engine_records_folders_and_settings() {
    let f = Fixture::new(&[]).await;
    f.log.take();
    f.events.take();
    let engine = &f.engine;

    engine.folder_create(&ctx(), "Box").unwrap();
    assert_eq!(f.log.take(), vec![change("folder", "Box", None, Some(""))]);
    assert_eq!(f.events.take(), vault_changed(&[], true));
    // Creating a folder that exists changes nothing.
    engine.folder_create(&ctx(), "Box").unwrap();
    assert!(f.log.take().is_empty() && f.events.take().is_empty());

    engine.folder_rename(&ctx(), "Box", "Crate").unwrap();
    assert_eq!(f.log.take(), vec![moved("folder", "Box", "Crate")]);
    assert_eq!(f.events.take(), vault_changed(&[], true));

    engine.folder_delete(&ctx(), "Crate").unwrap();
    assert_eq!(
        f.log.take(),
        vec![change("folder", "Crate", Some(""), None)]
    );
    assert_eq!(f.events.take(), vault_changed(&[], true));
    assert!(!f.root().join("Crate").exists());

    let patch = || SettingsPatch {
        vault_parent: Some("D:\\K".into()),
        ..Default::default()
    };
    engine.settings_set(&ctx(), patch()).unwrap();
    assert_eq!(
        f.log.take(),
        vec![change(
            "setting",
            "vault_parent",
            Some("\"C:\\\\Knowledge\""),
            Some("\"D:\\\\K\"")
        )]
    );
    assert_eq!(
        f.events.take(),
        vec![(
            "settings-changed".into(),
            json!({ "fields": ["vault_parent"], "source": "app" })
        )]
    );
    engine.settings_set(&ctx(), patch()).unwrap();
    assert!(f.log.take().is_empty() && f.events.take().is_empty());
}

#[tokio::test]
async fn engine_retracts_the_record_of_a_failed_write() {
    let f = Fixture::new(&[("Full/A.md", "a")]).await;
    f.log.take();
    f.events.take();
    // Without the watcher the index misses this file, so only the write itself finds it.
    *f.engine.inner.watcher.lock().unwrap() = None;
    fs::write(f.root().join("Taken.md"), "theirs").unwrap();
    let err = f
        .engine
        .note_create(&ctx(), "", "Taken", None, Some("mine".into()))
        .unwrap_err();
    assert_eq!(err.kind, "exists");
    assert_eq!(f.read("Taken.md").as_deref(), Some("theirs"));
    assert_eq!(
        f.log.all(),
        vec![(
            f.log.retracted.lock().unwrap()[0],
            note("Taken.md", Some("theirs"), Some("mine"))
        )]
    );
    assert!(f.events.take().is_empty());

    assert!(f.engine.folder_delete(&ctx(), "Full").is_err());
    let records = f.log.all();
    assert_eq!(records.len(), 1);
    assert!(f.log.retracted.lock().unwrap().contains(&records[0].0));
    assert_eq!(f.read("Full/A.md").as_deref(), Some("a"));
    assert!(f.events.take().is_empty());
}

#[tokio::test]
async fn engine_ingest_apply_records_every_file() {
    let concept = "---\ntype: concept\n---\nWriter.\n";
    let f = Fixture::new(&[("Concepts/Cal Newport.md", concept), ("log.md", "# Log\n")]).await;
    f.log.take();
    f.events.take();
    f.finished_job(section());

    let report = f.engine.ingest_apply(&ctx(), "job", &proposal()).unwrap();
    assert_eq!(report.concepts_updated, vec!["Concepts/Cal Newport.md"]);
    let now = |path: &str| f.read(path).unwrap();
    let new = |path: &str| note(path, None, Some(&now(path)));
    assert_eq!(
        f.log.take(),
        vec![
            new("Ideas/Depth pays.md"),
            new("Concepts/Focus.md"),
            new("Sources/text/S (text).md"),
            new("Sources/S.md"),
            note(
                "Concepts/Cal Newport.md",
                Some(concept),
                Some(&now("Concepts/Cal Newport.md"))
            ),
            note("log.md", Some("# Log\n"), Some(&now("log.md"))),
        ]
    );
    assert_eq!(
        f.events.take(),
        vault_changed(
            &[
                "Concepts/Cal Newport.md",
                "Concepts/Focus.md",
                "Ideas/Depth pays.md",
                "Sources/S.md",
                "Sources/text/S (text).md",
                "log.md",
            ],
            false
        )
    );
    assert_eq!(f.engine.ingest_get("job").err().unwrap().kind, "not_found");
}

#[tokio::test]
async fn engine_failed_ingest_apply_restores_appended_notes() {
    let text = "Earlier text.\n";
    let f = Fixture::new(&[("Sources/text/S (text).md", text)]).await;
    f.log.take();
    // A folder where the source note belongs makes appending to it fail, after the text note
    // has been appended to.
    fs::create_dir_all(f.root().join("Sources/S.md")).unwrap();
    f.finished_job(section());

    let err = f
        .engine
        .ingest_apply(&ctx(), "job", &proposal())
        .unwrap_err();
    assert!(err.message.starts_with("Nothing was added:"), "{err}");
    assert_eq!(f.read("Sources/text/S (text).md").as_deref(), Some(text));
    assert_eq!(f.read("Ideas/Depth pays.md"), None);
    assert_eq!(f.read("Concepts/Focus.md"), None);
    let mut recorded: Vec<i64> = f.log.all().into_iter().map(|(id, _)| id).collect();
    let mut retracted = f.log.retracted.lock().unwrap().clone();
    recorded.sort_unstable();
    retracted.sort_unstable();
    assert_eq!(recorded.len(), 4);
    assert_eq!(recorded, retracted);
    assert!(f.engine.ingest_get("job").is_ok(), "the job is kept");
}

#[tokio::test]
async fn engine_leaves_a_broken_settings_file_alone() {
    let config = tempfile::tempdir().unwrap();
    let file = config.path().join("settings.json");
    fs::write(&file, "not json").unwrap();
    let engine = Engine::new(
        config.path().to_path_buf(),
        "engram-engine-test",
        Arc::new(Sink::default()),
        Arc::new(crate::changes::NoLog::default()),
    );
    let vault = tempfile::tempdir().unwrap();
    assert_eq!(engine.app_start().await.unwrap_err().kind, "settings");
    let opened = engine
        .vault_open(&ctx(), vault.path().to_str().unwrap())
        .await;
    assert_eq!(opened.unwrap_err().kind, "settings");
    assert!(
        engine
            .settings_set(&ctx(), SettingsPatch::default())
            .is_err()
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "not json");
}
