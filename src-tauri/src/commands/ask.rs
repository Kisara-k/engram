use crate::ai::ask::Suggestion;
use crate::changes::ChangeCtx;
use crate::engine::Engine;
use crate::error::Result;
use tauri::State;

/// Keeps an answer of a request as a question note: the latest, or an earlier one of its
/// conversation by position.
#[tauri::command]
pub fn answer_save(engine: State<'_, Engine>, id: i64, turn: Option<usize>) -> Result<String> {
    engine.request_save_answer(&ChangeCtx::user("Save answer"), id, turn)
}

/// Questions to start with, from the owner's own notes.
#[tauri::command]
pub fn assistant_starters(engine: State<'_, Engine>) -> Result<Vec<String>> {
    engine.assistant_starters()
}

#[tauri::command]
pub async fn suggest_connections(
    engine: State<'_, Engine>,
    path: String,
) -> Result<Vec<Suggestion>> {
    engine.suggest_connections(&path).await
}
