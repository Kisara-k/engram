//! The one location: first-run setup and moving it. The bodies are L1's.

use crate::engine::{AppInfo, not_built};
use crate::error::Result;

/// Progress arrives as `brain-move` events, `{ done, total }`.
#[tauri::command]
pub async fn brain_move(path: String) -> Result<AppInfo> {
    let _ = path;
    Err(not_built())
}

#[tauri::command]
pub async fn brain_setup(path: String) -> Result<AppInfo> {
    let _ = path;
    Err(not_built())
}
