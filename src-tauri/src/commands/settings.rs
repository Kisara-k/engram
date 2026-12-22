use crate::changes::ChangeCtx;
use crate::engine::{AppInfo, Engine, SettingsPatch};
use crate::error::Result;
use tauri::State;

#[tauri::command]
pub fn settings_set(engine: State<'_, Engine>, patch: SettingsPatch) -> Result<AppInfo> {
    engine.settings_set(&ChangeCtx::user("Change settings"), patch)
}

#[tauri::command]
pub fn provider_set_key(engine: State<'_, Engine>, key: String) -> Result<AppInfo> {
    engine.provider_set_key(&key)
}

#[tauri::command]
pub async fn provider_test(engine: State<'_, Engine>, base_url: String) -> Result<Vec<String>> {
    engine.provider_test(&base_url).await
}
