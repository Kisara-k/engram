//! Decisions: what the notes say about one, the choice and how it turned out.

use crate::changes::ChangeCtx;
use crate::engine::{Decided, Decision, DecisionRow, Engine};
use crate::error::Result;
use tauri::State;

/// Open ones first, then made ones, the latest first.
#[tauri::command]
pub fn decisions_list(engine: State<'_, Engine>) -> Result<Vec<DecisionRow>> {
    engine.decisions()
}

#[tauri::command]
pub fn decision_get(engine: State<'_, Engine>, path: String) -> Result<Decision> {
    engine.decision(&path)
}

/// `text` is the question, with the options on the lines after it when there are any.
#[tauri::command]
pub async fn decision_start(engine: State<'_, Engine>, text: String) -> Result<Decided> {
    engine
        .decision_start(&ChangeCtx::user("New decision"), &text)
        .await
}

#[tauri::command]
pub async fn decision_look_again(engine: State<'_, Engine>, path: String) -> Result<Decided> {
    engine
        .decision_look_again(&ChangeCtx::user("Looked again"), &path)
        .await
}

#[tauri::command]
pub fn decision_choose(
    engine: State<'_, Engine>,
    path: String,
    choice: String,
    why: String,
    look_back: Option<String>,
) -> Result<()> {
    engine.decision_choose(
        &ChangeCtx::user("My choice"),
        &path,
        &choice,
        &why,
        look_back.as_deref(),
    )
}

#[tauri::command]
pub fn decision_turned_out(
    engine: State<'_, Engine>,
    path: String,
    text: String,
) -> Result<Option<i64>> {
    engine.decision_turned_out(&ChangeCtx::user("How it turned out"), &path, &text)
}

#[tauri::command]
pub fn decision_later(engine: State<'_, Engine>, path: String, day: String) -> Result<Option<i64>> {
    engine.decision_later(&ChangeCtx::user("Look back later"), &path, &day)
}
