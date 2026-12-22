//! Engram: a second-brain desktop app over a plain Markdown vault. See docs/ARCHITECTURE.md.

mod ai;
mod changes;
mod commands;
mod engine;
mod error;
mod index;
mod markdown;
mod notes;
mod requests;
mod settings;
mod vault;
mod watch;

use std::sync::Arc;
use tauri::Manager;

/// Starts without showing the window, for a launch made on the user's behalf.
const BACKGROUND: &str = "--background";

/// The dev profile keeps the files shared between apps (models, presets) apart from the owner's.
/// Keys stay in the one Windows Credential Manager entry.
fn use_dev_shared_dir(identifier: &str) {
    let set = std::env::var_os(agent_kit::paths::SHARED_DIR_ENV).is_some_and(|v| !v.is_empty());
    if identifier.ends_with(".dev")
        && !set
        && let Some(appdata) = std::env::var_os("APPDATA")
    {
        let dir = std::path::Path::new(&appdata).join("Agentic.dev");
        // SAFETY: the first thing `run` does after reading the configuration, before the app or any
        // thread exists, so nothing reads the environment meanwhile.
        unsafe { std::env::set_var(agent_kit::paths::SHARED_DIR_ENV, dir) };
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut context = tauri::generate_context!();
    use_dev_shared_dir(&context.config().identifier);
    if std::env::args_os().any(|arg| arg == BACKGROUND) {
        for window in &mut context.config_mut().app.windows {
            window.visible = false;
            window.focus = false;
        }
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if args.iter().any(|arg| arg == BACKGROUND) {
                return;
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let identifier = app.config().identifier.clone();
            let events = Arc::new(commands::WindowEvents(app.handle().clone()));
            let log = Arc::new(changes::JournalLog::new(config_dir.clone()));
            let engine = engine::Engine::new(config_dir, &identifier, events, log);
            app.manage(engine.clone());
            // Inside the async runtime, which the runner's task needs.
            tauri::async_runtime::spawn(async move { engine.start_requests() });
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
            commands::models_ui,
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
            commands::history_requests,
            commands::history_changes,
            commands::history_versions,
            commands::history_undo_change,
            commands::history_undo_request,
            commands::history_undo_some,
            commands::history_restore,
            commands::history_resolve,
            commands::history_erase,
            commands::request_submit,
            commands::requests_list,
            commands::request_get,
            commands::request_answer,
            commands::request_cancel,
            commands::request_retry,
        ])
        .run(context)
        .expect("error while running tauri application");
}
