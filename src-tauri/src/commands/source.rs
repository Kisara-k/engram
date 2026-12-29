use crate::engine::{Engine, ReviewPatch, ReviewView, SourceFile, SourceRead};
use crate::error::Result;
use tauri::State;

#[tauri::command]
pub fn attach_text(engine: State<'_, Engine>, title: String, text: String) -> Result<String> {
    engine.attach_text(&title, &text)
}

#[tauri::command]
pub async fn source_preview(
    engine: State<'_, Engine>,
    files: Vec<String>,
    text: Option<String>,
    title: String,
) -> Result<Vec<SourceFile>> {
    let engine = engine.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        engine.source_preview(&files, text.as_deref(), &title)
    })
    .await
    .map_err(|e| crate::error::AppError::new("io", format!("The source could not be read: {e}")))?
}

/// What was read of a source, by section, and how many ideas each gave.
#[tauri::command]
pub fn source_read(engine: State<'_, Engine>, path: String) -> Result<SourceRead> {
    engine.source_read(&path)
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
