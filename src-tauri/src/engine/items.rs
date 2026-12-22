//! Reading and writing notes, canvases and views as files, over the workspace's one recorded write
//! path. A canvas is checked here: JSON Canvas 1.0 makes both of its lists optional.

use super::Engine;
use crate::changes::{ChangeCtx, Origin};
use crate::error::{AppError, Result};
use crate::index::content_hash;
use crate::notes::{ItemDoc, Workspace};
use crate::vault::{self, ItemKind, Vault};
use serde_json::{Map, Value};

impl Engine {
    pub fn item_read(&self, path: &str) -> Result<ItemDoc> {
        self.with_ws(|ws| ws.read_item(path))
    }

    /// With a `label` the write is its own history entry; without one it follows the autosave rule.
    pub fn item_save(
        &self,
        ctx: &ChangeCtx,
        path: &str,
        content: &str,
        base_hash: Option<&str>,
        label: Option<&str>,
    ) -> Result<ItemDoc> {
        let by_hand = ctx.origin == Origin::User;
        let save = |ctx: &ChangeCtx| {
            self.write_reporting(
                |ws| save(ws, ctx, path, content, base_hash),
                |changed| {
                    // As for a note: the surface that saved already holds this text.
                    if by_hand {
                        changed.paths.clear();
                    }
                },
            )
        };
        match label {
            Some(label) => {
                let ctx = ChangeCtx {
                    label: label.to_string(),
                    ..ctx.clone()
                };
                self.grouped(&ctx, label, save)
            }
            None => save(ctx),
        }
    }

    pub fn item_create(
        &self,
        ctx: &ChangeCtx,
        folder: &str,
        name: &str,
        kind: ItemKind,
        content: Option<&str>,
    ) -> Result<String> {
        self.write(|ws| match content {
            Some(content) if kind == ItemKind::Canvas => {
                create_canvas(ws, ctx, folder, name, content)
            }
            _ => ws.create_item(ctx, folder, name, kind, content),
        })
    }

    /// The open vault's folder, for reading files without holding the workspace.
    pub(crate) fn vault_files(&self) -> Result<Vault> {
        self.with_ws(|ws| Ok(ws.vault.clone()))
    }
}

fn save(
    ws: &mut Workspace,
    ctx: &ChangeCtx,
    path: &str,
    content: &str,
    base_hash: Option<&str>,
) -> Result<ItemDoc> {
    let rel = vault::normalize_rel(path)?;
    if !(vault::is_item_path(&rel) && vault::item_kind(&rel) == Some(ItemKind::Canvas)) {
        return ws.save_item(ctx, &rel, content, base_hash);
    }
    check_canvas(&rel, content)?;
    if let Some(base) = base_hash
        && content_hash(&ws.vault.read(&rel)?).to_string() != base
    {
        return Err(AppError::conflict(format!(
            "{rel} was changed outside the editor since it was opened."
        )));
    }
    ws.replace_file(ctx, &rel, content)?;
    ws.index.update_file(&ws.vault, &rel)?;
    ws.read_item(&rel)
}

fn create_canvas(
    ws: &mut Workspace,
    ctx: &ChangeCtx,
    folder: &str,
    name: &str,
    content: &str,
) -> Result<String> {
    let file = format!("{}.canvas", vault::sanitize_name(name));
    let rel = if folder.trim().is_empty() {
        file
    } else {
        format!("{}/{file}", vault::normalize_rel(folder)?)
    };
    if !vault::is_item_path(&rel) {
        return Err(AppError::invalid(format!(
            "{rel} is in a folder the vault does not show."
        )));
    }
    check_canvas(&rel, content)?;
    if ws.index.contains_path_ci(&rel) {
        return Err(AppError::exists(format!("{rel} already exists.")));
    }
    ws.new_file(ctx, &rel, content)?;
    ws.index.update_file(&ws.vault, &rel)?;
    Ok(rel)
}

/// Refuses text that would not open again as a canvas. Unknown fields and card types pass.
fn check_canvas(rel: &str, content: &str) -> Result<()> {
    match canvas_problem(content) {
        Some(problem) => Err(AppError::invalid(format!(
            "{rel} was not saved: {problem}."
        ))),
        None => Ok(()),
    }
}

fn canvas_problem(content: &str) -> Option<String> {
    let canvas: Map<String, Value> = match serde_json::from_str(content) {
        Ok(canvas) => canvas,
        Err(e) => return Some(format!("it is not a JSON object ({e})")),
    };
    let list = |key: &str| match canvas.get(key) {
        None => Ok(&[][..]),
        Some(Value::Array(items)) => Ok(items.as_slice()),
        Some(_) => Err(format!("\"{key}\" is not a list")),
    };
    let (nodes, edges) = match (list("nodes"), list("edges")) {
        (Ok(nodes), Ok(edges)) => (nodes, edges),
        (Err(problem), _) | (_, Err(problem)) => return Some(problem),
    };
    let text = |item: &Value, key: &str| item[key].is_string();
    for node in nodes {
        let placed = ["x", "y", "width", "height"]
            .iter()
            .all(|key| node[*key].is_number());
        let filled = match node["type"].as_str() {
            Some("text") => text(node, "text"),
            Some("file") => text(node, "file"),
            Some("link") => text(node, "url"),
            Some(_) => true,
            None => false,
        };
        if !(text(node, "id") && placed && filled) {
            return Some(format!("the card {} is incomplete", node["id"]));
        }
    }
    edges
        .iter()
        .find(|edge| {
            !["id", "fromNode", "toNode"]
                .iter()
                .all(|key| text(edge, key))
        })
        .map(|edge| format!("the connection {} is incomplete", edge["id"]))
}

/// A canvas the history merged (pretty-printed JSON) in the canvas's own formatting, one card or
/// connection per line. `None` for any other text, which is then written as it is.
pub(super) fn merged_canvas(content: &str) -> Option<String> {
    let canvas: Map<String, Value> = serde_json::from_str(content).ok()?;
    if canvas.is_empty() || content != serde_json::to_string_pretty(&canvas).ok()? {
        return None;
    }
    let lists = ["nodes", "edges"];
    let keys = lists
        .iter()
        .copied()
        .filter(|key| canvas.contains_key(*key))
        .chain(
            canvas
                .keys()
                .map(String::as_str)
                .filter(|key| !lists.contains(key)),
        );
    let fields: Vec<String> = keys
        .map(|key| {
            let value = match &canvas[key] {
                Value::Array(items) if !items.is_empty() => {
                    let lines: Vec<String> =
                        items.iter().map(|item| format!("\t\t{item}")).collect();
                    format!("[\n{}\n\t]", lines.join(",\n"))
                }
                other => other.to_string(),
            };
            format!("\t{}:{value}", Value::from(key))
        })
        .collect();
    Some(format!("{{\n{}\n}}\n", fields.join(",\n")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::JournalLog;
    use crate::engine::{EventSink, HistoryQuery};
    use agent_kit::history::{ChangeRow, Target};
    use serde_json::json;
    use std::fs;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Sink(Mutex<Vec<Value>>);

    impl EventSink for Sink {
        fn emit(&self, name: &str, payload: Value) {
            if name == "vault-changed" && payload["source"] == "app" {
                self.0.lock().unwrap().push(payload["paths"].clone());
            }
        }
    }

    struct Fixture {
        engine: Engine,
        events: Arc<Sink>,
        vault: tempfile::TempDir,
        _config: tempfile::TempDir,
    }

    impl Fixture {
        async fn new(files: &[(&str, &str)]) -> Fixture {
            let vault = tempfile::tempdir().unwrap();
            let config = tempfile::tempdir().unwrap();
            for (path, content) in files {
                fs::write(vault.path().join(path), content).unwrap();
            }
            let events = Arc::new(Sink::default());
            let engine = Engine::new(
                config.path().to_path_buf(),
                "engram-items-test",
                events.clone(),
                Arc::new(JournalLog::new(config.path().to_path_buf())),
            );
            engine
                .vault_open(&ctx(), vault.path().to_str().unwrap())
                .await
                .unwrap();
            events.0.lock().unwrap().clear();
            Fixture {
                engine,
                events,
                vault,
                _config: config,
            }
        }

        fn read(&self, path: &str) -> String {
            fs::read_to_string(self.vault.path().join(path)).unwrap()
        }

        fn save(&self, path: &str, content: &str, label: Option<&str>) -> ItemDoc {
            self.engine
                .item_save(&ctx(), path, content, None, label)
                .unwrap()
        }

        fn rows(&self, path: &str) -> Vec<ChangeRow> {
            self.engine
                .history_changes(&HistoryQuery {
                    target: Some(Target::new("note", path)),
                    ..Default::default()
                })
                .unwrap()
        }
    }

    fn ctx() -> ChangeCtx {
        ChangeCtx::user("Save file")
    }

    fn card(id: &str) -> String {
        format!(
            "{{\"id\":\"{id}\",\"type\":\"text\",\"text\":\"{id}\",\"x\":0,\"y\":0,\"width\":1,\"height\":1}}"
        )
    }

    fn canvas(ids: &[&str]) -> String {
        let cards: Vec<String> = ids.iter().map(|id| format!("\t\t{}", card(id))).collect();
        format!(
            "{{\n\t\"nodes\":[\n{}\n\t],\n\t\"edges\":[],\n\t\"mine\":1\n}}\n",
            cards.join(",\n")
        )
    }

    fn ids(content: &str) -> Vec<String> {
        let canvas: Value = serde_json::from_str(content).unwrap();
        canvas["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|node| node["id"].as_str().unwrap().to_string())
            .collect()
    }

    #[tokio::test]
    async fn items_undo_of_one_canvas_gesture_keeps_the_later_one() {
        let f = Fixture::new(&[("M.canvas", &canvas(&["a"]))]).await;
        let e = &f.engine;
        f.save("M.canvas", &canvas(&["a", "b"]), Some("Added card B"));
        f.save("M.canvas", &canvas(&["a", "b", "c"]), Some("Added card C"));
        let rows = f.rows("M.canvas");
        let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["Added card C", "Added card B"]);
        let requests = e.history_requests(10).unwrap();
        assert_eq!(
            requests
                .iter()
                .map(|r| (r.text.as_str(), r.changes))
                .collect::<Vec<_>>(),
            [("Added card C", 1), ("Added card B", 1)]
        );
        f.events.0.lock().unwrap().clear();

        let undo = e.history_undo_change(&ctx(), rows[1].id.0).unwrap();
        assert!(undo.conflicts.is_empty());
        let merged = f.read("M.canvas");
        assert_eq!(ids(&merged), ["a", "c"]);
        // One item per line, unknown fields kept.
        assert!(merged.starts_with("{\n\t\"nodes\":[\n\t\t{"), "{merged}");
        assert_eq!(merged.lines().count(), 8, "{merged}");
        assert!(merged.ends_with("\t\"edges\":[],\n\t\"mine\":1\n}\n"));
        assert_eq!(*f.events.0.lock().unwrap(), [json!(["M.canvas"])]);

        e.history_undo_request(&ctx(), undo.request.0).unwrap();
        assert_eq!(ids(&f.read("M.canvas")), ["a", "c", "b"]);

        // The reformatted text is not mistaken for another program's on the next save.
        f.save("M.canvas", &canvas(&["a"]), Some("Deleted 2 cards"));
        assert!(
            e.history_versions("M.canvas")
                .unwrap()
                .iter()
                .filter(|v| v.found)
                .count()
                == 1
        );
    }

    #[tokio::test]
    async fn items_exact_undo_restores_the_text_as_it_was() {
        let original = "{\"nodes\": [],\n \"edges\": []}";
        let f = Fixture::new(&[("M.canvas", original)]).await;
        f.save("M.canvas", &canvas(&["a"]), Some("Added a card"));
        let row = f.rows("M.canvas")[0].id.0;
        f.engine.history_undo_change(&ctx(), row).unwrap();
        assert_eq!(f.read("M.canvas"), original);
    }

    #[tokio::test]
    async fn items_unlabelled_saves_extend_one_entry() {
        let f = Fixture::new(&[("M.canvas", &canvas(&["a"]))]).await;
        f.save("M.canvas", &canvas(&["a", "b"]), None);
        f.save("M.canvas", &canvas(&["a", "b", "c"]), None);
        assert_eq!(f.rows("M.canvas").len(), 1);
        f.save("M.canvas", &canvas(&["a"]), Some("Deleted 2 cards"));
        f.save("M.canvas", &canvas(&["a", "d"]), None);
        assert_eq!(f.rows("M.canvas").len(), 3);
    }

    #[tokio::test]
    async fn items_canvas_lists_are_optional() {
        let f = Fixture::new(&[]).await;
        let e = &f.engine;
        let create = |name: &str, content: &str| {
            e.item_create(&ctx(), "", name, ItemKind::Canvas, Some(content))
        };
        let path = create("Empty", "{}").unwrap();
        assert_eq!(e.item_read(&path).unwrap().content, "{}");
        assert_eq!(create("empty", "{}").unwrap_err().kind, "exists");
        let only_nodes = format!("{{\"nodes\":[{}],\"mine\":true}}", card("a"));
        for content in [only_nodes.as_str(), "{\"edges\":[]}", "{}"] {
            assert_eq!(f.save(&path, content, None).content, content);
        }
        for bad in [
            "not json",
            "[]",
            "{\"nodes\":{}}",
            "{\"edges\":[{\"id\":\"e\"}]}",
            "{\"nodes\":[{\"id\":\"n\"}]}",
        ] {
            let err = e.item_save(&ctx(), &path, bad, None, None).unwrap_err();
            assert_eq!(err.kind, "invalid", "{bad}");
            assert_eq!(create("Bad", bad).unwrap_err().kind, "invalid", "{bad}");
        }
        assert_eq!(f.read(&path), "{}");
    }

    #[tokio::test]
    async fn items_stale_hash_is_refused_and_own_saves_name_no_path() {
        let f = Fixture::new(&[("M.canvas", "{}")]).await;
        let e = &f.engine;
        let doc = e.item_read("M.canvas").unwrap();
        assert_eq!(doc.kind, ItemKind::Canvas);
        let next = canvas(&["a"]);
        e.item_save(&ctx(), "M.canvas", &next, Some(&doc.hash), None)
            .unwrap();
        assert_eq!(*f.events.0.lock().unwrap(), [json!([])]);
        let err = e
            .item_save(&ctx(), "M.canvas", "{}", Some(&doc.hash), Some("Cleared"))
            .unwrap_err();
        assert_eq!(err.kind, "conflict");
        assert_eq!(f.read("M.canvas"), next);
        assert_eq!(e.history_requests(10).unwrap().len(), 0);
    }

    #[tokio::test]
    async fn items_view_file_is_saved_and_undone_by_lines() {
        let f = Fixture::new(&[]).await;
        let e = &f.engine;
        let path = e
            .item_create(&ctx(), "", "All", ItemKind::Base, Some("a: 1\n"))
            .unwrap();
        f.save(&path, "a: 1\nb: 2\n", Some("Added b"));
        let added = f.rows(&path)[0].id.0;
        f.save(&path, "a: 1\nb: 2\nc: 3\n", Some("Added c"));
        e.history_undo_change(&ctx(), added).unwrap();
        assert_eq!(f.read(&path), "a: 1\nc: 3\n");
        assert!(e.item_save(&ctx(), &path, "a: [", None, None).is_err());
    }
}
