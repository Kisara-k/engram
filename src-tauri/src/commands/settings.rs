use crate::changes::ChangeCtx;
use crate::engine::{AppInfo, Engine, SettingsPatch};
use crate::error::Result;
use tauri::State;

#[tauri::command]
pub fn settings_set(engine: State<'_, Engine>, patch: SettingsPatch) -> Result<AppInfo> {
    engine.settings_set(&ChangeCtx::user("Change settings"), patch)
}
