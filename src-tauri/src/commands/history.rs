use crate::changes::ChangeCtx;
use crate::engine::{Engine, HistoryQuery, NoteVersion};
use crate::error::Result;
use agent_kit::history::{ChangeRow, Conflict, RequestRow, UndoOutcome};
use tauri::State;

/// An undo asked for by the user in Engram's own window.
fn user() -> ChangeCtx {
    ChangeCtx::user("Undo")
}

#[tauri::command]
pub fn history_requests(engine: State<'_, Engine>, limit: usize) -> Result<Vec<RequestRow>> {
    engine.history_requests(limit)
}

#[tauri::command]
pub fn history_changes(engine: State<'_, Engine>, query: HistoryQuery) -> Result<Vec<ChangeRow>> {
    engine.history_changes(&query)
}

#[tauri::command]
pub fn history_versions(engine: State<'_, Engine>, path: String) -> Result<Vec<NoteVersion>> {
    engine.history_versions(&path)
}

#[tauri::command]
pub fn history_undo_change(engine: State<'_, Engine>, id: i64) -> Result<UndoOutcome> {
    engine.history_undo_change(&user(), id)
}

#[tauri::command(async)]
pub fn history_undo_request(engine: State<'_, Engine>, id: i64) -> Result<UndoOutcome> {
    engine.history_undo_request(&user(), id)
}

#[tauri::command]
pub fn history_undo_some(engine: State<'_, Engine>, ids: Vec<i64>) -> Result<UndoOutcome> {
    engine.history_undo_some(&user(), &ids)
}

#[tauri::command]
pub fn history_restore(
    engine: State<'_, Engine>,
    path: String,
    change_id: i64,
) -> Result<UndoOutcome> {
    engine.history_restore(&user(), &path, change_id)
}

/// `keep` is "current" (what is there now) or "wanted" (the earlier text).
#[tauri::command]
pub fn history_resolve(engine: State<'_, Engine>, conflict: Conflict, keep: String) -> Result<()> {
    engine.history_resolve(&user(), conflict, keep != "wanted")
}

#[tauri::command]
pub fn history_erase(engine: State<'_, Engine>, change_id: i64, confirmed: bool) -> Result<()> {
    engine.history_erase(change_id, confirmed)
}
