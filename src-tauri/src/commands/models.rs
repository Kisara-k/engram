use crate::engine::Engine;
use crate::error::Result;
use serde_json::Value;
use tauri::State;

/// The Models page's one command, `agent-kit`'s INTERFACES.md section 2.4.
#[tauri::command]
pub async fn models_ui(engine: State<'_, Engine>, cmd: String, args: Value) -> Result<Value> {
    engine.models_ui(&cmd, args).await
}
