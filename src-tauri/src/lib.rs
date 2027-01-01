//! Engram: a second-brain desktop app over a plain Markdown vault. See docs/ARCHITECTURE.md.

mod ai;
mod assets;
mod board;
mod changes;
mod collections;
mod commands;
mod engine;
mod error;
mod index;
mod knowledge;
mod learned;
mod library;
mod lines;
mod link;
mod look;
mod markdown;
mod marks;
mod notes;
mod outside;
mod props;
mod requests;
mod settings;
mod taxonomy;
mod vault;
mod watch;

use commands::{capture, leave, show_main, tray};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Listener, Manager, RunEvent, WindowEvent};

/// Closing a window never ends the application by itself: the main one is asked first, for it may
/// hold unsaved text; the capture window hides itself (`commands::capture`).
fn hold_windows(app: &AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        let app = app.clone();
        main.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                leave::close(&app);
            }
        });
    }
}

/// A debug build is a dev profile whatever it was started as: with an identifier ending in `.dev`,
/// its settings, journals, webview data, single instance, shared folder and registration are all
/// apart from the owner's. A release build keeps the identifier it has.
fn profile_identifier(identifier: &str, debug: bool) -> String {
    if debug && !identifier.ends_with(".dev") {
        format!("{identifier}.dev")
    } else {
        identifier.to_string()
    }
}

/// The folder a dev profile must name for the files shared between apps (models, presets,
/// registrations), or nothing when the one it was given will do. It never keeps the owner's.
/// Keys stay in the one Windows Credential Manager entry.
fn dev_shared_dir(identifier: &str, set: Option<&Path>, appdata: Option<&Path>) -> Option<PathBuf> {
    if !identifier.ends_with(".dev") {
        return None;
    }
    let appdata = appdata?;
    let name = |p: &Path| {
        p.components()
            .collect::<PathBuf>()
            .to_string_lossy()
            .to_lowercase()
    };
    match set {
        Some(set) if name(set) != name(&appdata.join("Agentic")) => None,
        _ => Some(appdata.join("Agentic.dev")),
    }
}

/// Where theme-kit looks for presets instead of the owner's shared folder.
const PRESETS_DIR_ENV: &str = "AGENTIC_PRESETS_DIR";

fn use_dev_shared_dir(identifier: &str) {
    let var = |name| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let set = var(agent_kit::paths::SHARED_DIR_ENV);
    if let Some(dir) = dev_shared_dir(identifier, set.as_deref(), var("APPDATA").as_deref()) {
        // SAFETY: the first thing `run` does after reading the configuration, before the app or any
        // thread exists, so nothing reads the environment meanwhile.
        unsafe { std::env::set_var(agent_kit::paths::SHARED_DIR_ENV, dir) };
    }
    // The look's presets are shared between apps as well.
    if identifier.ends_with(".dev")
        && var(PRESETS_DIR_ENV).is_none()
        && let Some(shared) = agent_kit::paths::shared_dir()
    {
        // SAFETY: as above.
        unsafe { std::env::set_var(PRESETS_DIR_ENV, shared.join("presets")) };
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut context = tauri::generate_context!();
    let identifier = profile_identifier(&context.config().identifier, cfg!(debug_assertions));
    use_dev_shared_dir(&identifier);
    context.config_mut().identifier = identifier;
    if !link::shows_window(std::env::args_os()) {
        for window in &mut context.config_mut().app.windows {
            window.visible = false;
            window.focus = false;
        }
    }
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if link::asks_to_quit(&args) {
                return leave::quit(app);
            }
            if link::shows_window(&args) {
                show_main(app);
            }
            tray::take_files(app, args);
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol(assets::SCHEME, assets::protocol)
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let identifier = app.config().identifier.clone();
            let events = Arc::new(commands::WindowEvents(app.handle().clone()));
            let log = Arc::new(changes::JournalLog::new(config_dir.clone()));
            let engine = engine::Engine::new(config_dir, &identifier, events, log);
            app.manage(engine.clone());
            let window = app.handle().clone();
            let link = Arc::new(link::Link::new(
                engine.clone(),
                &identifier,
                agent_kit::paths::shared_dir(),
                Arc::new(move || show_main(&window)),
            ));
            app.manage(link.clone());
            app.manage(leave::Leaving::default());
            app.manage(tray::Waiting::default());
            app.manage(capture::Capture::default());
            for config in app.config().app.windows.clone() {
                // Made later, when nothing waits for it.
                if config.label != capture::WINDOW {
                    commands::open_window(app.handle(), &config)?;
                }
            }
            hold_windows(app.handle());
            commands::follow_look(app.handle());
            // Without it Engram works all the same; starting it again shows a hidden window.
            if let Err(e) = tray::tray(app.handle()) {
                eprintln!("The tray icon was not made: {e}");
            }
            tray::follow_requests(app.handle());
            tray::take_files(
                app.handle(),
                std::env::args_os()
                    .map(|a| a.to_string_lossy().into_owned())
                    .collect(),
            );
            capture::follow_shortcut(app.handle());
            capture::prepare(app.handle());
            // The switch can also change by an undo.
            let switched = link.clone();
            let shortcut = app.handle().clone();
            app.listen("settings-changed", move |_| {
                let app = shortcut.clone();
                std::thread::spawn(move || capture::follow_shortcut(&app));
                let link = switched.clone();
                tauri::async_runtime::spawn(async move { link.sync().await });
            });
            let handle = app.handle().clone();
            // Inside the async runtime, which the runner's task needs.
            tauri::async_runtime::spawn(async move {
                engine.start_requests();
                // A connected agent's first call should find the last vault open, window or not.
                let _ = engine.app_start().await;
                tray::say_what_waits(&handle);
                link.sync().await;
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_start,
            commands::brain_setup,
            commands::brain_move,
            commands::notes_list,
            commands::note_read,
            commands::note_section,
            commands::note_save,
            commands::note_create,
            commands::note_rename,
            commands::note_delete,
            commands::note_change,
            commands::note_append,
            commands::folder_create,
            commands::folder_rename,
            commands::folder_delete,
            commands::daily_note,
            commands::property_set,
            commands::properties_catalogue,
            commands::tags_tree,
            commands::tag_rename,
            commands::tag_rename_preview,
            commands::bulk_change,
            commands::item_read,
            commands::item_save,
            commands::item_create,
            commands::knowledge_page,
            commands::entries_list,
            commands::step_set,
            commands::step_add,
            commands::remember_keep,
            commands::remember_next,
            commands::remember_answer,
            commands::remember_question,
            commands::reading,
            commands::highlight_add,
            commands::highlight_remove,
            commands::idea_from_passage,
            commands::idea_title,
            commands::step_draft,
            commands::step_outcome,
            commands::step_asked,
            commands::revisit_answer,
            commands::revisit_unanswer,
            commands::briefing,
            commands::decisions_list,
            commands::decision_get,
            commands::decision_start,
            commands::decision_look_again,
            commands::decision_choose,
            commands::decision_turned_out,
            commands::decision_later,
            commands::briefing_write,
            commands::briefing_keep,
            commands::briefing_since,
            commands::briefing_update,
            commands::at_hand,
            commands::upkeep_propose,
            commands::upkeep_apply,
            commands::topic_items,
            commands::collection_query,
            commands::learned,
            commands::knowledge_home,
            commands::journal_add,
            commands::search,
            commands::library_search,
            commands::connections,
            commands::graph,
            commands::health,
            commands::resolve_link,
            commands::settings_set,
            commands::theme,
            commands::models_ui,
            commands::attach_text,
            commands::source_preview,
            commands::page_fetch,
            commands::page_discard,
            commands::tray::source_handed,
            commands::tray::send_to_get,
            commands::tray::send_to_set,
            commands::capture::capture_shortcut_problem,
            commands::capture::capture_shortcut_set,
            commands::capture::clipboard_offer,
            commands::capture::capture_hide,
            commands::leave::leave_heard,
            commands::leave::leave_go,
            commands::leave::leave_stay,
            commands::source_read,
            commands::review_get,
            commands::review_update,
            commands::review_gain,
            commands::review_passage,
            commands::review_apply,
            commands::review_discard,
            commands::review_reopen,
            commands::answer_save,
            commands::assistant_starters,
            commands::suggest_connections,
            commands::suggestion_decline,
            commands::tie_add,
            commands::tie_reason,
            commands::disagreements,
            commands::disagreement_settle,
            commands::idea_supersede,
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
            commands::request_follow_up,
            commands::requests_list,
            commands::request_get,
            commands::request_answer,
            commands::request_cancel,
            commands::request_retry,
            link::agent_status,
            link::agent_access_set,
        ])
        .build(context)
        .expect("error while running tauri application");
    // A running instance has taken the arguments and ended this process during `build`. Here there
    // is none; the window and the setup come only with `run`.
    if link::asks_to_quit(std::env::args_os()) {
        return;
    }
    app.run(|app, event| {
        if let RunEvent::Exit = event {
            // Clears the registration, so a connected agent knows Engram is closed.
            tauri::async_runtime::block_on(app.state::<Arc<link::Link>>().close());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A walk once ran a debug build under a name without `.dev` and rewrote the real registration.
    #[test]
    fn a_debug_build_never_takes_the_owners_shared_folder_or_name() {
        let appdata = Path::new("C:/Users/x/AppData/Roaming");
        let (real, dev) = (appdata.join("Agentic"), appdata.join("Agentic.dev"));
        for named in [
            "studio.engram.desktop",
            "studio.engram.desktop.walk3",
            "studio.engram.desktop.dev",
        ] {
            let identifier = profile_identifier(named, true);
            assert!(identifier.ends_with(".dev"), "{named}");
            for set in [
                None,
                Some(real.as_path()),
                Some(Path::new("c:/users/X/appdata/roaming/agentic/")),
            ] {
                assert_eq!(
                    dev_shared_dir(&identifier, set, Some(appdata)),
                    Some(dev.clone()),
                    "{named} {set:?}"
                );
            }
        }
        // A folder of a test's own is left in place.
        let own = Path::new("C:/tmp/shared");
        let identifier = profile_identifier("studio.engram.desktop", true);
        assert_eq!(dev_shared_dir(&identifier, Some(own), Some(appdata)), None);
        // The release build keeps its name and the owner's folder.
        let release = profile_identifier("studio.engram.desktop", false);
        assert_eq!(release, "studio.engram.desktop");
        assert_eq!(dev_shared_dir(&release, None, Some(appdata)), None);
    }
}
