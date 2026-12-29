use crate::engine::{Engine, ReviewPatch, ReviewView, SourceFile};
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

/// Opens a page of the web for Add a source. For Engram's own windows alone.
#[tauri::command]
pub async fn page_fetch(engine: State<'_, Engine>, address: String) -> Result<SourceFile> {
    engine.page_fetch(&address).await
}

#[tauri::command]
pub fn page_discard(engine: State<'_, Engine>, file: String) -> Result<()> {
    engine.page_discard(&file)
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
