//! Reading a source: what stands beside its text, highlights, and an idea made of a passage.

use crate::changes::ChangeCtx;
use crate::engine::{Engine, IdeaDraft, Selected};
use crate::error::Result;
use crate::knowledge::Reading;
use tauri::State;

#[tauri::command]
pub fn reading(engine: State<'_, Engine>, path: String) -> Result<Reading> {
    engine.reading(&path)
}

/// Answers with the request in the history, to undo it by.
#[tauri::command]
pub fn highlight_add(
    engine: State<'_, Engine>,
    path: String,
    selected: Vec<Selected>,
) -> Result<Option<i64>> {
    engine.highlight_add(&ChangeCtx::user("Highlight"), &path, &selected)
}

#[tauri::command]
pub fn highlight_remove(
    engine: State<'_, Engine>,
    path: String,
    block: String,
    near: usize,
) -> Result<Option<i64>> {
    engine.highlight_remove(&ChangeCtx::user("Remove highlight"), &path, &block, near)
}

#[tauri::command]
pub fn idea_from_passage(
    engine: State<'_, Engine>,
    path: String,
    draft: IdeaDraft,
) -> Result<String> {
    engine.idea_from_passage(&ChangeCtx::user("Add idea"), &path, &draft)
}

#[tauri::command]
pub async fn idea_title(engine: State<'_, Engine>, quote: String, words: String) -> Result<String> {
    engine.idea_title(&quote, &words).await
}
