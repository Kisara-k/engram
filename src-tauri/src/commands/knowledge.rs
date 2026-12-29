//! What a page and a topic show. The types live in `knowledge`.

#[cfg(test)]
use crate::knowledge::{IdeaRef, Importance, Relation};
pub use crate::knowledge::{ItemRef, Kind, PageContext, TopicItems};

use crate::engine::Engine;
use crate::error::Result;
use tauri::State;

#[tauri::command]
pub fn knowledge_page(engine: State<'_, Engine>, path: String) -> Result<PageContext> {
    let page = engine.knowledge_page(&path)?;
    engine.idea_opened(&path)?;
    Ok(page)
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
