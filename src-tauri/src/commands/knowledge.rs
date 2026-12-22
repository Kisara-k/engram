//! What a page and a topic show. The types are the frozen interface; the bodies are X1's.
#![allow(dead_code)] // X1 builds these types.

use crate::engine::not_built;
use crate::error::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Source,
    Idea,
    Concept,
    Question,
    Journal,
    Note,
    Board,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemRef {
    pub path: String,
    pub name: String,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    Supports,
    Contradicts,
    ExampleOf,
    AppliesTo,
    Source,
    Concept,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Strength {
    Strong,
    Medium,
    Weak,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TieDirection {
    Out,
    In,
}

#[derive(Debug, Clone, Serialize)]
pub struct Tie {
    pub item: ItemRef,
    pub relation: Relation,
    /// `None` for `source` and `concept`.
    pub strength: Option<Strength>,
    pub direction: TieDirection,
    /// The line, or for `in` the sentence in the other note.
    pub context: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Importance {
    High,
    Low,
}

#[derive(Debug, Clone, Serialize)]
pub struct IdeaRef {
    #[serde(flatten)]
    pub item: ItemRef,
    pub importance: Option<Importance>,
    pub source: Option<ItemRef>,
    pub topics: Vec<String>,
    pub connections: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct PageContext {
    pub item: ItemRef,
    pub folder: String,
    pub ties: Vec<Tie>,
    /// Of an idea.
    pub source: Option<ItemRef>,
    /// Of a source: the path of its text.
    pub source_text: Option<String>,
    /// Of a source, ranked; of a concept, the ideas that share it.
    pub ideas: Vec<IdeaRef>,
    /// Of an idea, those not yet connected; of a concept, related concepts.
    pub related: Vec<ItemRef>,
    /// Of a question: the notes used.
    pub used: Vec<ItemRef>,
    pub boards: Vec<ItemRef>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TopicItems {
    pub kind: Kind,
    pub items: Vec<ItemRef>,
}

#[tauri::command]
pub fn knowledge_page(path: String) -> Result<PageContext> {
    let _ = path;
    Err(not_built())
}

#[tauri::command]
pub fn topic_items(topic: String) -> Result<Vec<TopicItems>> {
    let _ = topic;
    Err(not_built())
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
