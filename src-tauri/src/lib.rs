//! Engram: a second-brain desktop app over a plain Markdown vault. See docs/ARCHITECTURE.md.

mod ai;
mod commands;
mod error;
mod index;
mod markdown;
mod notes;
mod settings;
mod vault;
mod watch;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let identifier = app.config().identifier.clone();
            app.manage(commands::AppState::new(config_dir, &identifier));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_start,
            commands::vault_open,
            commands::vault_create,
            commands::vault_close,
            commands::notes_list,
            commands::note_read,
            commands::note_save,
            commands::note_create,
            commands::note_rename,
            commands::note_delete,
            commands::note_append,
            commands::folder_create,
            commands::folder_rename,
            commands::folder_delete,
            commands::daily_note,
            commands::search,
            commands::connections,
            commands::graph,
            commands::health,
            commands::resolve_link,
            commands::settings_set,
            commands::provider_set_key,
            commands::provider_test,
            commands::ingest_preview,
            commands::ingest_start,
            commands::ingest_get,
            commands::ingest_cancel,
            commands::ingest_discard,
            commands::ingest_apply,
            commands::ask,
            commands::ask_cancel,
            commands::suggest_connections,
            commands::supported_sources,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
