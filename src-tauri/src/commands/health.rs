use crate::engine::Engine;
use crate::error::Result;
use crate::index::Health;
use tauri::State;

#[tauri::command]
pub fn health(engine: State<'_, Engine>) -> Result<Health> {
    engine.health()
}
