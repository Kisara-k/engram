use crate::ai::ask::{Answer, Suggestion};
use crate::changes::ChangeCtx;
use crate::engine::Engine;
use crate::error::Result;
use tauri::State;

#[tauri::command]
pub async fn ask(
    engine: State<'_, Engine>,
    id: String,
    question: String,
    history: Vec<(String, String)>,
) -> Result<Answer> {
    engine.ask(&id, &question, &history).await
}

/// Keeps the answer of a request as a question note.
#[tauri::command]
pub fn answer_save(engine: State<'_, Engine>, id: i64) -> Result<String> {
    engine.request_save_answer(&ChangeCtx::user("Save answer"), id)
}

#[tauri::command]
pub fn ask_cancel(engine: State<'_, Engine>, id: String) -> Result<()> {
    engine.ask_cancel(&id)
}

#[tauri::command]
pub async fn suggest_connections(
    engine: State<'_, Engine>,
    path: String,
) -> Result<Vec<Suggestion>> {
    engine.suggest_connections(&path).await
}

#[tauri::command]
pub fn supported_sources(engine: State<'_, Engine>) -> Vec<&'static str> {
    engine.supported_sources()
}
