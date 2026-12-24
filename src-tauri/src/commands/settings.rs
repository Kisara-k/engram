use crate::changes::ChangeCtx;
use crate::engine::{AppInfo, Engine, SettingsPatch};
use crate::error::Result;
use crate::settings::GraphGroup;
use serde::Deserialize;
use tauri::State;

/// What the window may change.
#[derive(Deserialize)]
pub struct WindowPatch {
    graph_groups: Option<Vec<GraphGroup>>,
}

#[tauri::command]
pub fn settings_set(engine: State<'_, Engine>, patch: WindowPatch) -> Result<AppInfo> {
    engine.settings_set_with_groups(
        &ChangeCtx::user("Change settings"),
        SettingsPatch::default(),
        patch.graph_groups,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::GraphGroupKind;
    use serde_json::json;

    #[test]
    fn settings_patch_of_the_window_reads_graph_groups() {
        let patch: WindowPatch = serde_json::from_value(json!({
            "graph_groups": [{ "kind": "type", "value": "idea", "color": "#ff0000" }],
        }))
        .unwrap();
        assert_eq!(patch.graph_groups.unwrap()[0].kind, GraphGroupKind::Type);
        let patch: WindowPatch = serde_json::from_value(json!({})).unwrap();
        assert!(patch.graph_groups.is_none());
    }
}
