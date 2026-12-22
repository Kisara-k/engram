use crate::changes::ChangeCtx;
use crate::engine::{AppInfo, Engine, SettingsPatch};
use crate::error::Result;
use crate::settings::GraphGroup;
use serde::Deserialize;
use tauri::State;

/// What the window may change.
#[derive(Deserialize)]
pub struct WindowPatch {
    #[serde(flatten)]
    app: SettingsPatch,
    graph_groups: Option<Vec<GraphGroup>>,
}

#[tauri::command]
pub fn settings_set(engine: State<'_, Engine>, patch: WindowPatch) -> Result<AppInfo> {
    engine.settings_set_with_groups(
        &ChangeCtx::user("Change settings"),
        patch.app,
        patch.graph_groups,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::GraphGroupKind;
    use serde_json::json;

    #[test]
    fn settings_patch_of_the_window_reads_graph_groups_beside_the_rest() {
        let patch: WindowPatch = serde_json::from_value(json!({
            "appearance": { "base_tint": "#000000", "accent": "#ffffff", "solid": true },
            "graph_groups": [{ "kind": "type", "value": "idea", "color": "#ff0000" }],
        }))
        .unwrap();
        assert_eq!(patch.app.appearance.unwrap().accent, "#ffffff");
        assert_eq!(patch.graph_groups.unwrap()[0].kind, GraphGroupKind::Type);
        let patch: WindowPatch = serde_json::from_value(json!({})).unwrap();
        assert!(patch.app.appearance.is_none() && patch.graph_groups.is_none());
    }
}
