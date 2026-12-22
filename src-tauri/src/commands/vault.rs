use crate::changes::ChangeCtx;
use crate::engine::{AppInfo, Engine};
use crate::error::Result;
use tauri::State;

#[tauri::command]
pub async fn app_start(engine: State<'_, Engine>) -> Result<AppInfo> {
    engine.app_start().await
}

#[tauri::command]
pub async fn vault_open(engine: State<'_, Engine>, path: String) -> Result<AppInfo> {
    engine
        .vault_open(&ChangeCtx::user("Open vault"), &path)
        .await
}

#[tauri::command]
pub async fn vault_create(engine: State<'_, Engine>, path: String) -> Result<AppInfo> {
    engine
        .vault_create(&ChangeCtx::user("Create vault"), &path)
        .await
}

#[tauri::command]
pub fn vault_close(engine: State<'_, Engine>) -> Result<AppInfo> {
    engine.vault_close(&ChangeCtx::user("Close vault"))
}
