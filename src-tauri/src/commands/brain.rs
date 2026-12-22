//! The one location: opening it at start, first-run setup and moving it.

use crate::changes::ChangeCtx;
use crate::engine::{AppInfo, Engine};
use crate::error::Result;
use tauri::State;

#[tauri::command]
pub async fn app_start(engine: State<'_, Engine>) -> Result<AppInfo> {
    engine.app_start().await
}

#[tauri::command]
pub async fn brain_setup(engine: State<'_, Engine>, path: String) -> Result<AppInfo> {
    engine.brain_setup(&path).await
}

/// Progress arrives as `brain-move` events, `{ done, total }`.
#[tauri::command]
pub async fn brain_move(engine: State<'_, Engine>, path: String) -> Result<AppInfo> {
    engine
        .brain_move(&ChangeCtx::user("Move the second brain"), path)
        .await
}
