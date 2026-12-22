//! A structured query over the index. The types live in `collections`.

#[cfg(test)]
use crate::collections::{BuiltIn, ColumnType, Direction, Op};
pub use crate::collections::{CollectionResult, CollectionSpec};
#[cfg(test)]
use crate::markdown::PropType;

use crate::engine::Engine;
use crate::error::Result;
use tauri::State;

#[tauri::command]
pub fn collection_query(
    engine: State<'_, Engine>,
    spec: CollectionSpec,
) -> Result<CollectionResult> {
    engine.collection_query(&spec)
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
