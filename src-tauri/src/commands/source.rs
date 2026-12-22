use crate::engine::{Engine, ReviewPatch, ReviewView};
use crate::error::Result;
use tauri::State;

#[tauri::command]
pub fn attach_text(engine: State<'_, Engine>, title: String, text: String) -> Result<String> {
    engine.attach_text(&title, &text)
}

#[tauri::command]
pub fn review_get(engine: State<'_, Engine>, id: i64) -> Result<ReviewView> {
    engine.review_get(id)
}

#[tauri::command]
pub fn review_update(engine: State<'_, Engine>, id: i64, patch: ReviewPatch) -> Result<ReviewView> {
    engine.review_update(id, patch)
}

#[tauri::command]
pub fn review_apply(engine: State<'_, Engine>, id: i64) -> Result<ReviewView> {
    engine.review_apply(id)
}

#[tauri::command]
pub fn review_discard(engine: State<'_, Engine>, id: i64) -> Result<ReviewView> {
    engine.review_discard(id)
}
