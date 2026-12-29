//! Engram outside its windows: the icon in the tray, the notification for finished work, and files
//! handed over by "Send to".

use super::{capture, leave};
use crate::engine::Engine;
use crate::error::Result;
use crate::outside::files::{self, Handed};
use crate::outside::notice::{Notices, TOGETHER};
use crate::outside::send_to;
use crate::requests::State as Progressed;
use serde::Deserialize;
use std::sync::Mutex;
use std::time::Instant;
use tauri::menu::MenuBuilder;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Listener, Manager, State};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::mpsc;

const TRAY: &str = "engram";

pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// The app's name as Windows shows it; a build beside the owner's has its own.
fn name(app: &AppHandle) -> String {
    let named = app.config().product_name.clone();
    named.unwrap_or_else(|| "Engram".into())
}

pub fn tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = MenuBuilder::new(app)
        .text("open", "Open")
        .text("capture", "Capture")
        .text("add_source", "Add a source")
        .separator()
        .text("quit", "Quit")
        .build()?;
    let mut tray = TrayIconBuilder::with_id(TRAY)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip(name(app))
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main(app),
            "capture" => capture::toggle(app),
            "add_source" => {
                show_main(app);
                hand_over(app, Handed::default());
            }
            "quit" => leave::quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// What the main window is to put into Add a source, kept until it asks: it may not be there yet.
#[derive(Default)]
pub struct Waiting(Mutex<Option<Handed>>);

fn hand_over(app: &AppHandle, handed: Handed) {
    let waiting = app.state::<Waiting>();
    let mut waiting = waiting.0.lock().unwrap();
    waiting.get_or_insert_default().join(handed);
    let _ = app.emit("source-handed", ());
}

/// Takes the files of a launch, if it brought some.
pub fn take_files(app: &AppHandle, args: Vec<String>) {
    if !args.iter().any(|a| a == files::ADD) {
        return;
    }
    let app = app.clone();
    // A file on a slow network drive must not hold the window up.
    std::thread::spawn(move || {
        if let Some(handed) = files::handed(&args, |p| p.is_file()) {
            hand_over(&app, handed);
        }
    });
}

/// What was handed over since the last call; `None` when Add a source was not asked for.
#[tauri::command]
pub fn source_handed(waiting: State<'_, Waiting>) -> Option<Handed> {
    waiting.0.lock().unwrap().take()
}

#[tauri::command(async)]
pub fn send_to_get(app: AppHandle) -> Result<bool> {
    send_to::is_on(&name(&app))
}

#[tauri::command(async)]
pub fn send_to_set(app: AppHandle, on: bool) -> Result<bool> {
    let name = name(&app);
    send_to::set(&name, on)?;
    send_to::is_on(&name)
}

#[derive(Deserialize)]
struct Changed {
    id: i64,
}

/// Follows the requests: the tray's tooltip says when one waits for the owner, and a notification
/// tells of finished work while Engram is not in front.
pub fn follow_requests(app: &AppHandle) {
    // The event may come while a lock is held, so it is only passed on.
    let (tell, mut told) = mpsc::unbounded_channel::<Option<i64>>();
    let changed = tell.clone();
    app.listen("requests-changed", move |event| {
        if let Ok(Changed { id }) = serde_json::from_str(event.payload()) {
            let _ = changed.send(Some(id));
        }
    });
    // Another location has other requests.
    app.listen("settings-changed", move |_| _ = tell.send(None));
    let clicked = app.clone();
    let _ = app.notification().on_action(move |action| {
        if action.action_id() == "tap" {
            show_main(&clicked);
            let _ = clicked.emit(
                "open-in-app",
                serde_json::json!({ "what": "request", "path": null }),
            );
        }
    });
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut notices = Notices::default();
        let mut due: Option<tokio::time::Instant> = None;
        loop {
            let wait = async {
                match due {
                    Some(at) => tokio::time::sleep_until(at).await,
                    None => std::future::pending().await,
                }
            };
            let id = tokio::select! {
                () = wait => {
                    due = None;
                    notify(&app, &mut notices);
                    continue;
                }
                id = told.recv() => id,
            };
            let Some(id) = id else { return };
            let progress = id.and_then(|id| {
                let progress = app.state::<Engine>().request_progress(id).ok()?;
                Some((id, progress))
            });
            if let Some((id, p)) = &progress
                && notices.saw(
                    *id,
                    p.state,
                    p.source,
                    is_away(&app),
                    &p.says,
                    Instant::now(),
                )
            {
                due = Some(tokio::time::Instant::now() + TOGETHER);
            }
            // Every step of a running request comes by here; none of them changes what waits.
            if progress.is_none_or(|(_, p)| p.state != Progressed::Running) {
                say_what_waits(&app);
            }
        }
    });
}

fn is_away(app: &AppHandle) -> bool {
    !app.webview_windows()
        .values()
        .any(|w| w.is_focused().unwrap_or(false))
}

fn notify(app: &AppHandle, notices: &mut Notices) {
    let Some(notice) = notices.take() else { return };
    let wanted = app
        .state::<Engine>()
        .settings()
        .is_ok_and(|s| s.notify_finished);
    if !wanted || !is_away(app) {
        return;
    }
    let shown = app
        .notification()
        .builder()
        .title(notice.title)
        .body(notice.body)
        .show();
    if let Err(e) = shown {
        eprintln!("The notification was not shown: {e}");
    }
}

pub fn say_what_waits(app: &AppHandle) {
    let name = name(app);
    let says = match app.state::<Engine>().something_waits() {
        true => format!("{name}: something waits for you"),
        false => name,
    };
    if let Some(tray) = app.tray_by_id(TRAY) {
        let _ = tray.set_tooltip(Some(says));
    }
}
