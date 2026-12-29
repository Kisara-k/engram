//! Ideas kept in mind and the few questions about them. All async: a question is written in the
//! background, which needs the runtime.

use crate::changes::ChangeCtx;
use crate::engine::{Engine, Recall, Recalled};
use crate::error::Result;
use crate::notes::NoteDoc;
use tauri::State;

#[tauri::command]
pub async fn remember_keep(engine: State<'_, Engine>, path: String, keep: bool) -> Result<NoteDoc> {
    engine.remember_keep(&ChangeCtx::user("Keep in mind"), &path, keep)
}

#[tauri::command]
pub async fn remember_next(engine: State<'_, Engine>) -> Result<Option<Recall>> {
    engine.remember_next()
}

#[tauri::command]
pub async fn remember_answer(
    engine: State<'_, Engine>,
    path: String,
    outcome: Recalled,
) -> Result<Option<Recall>> {
    engine.remember_answer(&path, outcome)
}

/// `text` is the owner's own question; without it another one is made.
#[tauri::command]
pub async fn remember_question(
    engine: State<'_, Engine>,
    path: String,
    text: Option<String>,
) -> Result<Option<Recall>> {
    engine.remember_question(&path, text.as_deref()).await
}
