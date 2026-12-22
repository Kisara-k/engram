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

/// Keeps an answer as a question note. `used` are the paths of the notes it drew on.
#[tauri::command]
pub fn answer_save(
    engine: State<'_, Engine>,
    question: String,
    answer: String,
    used: Vec<String>,
) -> Result<String> {
    engine.save_answer(&ChangeCtx::user("Save answer"), &question, &answer, &used)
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
