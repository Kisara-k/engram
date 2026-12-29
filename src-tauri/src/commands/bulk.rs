use crate::changes::ChangeCtx;
use crate::engine::{BulkAction, BulkDone, Engine};
use crate::error::Result;
use tauri::State;

/// One change to many items, as one request in the history. Hundreds of files take seconds, so not
/// on the window's thread.
#[tauri::command(async)]
pub fn bulk_change(
    engine: State<'_, Engine>,
    paths: Vec<String>,
    action: BulkAction,
) -> Result<BulkDone> {
    engine.bulk_change(&ChangeCtx::user("Change items"), &paths, &action)
}
