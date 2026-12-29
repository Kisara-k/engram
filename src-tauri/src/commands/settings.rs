use crate::changes::ChangeCtx;
use crate::engine::{AppInfo, Engine, WindowPatch};
use crate::error::Result;
use tauri::State;

#[tauri::command]
pub fn settings_set(engine: State<'_, Engine>, patch: WindowPatch) -> Result<AppInfo> {
    engine.settings_set_from_window(&ChangeCtx::user("Change settings"), patch)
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
