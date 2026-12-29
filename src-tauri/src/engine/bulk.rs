//! One change to many items at once: one request in the history, undone whole. Every new text is made
//! before the first write, so an item that cannot be changed stops the action with nothing written.

use super::Engine;
use super::tags::{new_name, renamed};
use crate::ai::source::append_under_heading;
use crate::changes::ChangeCtx;
use crate::error::{AppError, Result};
use crate::index::NoteRec;
use crate::markdown::{self, PropValue, Relation, Strength};
use crate::notes::Workspace;
use crate::props;
use crate::vault::{ItemKind, stem_of};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum BulkAction {
    AddTopic {
        topic: String,
    },
    /// The topic itself; those nested under it stay.
    RemoveTopic {
        topic: String,
    },
    /// The topic and those nested under it, in these items only.
    MoveTopic {
        from: String,
        to: String,
    },
    /// `None` takes the property off.
    Property {
        key: String,
        value: Option<PropValue>,
    },
    /// Each item gets a connection to the item at `to`.
    Connect {
        to: String,
        relation: Relation,
        strength: Strength,
    },
    /// The board with the cards added, as the canvas wrote it. Without a `path` a board is made.
    Board {
        path: Option<String>,
        name: String,
        content: String,
        base_hash: Option<String>,
    },
    Trash,
}

/// What a change to many items did.
#[derive(Debug, Serialize)]
pub struct BulkDone {
    /// Items changed; the others were so already.
    pub changed: usize,
    /// The history request holding the changes.
    pub request: i64,
    /// The board the cards are on.
    pub board: Option<String>,
    /// Why the action stopped before its end. What was done until then is in the request.
    pub stopped: Option<String>,
}

/// The items, as history texts name them: the one by its name, more by their number.
fn items(paths: &[String]) -> String {
    match paths {
        [one] => stem_of(one).to_string(),
        many => format!("{} items", many.len()),
    }
}

fn relation_word(relation: Relation) -> Result<&'static str> {
    Ok(match relation {
        Relation::Supports => "Supports",
        Relation::Contradicts => "Contradicts",
        Relation::ExampleOf => "Example of",
        Relation::AppliesTo => "Applies to",
        Relation::Source | Relation::Concept => {
            return Err(AppError::invalid("Choose how the items are connected."));
        }
    })
}

fn strength_word(strength: Strength) -> &'static str {
    match strength {
        Strength::Strong => "strong",
        Strength::Medium => "medium",
        Strength::Weak => "weak",
    }
}

/// The note with the topic in its list of topics.
fn with_topic(rec: &NoteRec, content: &str, topic: &str) -> Result<String> {
    if rec.tags.contains(&markdown::clean_tag(topic)) {
        return Ok(content.to_string());
    }
    // A note may call its list `tag`.
    let listed = rec.props.iter().find_map(|p| match &p.value {
        PropValue::Tags(items) => Some((p.key.as_str(), items.clone())),
        _ => None,
    });
    let (key, mut items) = listed.unwrap_or(("tags", Vec::new()));
    items.push(topic.to_string());
    props::set(content, key, Some(PropValue::Tags(items)))
}

/// The note without the topic, in its list and in the text.
fn without_topic(rec: &NoteRec, content: &str, topic: &str) -> Result<String> {
    let topic = markdown::clean_tag(topic);
    let mut out = content.to_string();
    for prop in &rec.props {
        let PropValue::Tags(items) = &prop.value else {
            continue;
        };
        let left: Vec<String> = items
            .iter()
            .filter(|t| markdown::clean_tag(t) != topic)
            .cloned()
            .collect();
        if left.len() < items.len() {
            out = props::set(&out, &prop.key, Some(PropValue::Tags(left)))?;
        }
    }
    Ok(markdown::untag_body(&out, &topic).unwrap_or(out))
}

/// The note with a connection to the item at `to`, unless it has it already, in any strength.
fn connected(
    ws: &Workspace,
    rec: &NoteRec,
    content: &str,
    to: &str,
    relation: Relation,
    strength: Strength,
) -> Result<String> {
    let has = ws
        .index
        .ties_of(&rec.path)
        .iter()
        .any(|t| !t.incoming && t.relation == relation && t.other.path == to);
    if has || rec.path == to {
        return Ok(content.to_string());
    }
    let line = format!(
        "- {}: [[{}]] ({})",
        relation_word(relation)?,
        ws.index.link_text_for(to, &rec.path),
        strength_word(strength)
    );
    Ok(append_under_heading(content, "Connections", &[line]))
}

/// The items whose text changes, with the new text.
fn plan(
    ws: &Workspace,
    paths: &[String],
    change: impl Fn(&NoteRec, &str) -> Result<String>,
) -> Result<Vec<(String, String)>> {
    let mut planned = Vec::new();
    for path in paths {
        let new = |content: &str| {
            let rec = ws
                .index
                .get(path)
                .filter(|r| r.is_item())
                .ok_or_else(|| AppError::not_found("It is not one of your items any more."))?;
            change(rec, content)
        };
        let content = ws.vault.read(path);
        let made = content.and_then(|content| Ok((new(&content)?, content)));
        let (new, content) = made.map_err(|e| {
            AppError::invalid(format!(
                "No item was changed. {}: {}",
                stem_of(path),
                e.message
            ))
        })?;
        if new != content {
            planned.push((path.clone(), new));
        }
    }
    Ok(planned)
}

fn change_notes(
    ws: &mut Workspace,
    ctx: &ChangeCtx,
    paths: &[String],
    action: &BulkAction,
) -> Result<usize> {
    let planned = plan(ws, paths, |rec, content| match action {
        BulkAction::AddTopic { topic } => with_topic(rec, content, new_name(topic)?),
        BulkAction::RemoveTopic { topic } => without_topic(rec, content, topic),
        BulkAction::MoveTopic { from, to } => renamed(content, from, new_name(to)?),
        BulkAction::Property { key, value } => props::set(content, key, value.clone()),
        BulkAction::Connect {
            to,
            relation,
            strength,
        } => connected(ws, rec, content, to, *relation, *strength),
        BulkAction::Board { .. } | BulkAction::Trash => Ok(content.to_string()),
    })?;
    ws.replace_files(ctx, &planned)?;
    Ok(planned.len())
}

impl Engine {
    /// Makes one change to many items, as one request.
    pub fn bulk_change(
        &self,
        ctx: &ChangeCtx,
        paths: &[String],
        action: &BulkAction,
    ) -> Result<BulkDone> {
        let mut seen = HashSet::new();
        let paths: Vec<String> = paths.iter().filter(|p| seen.insert(*p)).cloned().collect();
        if paths.is_empty() {
            return Err(AppError::invalid("Select at least one item."));
        }
        let what = items(&paths);
        let hash = |topic: &str| format!("#{}", topic.trim().trim_start_matches('#'));
        // Checked here, so that a wrong name is not blamed on the first item.
        let text = match action {
            BulkAction::AddTopic { topic } => {
                format!("Added topic #{} to {what}", new_name(topic)?)
            }
            BulkAction::RemoveTopic { topic } => {
                format!("Removed topic {} from {what}", hash(topic))
            }
            BulkAction::MoveTopic { from, to } => {
                if markdown::clean_tag(from).is_empty() {
                    return Err(AppError::invalid("Choose the topic to move from."));
                }
                format!("Moved {what} from {} to #{}", hash(from), new_name(to)?)
            }
            BulkAction::Property { key, value } => match value {
                Some(_) => format!("Changed {key} in {what}"),
                None => format!("Removed {key} from {what}"),
            },
            BulkAction::Connect { to, relation, .. } => {
                relation_word(*relation)?;
                if !self.with_ws(|ws| Ok(ws.index.get(to).is_some_and(NoteRec::is_item)))? {
                    return Err(AppError::not_found(format!(
                        "{} is not in your second brain.",
                        stem_of(to)
                    )));
                }
                format!("Connected {what} to {}", stem_of(to))
            }
            BulkAction::Board { name, .. } => format!("Put {what} on {name}"),
            BulkAction::Trash => format!("Moved {what} to the trash"),
        };
        let ctx = ChangeCtx {
            label: text.clone(),
            ..ctx.clone()
        };
        self.grouped(&ctx, &text, |ctx| {
            let mut done = BulkDone {
                changed: paths.len(),
                request: ctx.request.unwrap_or_default(),
                board: None,
                stopped: None,
            };
            match action {
                BulkAction::Board {
                    path: Some(path),
                    content,
                    base_hash,
                    ..
                } => {
                    let saved = self.item_save(ctx, path, content, base_hash.as_deref(), None)?;
                    done.board = Some(saved.path);
                }
                BulkAction::Board { name, content, .. } => {
                    let made =
                        self.item_create(ctx, "Boards", name, ItemKind::Canvas, Some(content))?;
                    done.board = Some(made);
                }
                BulkAction::Trash => {
                    let (gone, outcome) = self.write(|ws| Ok(ws.delete_all(ctx, &paths)))?;
                    match outcome {
                        Err(e) if gone == 0 => return Err(e),
                        outcome => done.stopped = outcome.err().map(|e| e.message),
                    }
                    done.changed = gone;
                }
                _ => done.changed = self.write(|ws| change_notes(ws, ctx, &paths, action))?,
            }
            Ok(done)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::properties::testing::{Fixture, ctx};
    use super::*;
    use serde_json::{Value, json};

    const NOTES: [(&str, &str); 4] = [
        (
            "Ideas/A.md",
            "---\ntype: idea\ntags: [x, x/y]\n---\nOn #x and #x/y.\n",
        ),
        ("Ideas/B.md", "---\ntype: idea\n---\nPlain.\n"),
        (
            "Ideas/C.md",
            "---\r\ntag: z\r\n---\r\nText.\r\n\r\n## Connections\r\n\r\n- Supports: [[B]] (weak)\r\n",
        ),
        ("Boards/M.canvas", "{}"),
    ];

    fn action(given: Value) -> BulkAction {
        serde_json::from_value(given).unwrap()
    }

    fn paths(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| format!("Ideas/{n}.md")).collect()
    }

    /// Runs the action on the three ideas, looks, and checks that one undo puts everything back.
    async fn run(given: Value, look: impl Fn(&Fixture, &BulkDone)) {
        let f = Fixture::new(&NOTES).await;
        let e = &f.engine;
        let done = e
            .bulk_change(&ctx(), &paths(&["A", "B", "C", "A"]), &action(given))
            .unwrap();
        look(&f, &done);
        let requests = f.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].0, done.request);
        let undone = e.history_undo_request(&ctx(), done.request).unwrap();
        assert!(undone.conflicts.is_empty());
        for (path, content) in NOTES {
            assert_eq!(f.read(path), content, "{path}");
        }
    }

    #[tokio::test]
    async fn bulk_topics_are_added_moved_and_removed_in_the_chosen_items() {
        run(json!({ "do": "add_topic", "topic": "x" }), |f, done| {
            assert_eq!(done.changed, 2);
            assert_eq!(f.read("Ideas/A.md"), NOTES[0].1);
            assert!(f.read("Ideas/B.md").contains("tags:"));
            assert!(f.read("Ideas/C.md").contains("tag:"));
            let topics = f.engine.topic_items("x").unwrap();
            assert_eq!(topics.iter().map(|t| t.items.len()).sum::<usize>(), 3);
            assert_eq!(f.requests()[0].1, "Added topic #x to 3 items");
        })
        .await;
        run(json!({ "do": "remove_topic", "topic": "x" }), |f, done| {
            assert_eq!(done.changed, 1);
            assert_eq!(
                f.read("Ideas/A.md"),
                "---\ntype: idea\ntags: [x/y]\n---\nOn x and #x/y.\n"
            );
        })
        .await;
        run(
            json!({ "do": "move_topic", "from": "x", "to": "w" }),
            |f, done| {
                assert_eq!(done.changed, 1);
                assert_eq!(
                    f.read("Ideas/A.md"),
                    "---\ntype: idea\ntags: [w, w/y]\n---\nOn #w and #w/y.\n"
                );
            },
        )
        .await;
    }

    #[tokio::test]
    async fn bulk_properties_connections_boards_and_the_trash_are_one_request_each() {
        let high = json!({ "type": "text", "value": "high" });
        run(
            json!({ "do": "property", "key": "importance", "value": high }),
            |f, done| {
                assert_eq!(done.changed, 3);
                assert!(f.read("Ideas/C.md").contains("importance: high\r\n"));
            },
        )
        .await;
        run(
            json!({ "do": "connect", "to": "Ideas/B.md", "relation": "supports",
                "strength": "strong" }),
            |f, done| {
                // B is the target, and C says it already.
                assert_eq!(done.changed, 1);
                let a = f.read("Ideas/A.md");
                assert!(
                    a.ends_with("\n## Connections\n\n- Supports: [[B]] (strong)\n"),
                    "{a}"
                );
                assert_eq!(
                    f.engine.connections("Ideas/B.md").unwrap().backlinks.len(),
                    2
                );
            },
        )
        .await;
        run(
            json!({ "do": "board", "path": "Boards/M.canvas", "name": "M", "content": "{\"nodes\":[]}",
                "base_hash": null }),
            |f, done| {
                assert_eq!(done.board.as_deref(), Some("Boards/M.canvas"));
                assert_eq!(f.read("Boards/M.canvas"), "{\"nodes\":[]}");
                assert_eq!(f.requests()[0].1, "Put 3 items on M");
            },
        )
        .await;
        run(json!({ "do": "trash" }), |f, done| {
            assert_eq!((done.changed, &done.stopped), (3, &None));
            assert!(f.engine.note_read("Ideas/A.md").is_err());
            assert_eq!(f.requests()[0].2, 3);
        })
        .await;
    }

    #[tokio::test]
    async fn bulk_one_item_that_cannot_change_stops_all_of_them() {
        let f = Fixture::new(&[("Ideas/A.md", "one\n"), ("Ideas/B.md", "---\nt: \"\n---\n")]).await;
        let e = &f.engine;
        for given in [
            json!({ "do": "add_topic", "topic": "x" }),
            json!({ "do": "property", "key": "importance", "value": null }),
        ] {
            let err = e.bulk_change(&ctx(), &paths(&["A", "B"]), &action(given));
            assert!(
                err.unwrap_err()
                    .message
                    .starts_with("No item was changed. B: ")
            );
        }
        for (chosen, given) in [
            (
                paths(&["A"]),
                json!({ "do": "add_topic", "topic": "two words" }),
            ),
            (
                paths(&["A", "None"]),
                json!({ "do": "add_topic", "topic": "x" }),
            ),
            (
                paths(&["A"]),
                json!({ "do": "connect", "to": "None.md", "relation": "supports",
                    "strength": "weak" }),
            ),
            (vec![], json!({ "do": "trash" })),
        ] {
            assert!(e.bulk_change(&ctx(), &chosen, &action(given)).is_err());
        }
        assert_eq!(f.read("Ideas/A.md"), "one\n");
        assert_eq!(f.changes(), 0);
        // What could go to the trash before one could not is there, and can be taken back.
        let done = e
            .bulk_change(
                &ctx(),
                &paths(&["A", "None"]),
                &action(json!({ "do": "trash" })),
            )
            .unwrap();
        assert_eq!(done.changed, 1);
        assert!(done.stopped.is_some());
        e.history_undo_request(&ctx(), done.request).unwrap();
        assert_eq!(f.read("Ideas/A.md"), "one\n");
    }

    #[tokio::test]
    #[ignore = "benchmark: cargo test --release bench_bulk -- --ignored --nocapture"]
    async fn bench_bulk() {
        let notes: Vec<(String, String)> = (0..5000)
            .map(|i| {
                let text = format!(
                    "---\ntype: idea\ntags: [t{}]\n---\nText.\n\n## Connections\n\n- Supports: [[I{}]] (weak)\n",
                    i % 20,
                    (i + 1) % 5000
                );
                (format!("Ideas/I{i}.md"), text)
            })
            .collect();
        let given: Vec<(&str, &str)> = notes.iter().map(|n| (&*n.0, &*n.1)).collect();
        let f = Fixture::new(&given).await;
        let chosen: Vec<String> = notes.iter().take(500).map(|n| n.0.clone()).collect();
        let start = std::time::Instant::now();
        let add = action(json!({ "do": "add_topic", "topic": "new" }));
        let done = f.engine.bulk_change(&ctx(), &chosen, &add).unwrap();
        println!("500 of 5000 changed: {:?}", start.elapsed());
        assert_eq!(done.changed, 500);
        let start = std::time::Instant::now();
        f.engine.history_undo_request(&ctx(), done.request).unwrap();
        println!("undone: {:?}", start.elapsed());
    }
}
