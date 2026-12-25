//! The real server on a free port over a temp shared folder, called with the library's client, on
//! an engine with a scripted model and a temp vault.

use super::*;
use crate::ai::model::{Reply, Scripted, Turn};
use crate::changes::JournalLog;
use crate::engine::EventSink;
use crate::requests::{Requester, Review};
use agent_kit::AgentName;
use agent_kit::connect::{AppClient, Registration};
use serde_json::{Value, json};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use tempfile::TempDir;

#[derive(Default)]
struct Sink(Mutex<Vec<(String, Value)>>);

impl EventSink for Sink {
    fn emit(&self, name: &str, payload: Value) {
        self.0.lock().unwrap().push((name.to_string(), payload));
    }
}

struct Fixture {
    engine: Engine,
    link: Link,
    events: Arc<Sink>,
    shown: Arc<AtomicUsize>,
    vault: TempDir,
    config: TempDir,
    shared: TempDir,
}

impl Fixture {
    async fn new(replies: Vec<Result<Reply>>) -> Fixture {
        let fixture = Fixture::closed(replies);
        fixture
            .engine
            .vault_open(
                &ChangeCtx::user("Open"),
                fixture.vault.path().to_str().unwrap(),
            )
            .await
            .unwrap();
        fixture.engine.start_requests();
        fixture
    }

    /// With no vault open and nothing served yet.
    fn closed(replies: Vec<Result<Reply>>) -> Fixture {
        let vault = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        let shared = tempfile::tempdir().unwrap();
        fs::write(
            vault.path().join("Spacing.md"),
            "Review at [[Intervals]].\n",
        )
        .unwrap();
        fs::write(vault.path().join("Intervals.md"), "Growing gaps.\n").unwrap();
        let events = Arc::new(Sink::default());
        let log = Arc::new(JournalLog::new(config.path().to_path_buf()));
        let engine = Engine::new(config.path().into(), "test", events.clone(), log)
            .with_model(Arc::new(Scripted::with(replies)));
        let shown = Arc::new(AtomicUsize::new(0));
        let counted = shown.clone();
        let link = Link::new(
            engine.clone(),
            "studio.engram.desktop.dev",
            Some(shared.path().into()),
            Arc::new(move || {
                counted.fetch_add(1, Ordering::SeqCst);
            }),
        );
        Fixture {
            engine,
            link,
            events,
            shown,
            vault,
            config,
            shared,
        }
    }

    fn registration(&self) -> Option<Registration> {
        Apps::at(self.shared.path().into())
            .find("engram.dev")
            .unwrap()
    }

    async fn client(&self) -> AppClient {
        self.link.sync().await;
        assert_eq!(self.link.failure(), None);
        AppClient::connect(&self.registration().unwrap(), "Helper")
            .await
            .unwrap()
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.vault.path().join(path)).unwrap()
    }
}

async fn ok(client: &AppClient, function: &str, args: Value) -> Value {
    let result = client.call(function, args).await.unwrap();
    assert!(!result.is_error, "{function}: {}", result.content);
    serde_json::from_str(&result.content).unwrap()
}

async fn refused(client: &AppClient, function: &str, args: Value) -> Value {
    let result = client.call(function, args).await.unwrap();
    assert!(result.is_error, "{function}: {}", result.content);
    serde_json::from_str(&result.content).unwrap()
}

/// Follows a request until it neither waits nor works.
async fn settled(client: &AppClient, id: &Value) -> Value {
    for _ in 0..20 {
        let progress = ok(
            client,
            "progress",
            json!({ "request_id": id, "wait_ms": 1000 }),
        )
        .await;
        if !matches!(progress["state"].as_str(), Some("waiting" | "working")) {
            return progress;
        }
    }
    panic!("the request did not settle");
}

fn names(list: &Value) -> Vec<&str> {
    list.as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["name"].as_str())
        .collect()
}

#[tokio::test]
async fn connect_reads_hands_over_a_request_and_undoes_it() {
    let f = Fixture::new(vec![Ok(Reply::Tools(
        vec![
            (
                "append_to_note".into(),
                json!({ "path": "Spacing", "text": "Added by request." }),
            ),
            ("finish".into(), json!({ "summary": "Added a line." })),
        ],
        String::new(),
    ))])
    .await;
    let client = f.client().await;
    let tools: Vec<String> = client
        .tools()
        .await
        .unwrap()
        .into_iter()
        .map(|t| t.name)
        .collect();
    assert_eq!(tools.len(), 9, "{tools:?}");

    let described = ok(&client, "describe", json!({})).await;
    assert_eq!(
        names(&described["read"]),
        [
            "notes",
            "note",
            "search",
            "action_steps",
            "evidence",
            "briefing",
            "library",
            "home",
            "page",
            "collection",
            "topics",
            "board",
            "properties",
            "graph",
            "health",
            "requests",
            "request",
            "review",
            "history",
            "versions",
            "settings"
        ]
    );
    assert_eq!(names(&described["workflows"]), ["ask", "add_source"]);
    assert_eq!(
        names(&described["actions"]),
        [
            "daily_note",
            "journal_add",
            "set_property",
            "set_action_step",
            "extract_from_note",
            "join_ideas",
            "rename_topic",
            "append",
            "create_note"
        ]
    );
    assert_eq!(described["settings"].as_array().unwrap().len(), 5);

    let note = ok(&client, "read", json!({ "what": "note", "id": "Spacing" })).await;
    assert_eq!(note["content"], "Review at [[Intervals]].\n");
    assert_eq!(note["links"][0]["path"], "Intervals.md");
    let linked = ok(
        &client,
        "read",
        json!({ "what": "note", "id": "Intervals.md", "limit": 7 }),
    )
    .await;
    assert_eq!(linked["backlinks"][0]["path"], "Spacing.md");
    assert_eq!(
        (&linked["content"], &linked["next_cursor"]),
        (&json!("Growing"), &json!("7"))
    );
    let found = ok(
        &client,
        "read",
        json!({ "what": "search", "query": "gaps" }),
    )
    .await;
    assert_eq!(found["items"][0]["path"], "Intervals.md");
    let first = ok(&client, "read", json!({ "what": "notes", "limit": 1 })).await;
    assert_eq!(first["next_cursor"], "1");
    for what in ["graph", "health", "requests", "history", "settings"] {
        ok(&client, "read", json!({ "what": what })).await;
    }
    // No request 1 has a review here; a real one is read through the same call.
    let review = refused(&client, "read", json!({ "what": "review", "id": "1" })).await;
    assert_eq!(review["kind"], "not_found");

    let file = f.shared.path().join("source.txt");
    fs::write(&file, "text").unwrap();
    let accepted = ok(
        &client,
        "request",
        json!({ "text": "Add a line to Spacing", "user_words": "add a line to spacing",
                "files": [file] }),
    )
    .await;
    let id = accepted["request_id"].clone();
    let done = settled(&client, &id).await;
    assert_eq!(done["state"], "done", "{done}");
    assert_eq!(done["summary"], "Added a line.");
    assert_eq!(done["changes"], 1);
    assert!(f.read("Spacing.md").contains("Added by request."));
    let saved = f.engine.request_get(1).unwrap();
    assert_eq!(saved.origin, Requester::Agent(AgentName::new("Helper")));
    assert_eq!(saved.user_words, "add a line to spacing");
    assert!(saved.files[0].starts_with(f.config.path().to_str().unwrap()));

    let entries = ok(&client, "history", json!({ "op": "list" })).await;
    assert_eq!(entries["items"][0]["origin"], "agent:Helper");
    assert_eq!(entries["items"][0]["request"], id);
    let changes = ok(
        &client,
        "history",
        json!({ "op": "list", "request_id": id }),
    )
    .await;
    assert_eq!(changes["items"][0]["target"]["id"], "Spacing.md");
    let undone = ok(
        &client,
        "history",
        json!({ "op": "undo_request", "request_id": id }),
    )
    .await;
    assert_eq!(undone["undone"].as_array().unwrap().len(), 1);
    assert_eq!(f.read("Spacing.md"), "Review at [[Intervals]].\n");
    let versions = ok(
        &client,
        "read",
        json!({ "what": "versions", "id": "Spacing.md" }),
    )
    .await;
    assert!(versions["items"].as_array().unwrap().len() >= 2);
}

#[tokio::test]
async fn connect_answers_a_fact_but_never_an_approval() {
    let many: Vec<String> = (1..=6).map(|i| format!("N{i}.md")).collect();
    let paths = many.clone();
    let ask = Ok(Reply::Tools(
        vec![(
            "ask_user".into(),
            json!({ "question": "Which tag?", "kind": "fact" }),
        )],
        String::new(),
    ));
    let finish = Ok(Reply::Play(Arc::new(|_| Turn::Say("Tagged.".into()))));
    let delete = Ok(Reply::Tools(
        vec![("delete_note".into(), json!({ "paths": paths }))],
        String::new(),
    ));
    let f = Fixture::new(vec![ask, finish, delete]).await;
    for path in &many {
        f.engine
            .note_create(
                &ChangeCtx::user("Create"),
                "",
                path.trim_end_matches(".md"),
                None,
                Some("x".into()),
            )
            .unwrap();
    }
    let client = f.client().await;

    let tag = ok(
        &client,
        "request",
        json!({ "text": "Tag it", "user_words": "tag it" }),
    )
    .await["request_id"]
        .clone();
    let asked = settled(&client, &tag).await;
    assert_eq!(asked["state"], "needs_answer", "{asked}");
    assert_eq!(asked["question"]["kind"], "fact");
    ok(
        &client,
        "progress",
        json!({ "request_id": tag,
                "answer": { "question_id": asked["question"]["id"], "text": "memory" } }),
    )
    .await;
    assert_eq!(settled(&client, &tag).await["state"], "done");

    // Her wording names the notes, the owner's words do not.
    let gone = ok(
        &client,
        "request",
        json!({ "text": format!("Delete {}", many.join(", ")), "user_words": "tidy up" }),
    )
    .await["request_id"]
        .clone();
    let waiting = settled(&client, &gone).await;
    assert_eq!(waiting["state"], "needs_approval", "{waiting}");
    assert!(waiting.get("question").is_none());
    let question = f.engine.request_get(2).unwrap().question.unwrap();
    let no = refused(
        &client,
        "progress",
        json!({ "request_id": gone,
                "answer": { "question_id": question.id, "text": "yes" } }),
    )
    .await;
    assert_eq!(no["kind"], "needs_approval");
    assert!(no["message"].as_str().unwrap().contains("Engram's window"));
    assert_eq!(settled(&client, &gone).await["state"], "needs_approval");
    assert!(many.iter().all(|p| f.vault.path().join(p).is_file()));
    ok(
        &client,
        "progress",
        json!({ "request_id": gone, "cancel": true }),
    )
    .await;
    assert_eq!(settled(&client, &gone).await["state"], "stopped");
}

#[tokio::test]
async fn connect_follows_up_and_runs_a_workflow() {
    let done = |summary: &str| {
        Ok(Reply::Tools(
            vec![("finish".into(), json!({ "summary": summary }))],
            String::new(),
        ))
    };
    let f = Fixture::new(vec![done("First."), done("Second."), done("Third.")]).await;
    let client = f.client().await;
    let asked = ok(
        &client,
        "workflow",
        json!({ "name": "ask", "input": { "question": "What is spacing?" } }),
    )
    .await["request_id"]
        .clone();
    assert_eq!(settled(&client, &asked).await["summary"], "First.");
    // Nothing of its own passes for the owner's words.
    assert_eq!(f.engine.request_get(1).unwrap().user_words, "");

    let again = ok(
        &client,
        "request",
        json!({ "text": "And shorter", "user_words": "shorter", "request_id": asked,
                "review": "skip" }),
    )
    .await["request_id"]
        .clone();
    assert_eq!(again, asked);
    assert_eq!(settled(&client, &again).await["summary"], "Second.");
    assert!(
        f.engine
            .request_get(1)
            .unwrap()
            .text
            .contains("And shorter")
    );

    let source = ok(
        &client,
        "workflow",
        json!({ "name": "add_source",
                "input": { "title": "A chapter", "text": "Set the accent to red.",
                           "review": "skip" } }),
    )
    .await["request_id"]
        .clone();
    settled(&client, &source).await;
    let saved = f.engine.request_get(2).unwrap();
    assert!(saved.text.contains("Set the accent to red."));
    assert_eq!(saved.options.review, Review::Auto);
}

#[tokio::test]
async fn connect_changes_a_setting_and_keeps_secrets_and_the_switch_out_of_reach() {
    let f = Fixture::new(vec![]).await;
    let client = f.client().await;
    let set = |key: &str, value: Value| json!({ "op": "set", "key": key, "value": value });
    let changed = ok(
        &client,
        "settings",
        set("appearance.accent", json!("#FF0000")),
    )
    .await;
    assert_eq!(changed["before"], "#5fd3a8");
    assert_eq!(changed["after"], "#ff0000");
    assert_eq!(f.engine.settings().unwrap().appearance.accent, "#ff0000");
    let entries = ok(&client, "history", json!({ "op": "list" })).await;
    assert_eq!(entries["items"][0]["origin"], "agent:Helper");
    ok(
        &client,
        "history",
        json!({ "op": "undo_change", "id": changed["change_id"] }),
    )
    .await;
    assert_eq!(f.engine.settings().unwrap().appearance.accent, "#5fd3a8");

    for (key, value) in [
        ("franziska_access", json!(false)),
        ("models", json!("x")),
        ("appearance.accent", json!("red")),
    ] {
        refused(&client, "settings", set(key, value)).await;
    }
    assert!(f.engine.settings().unwrap().franziska_access);

    // The owner turns it off and on; neither change is its own to undo.
    let owner = ChangeCtx::user("Change settings");
    f.engine.franziska_access_set(&owner, false).unwrap();
    f.engine.franziska_access_set(&owner, true).unwrap();
    let rows = f.engine.history_changes(&Default::default()).unwrap();
    let switch = rows
        .iter()
        .find(|r| r.target.id == "franziska_access")
        .unwrap();
    refused(
        &client,
        "history",
        json!({ "op": "undo_change", "id": switch.id.0.to_string() }),
    )
    .await;
    assert!(f.engine.settings().unwrap().franziska_access);

    let token = f.registration().unwrap().token.unwrap();
    for (function, args) in [
        ("describe", json!({})),
        ("settings", json!({ "op": "get" })),
        ("settings", json!({ "op": "list" })),
        ("read", json!({ "what": "settings" })),
        ("read", json!({ "what": "history" })),
    ] {
        let text = client.call(function, args).await.unwrap().content;
        assert!(!text.contains(&token), "{function}: {text}");
        assert!(!text.to_lowercase().contains("api_key"), "{function}");
    }
}

#[tokio::test]
async fn connect_needs_the_token_and_the_switch() {
    let f = Fixture::new(vec![]).await;
    let owner = ChangeCtx::user("Change settings");
    f.engine.franziska_access_set(&owner, false).unwrap();
    f.link.sync().await;
    assert_eq!(f.registration(), None);
    assert_eq!(f.link.failure(), None);

    f.engine.franziska_access_set(&owner, true).unwrap();
    f.link.sync().await;
    let registration = f.registration().unwrap();
    let port = registration.port.unwrap();
    let apps = Apps::at(f.shared.path().into());
    assert!(apps.is_running(&registration).await);

    let wrong = Registration {
        token: Some("0".repeat(64)),
        ..registration.clone()
    };
    assert_eq!(
        AppClient::connect(&wrong, "Helper")
            .await
            .err()
            .unwrap()
            .kind(),
        "unauthorized"
    );
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let url = format!("http://127.0.0.1:{port}/mcp");
    let without = http.post(&url).body("{}").send().await.unwrap();
    assert_eq!(without.status(), 401);

    f.engine.franziska_access_set(&owner, false).unwrap();
    f.link.sync().await;
    // Nothing is left to find, so a connected agent does not try to start an Engram that is closed to it.
    assert_eq!(f.registration(), None);
    assert!(!apps.is_running(&registration).await);
    assert!(http.post(&url).body("{}").send().await.is_err());

    // Nothing starts again once the app is exiting.
    // An exit while allowed leaves where Engram is, so that it can be started again.
    f.engine.franziska_access_set(&owner, true).unwrap();
    f.link.sync().await;
    f.link.close().await;
    f.link.sync().await;
    assert_eq!(f.registration().unwrap().port, None);
}

#[tokio::test]
async fn connect_actions_write_as_the_agent() {
    let f = Fixture::new(vec![]).await;
    let client = f.client().await;
    let action = |name: &str, args: Value| json!({ "name": name, "args": args });
    ok(
        &client,
        "action",
        action("append", json!({ "note": "Spacing", "text": "One more." })),
    )
    .await;
    assert!(f.read("Spacing.md").contains("One more."));
    let daily = ok(&client, "action", action("daily_note", json!({}))).await;
    let daily = daily["path"].as_str().unwrap();
    assert!(f.vault.path().join(daily).is_file());
    let made = ok(
        &client,
        "action",
        action("create_note", json!({ "title": "Idea", "text": "body" })),
    )
    .await;
    assert_eq!(f.read(made["path"].as_str().unwrap()), "body");
    refused(
        &client,
        "action",
        action("append", json!({ "note": "Nowhere", "text": "x" })),
    )
    .await;
    refused(&client, "action", action("delete", json!({}))).await;

    let rows = f.engine.history_changes(&Default::default()).unwrap();
    for target in ["Spacing.md", daily, "Idea.md"] {
        assert!(
            rows.iter().any(|r| r.target.id == target
                && r.origin == agent_kit::history::Origin::Agent(AgentName::new("Helper"))),
            "{target}: {rows:?}"
        );
    }

    // A direct action is no request, and is still listed so that it can be undone.
    let listed = ok(&client, "history", json!({ "op": "list" })).await;
    let appended = listed["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| {
            i["text"]
                .as_str()
                .is_some_and(|t| t.ends_with("Spacing.md"))
        })
        .unwrap_or_else(|| panic!("{listed}"));
    assert_eq!(appended["origin"], "agent:Helper");
    ok(
        &client,
        "history",
        json!({ "op": "undo_change", "id": appended["change_id"] }),
    )
    .await;
    assert!(!f.read("Spacing.md").contains("One more."));

    ok(&client, "open", json!({ "what": "item", "id": "Spacing" })).await;
    assert_eq!(f.shown.load(Ordering::SeqCst), 1);
    assert!(f.events.0.lock().unwrap().contains(&(
        "open-in-app".into(),
        json!({ "what": "note", "path": "Spacing.md" })
    )));
}

#[tokio::test]
async fn connect_without_a_vault_says_so_and_can_show_the_window() {
    let f = Fixture::closed(vec![]);
    let client = f.client().await;
    let no = refused(
        &client,
        "request",
        json!({ "text": "Do it", "user_words": "do it" }),
    )
    .await;
    assert_eq!(no["kind"], "no_vault");
    assert!(
        no["message"]
            .as_str()
            .unwrap()
            .contains("has not been set up")
    );
    ok(&client, "open", json!({ "what": "item", "id": "Spacing" })).await;
    assert_eq!(f.shown.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn connect_reads_what_the_owner_sees_and_changes_properties_and_topics() {
    let f = Fixture::new(vec![]).await;
    let client = f.client().await;
    let action = |name: &str, args: Value| json!({ "name": name, "args": args });
    ok(
        &client,
        "action",
        action(
            "create_note",
            json!({ "folder": "Ideas", "title": "Gaps",
            "text": "---\ntype: idea\nimportance: low\ntags: [memory]\n---\nWider gaps.\n" }),
        ),
    )
    .await;
    ok(
        &client,
        "action",
        action(
            "set_property",
            json!({ "note": "Gaps", "key": "importance", "value": "high" }),
        ),
    )
    .await;
    ok(
        &client,
        "action",
        action("rename_topic", json!({ "from": "memory", "to": "recall" })),
    )
    .await;
    ok(
        &client,
        "action",
        action("journal_add", json!({ "text": "Read about gaps." })),
    )
    .await;

    let ideas = ok(
        &client,
        "read",
        json!({ "what": "collection", "id": "idea",
                "query": "{\"where\":[{\"property\":\"importance\",\"op\":\"is\",\"value\":\"high\"}]}" }),
    )
    .await;
    assert_eq!(ideas["items"][0]["name"], "Gaps", "{ideas}");
    let topics = ok(&client, "read", json!({ "what": "topics" })).await;
    assert_eq!(topics["items"][0]["tag"], "recall");
    ok(&client, "read", json!({ "what": "home" })).await;
    ok(&client, "read", json!({ "what": "page", "id": "Gaps" })).await;
    let props = ok(
        &client,
        "read",
        json!({ "what": "properties", "id": "Gaps" }),
    )
    .await;
    assert!(props["properties"].to_string().contains("high"), "{props}");
}

/// AC21: a request followed to a review through the client.
#[tokio::test]
async fn connect_follows_a_request_to_review_ready() {
    let extraction = json!({
        "summary": "About practice.",
        "ideas": [{ "title": "Practice spreads well", "explanation": "Spread it out.",
                    "examples": [], "actions": [], "quote": "", "tags": ["learning"],
                    "concepts": [] }],
        "concepts": []
    });
    let judgement = json!({ "ideas": [
        { "id": 1, "importance": "high", "rank": 1, "reason": "New.",
          "place": "new", "note": null, "links": [] }
    ] });
    let f = Fixture::new(vec![
        Ok(Reply::Tools(
            vec![(
                "add_source".into(),
                json!({ "instruction": "Key insights", "title": "A talk",
                        "text": "Spread practice out." }),
            )],
            String::new(),
        )),
        Ok(Reply::Structured(extraction)),
        Ok(Reply::Structured(json!({ "ideas": [], "same": [] }))),
        Ok(Reply::Structured(judgement)),
    ])
    .await;
    let client = f.client().await;
    let id = ok(
        &client,
        "workflow",
        json!({ "name": "add_source",
                "input": { "title": "A talk", "text": "Spread practice out." } }),
    )
    .await["request_id"]
        .clone();
    let done = settled(&client, &id).await;
    assert_eq!(done["state"], "review_ready", "{done}");
    let review = done["review_id"].as_str().unwrap();
    ok(&client, "read", json!({ "what": "review", "id": review })).await;
}

#[test]
fn connect_background_launches_never_show_the_window() {
    // The first launch and a later one are decided by the same rule.
    assert!(shows_window(["engram.exe"]));
    assert!(shows_window(Vec::<String>::new()));
    assert!(!shows_window(["engram.exe", "--background"]));
    assert!(!shows_window(vec!["--background".to_string()]));
}

#[test]
fn only_the_quit_flag_asks_to_quit() {
    assert!(asks_to_quit(["engram.exe", "--quit"]));
    assert!(asks_to_quit(["engram.exe", "--background", "--quit"]));
    assert!(!asks_to_quit(["engram.exe", "--background"]));
    assert!(!asks_to_quit(Vec::<String>::new()));
}

#[tokio::test]
async fn connect_reads_a_board_as_text() {
    let f = Fixture::new(Vec::new()).await;
    fs::write(
        f.vault.path().join("Map.canvas"),
        r#"{"nodes":[{"id":"a","type":"text","x":0,"y":0,"width":200,"height":80,"text":"Test yourself"},
{"id":"b","type":"file","x":300,"y":0,"width":200,"height":80,"file":"Spacing.md"}],
"edges":[{"id":"e","fromNode":"a","toNode":"b"}]}"#,
    )
    .unwrap();
    let client = f.client().await;
    let board = ok(
        &client,
        "read",
        json!({ "what": "board", "id": "Map.canvas" }),
    )
    .await;
    let outline = board["outline"].as_str().unwrap();
    assert!(
        outline.contains("Test yourself") && outline.contains("Spacing.md"),
        "{outline}"
    );
    assert!(outline.contains("Connections (1):"), "{outline}");
}
