//! A structured query over the index. The types are the frozen interface; the body is X2's.
#![allow(dead_code)] // X2 reads and builds these types.

use super::{ItemRef, Kind};
use crate::engine::not_built;
use crate::error::Result;
use crate::markdown::{PropType, PropValue};
use serde::{Deserialize, Serialize};

/// A property name, or `name`, `kind`, `folder`, `changed`, `ideas`, `connections`.
pub type PropId = String;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Direction {
    Asc,
    Desc,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Is,
    IsNot,
    Contains,
    Gt,
    Lt,
    Before,
    After,
    Empty,
    NotEmpty,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Condition {
    pub property: PropId,
    pub op: Op,
    pub value: Option<PropValue>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SortKey {
    pub property: PropId,
    pub direction: Direction,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CollectionSpec {
    /// At least one of `kind` and `topic` is set.
    pub kind: Option<Kind>,
    pub topic: Option<String>,
    pub source: Option<String>,
    /// Joined by "and".
    #[serde(rename = "where")]
    pub conditions: Vec<Condition>,
    pub sort: Vec<SortKey>,
    pub group: Option<SortKey>,
    /// `None`: the kind's defaults.
    pub columns: Option<Vec<PropId>>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CollectionResult {
    pub columns: Vec<Column>,
    pub groups: Vec<Group>,
    pub total: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum BuiltIn {
    #[serde(rename = "built_in")]
    BuiltIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ColumnType {
    Property(PropType),
    BuiltIn(BuiltIn),
}

#[derive(Debug, Clone, Serialize)]
pub struct Column {
    pub id: PropId,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: ColumnType,
    pub editable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Group {
    pub key: Option<PropValue>,
    pub label: String,
    pub count: usize,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub item: ItemRef,
    /// `cells[i]` belongs to `columns[i]`; `None` is empty.
    pub cells: Vec<Option<PropValue>>,
}

#[tauri::command]
pub fn collection_query(spec: CollectionSpec) -> Result<CollectionResult> {
    let _ = spec;
    Err(not_built())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn collections_the_shapes_of_the_window_are_read_and_sent() {
        let spec: CollectionSpec = serde_json::from_value(json!({
            "kind": "idea", "topic": null, "source": null,
            "where": [{ "property": "importance", "op": "is_not",
                "value": { "type": "text", "value": "low" } }],
            "sort": [{ "property": "name", "direction": "ASC" }],
            "group": null, "columns": null, "limit": null,
        }))
        .unwrap();
        assert_eq!(spec.conditions[0].op, Op::IsNot);
        assert_eq!(spec.sort[0].direction, Direction::Asc);
        assert_eq!(
            json!([
                ColumnType::Property(PropType::DateTime),
                ColumnType::BuiltIn(BuiltIn::BuiltIn)
            ]),
            json!(["datetime", "built_in"])
        );
    }
}
