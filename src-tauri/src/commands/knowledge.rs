//! What a page and a topic show. The types live in `knowledge`.

pub use crate::knowledge::{IdeaRef, ItemRef, Kind, PageContext, TopicItems};
#[cfg(test)]
use crate::knowledge::{Importance, Relation};

use crate::engine::Engine;
use crate::error::{AppError, Result};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
pub fn knowledge_page(engine: State<'_, Engine>, path: String) -> Result<PageContext> {
    engine.knowledge_page(&path)
}

/// Opens a kept original with whatever the system opens such a file with.
#[tauri::command]
pub fn original_open(app: AppHandle, engine: State<'_, Engine>, path: String) -> Result<()> {
    let file = engine.original_file(&path)?;
    app.opener()
        .open_path(file.display().to_string(), None::<&str>)
        .map_err(|e| AppError::new("io", format!("The original could not be opened: {e}")))
}

#[tauri::command]
pub fn topic_items(engine: State<'_, Engine>, topic: String) -> Result<Vec<TopicItems>> {
    engine.topic_items(&topic)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn knowledge_an_idea_is_sent_as_an_item_with_more_fields() {
        let idea = IdeaRef {
            item: ItemRef {
                path: "Ideas/A.md".into(),
                name: "A".into(),
                kind: Kind::Idea,
            },
            importance: Some(Importance::High),
            source: None,
            topics: Vec::new(),
            connections: 2,
        };
        assert_eq!(
            serde_json::to_value(idea).unwrap(),
            json!({ "path": "Ideas/A.md", "name": "A", "kind": "idea", "importance": "high",
                "source": null, "topics": [], "connections": 2 })
        );
        assert_eq!(json!(Relation::ExampleOf), json!("example_of"));
    }
}
