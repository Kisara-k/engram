//! The capture window: made once, then shown and hidden by a shortcut that works in every program,
//! on the monitor where the pointer is.

use crate::changes::ChangeCtx;
use crate::engine::{AppInfo, Engine};
use crate::error::{AppError, Result};
use crate::outside::{clipboard, shortcut};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use theme_kit::service;

/// Its label, also in `tauri.conf.json`.
pub const WINDOW: &str = "capture";
/// It is made when the main window has had time to show.
const MADE_AFTER: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Capture {
    making: Mutex<()>,
    shortcut: Mutex<Registered>,
}

#[derive(Default)]
struct Registered {
    /// The one Windows has accepted.
    held: Option<String>,
    /// Why the one in the settings is not held.
    refused: Option<String>,
}

fn made(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let _making = app.state::<Capture>().inner().making.lock().unwrap();
    if app.get_webview_window(WINDOW).is_none() {
        let config = app.config().app.windows.iter().find(|w| w.label == WINDOW);
        super::open_window(app, &config.cloned().ok_or(tauri::Error::WindowNotFound)?)?;
        if let Some(window) = app.get_webview_window(WINDOW) {
            let closed = window.clone();
            window.on_window_event(move |event| {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = closed.hide();
                }
            });
        }
    }
    app.get_webview_window(WINDOW)
        .ok_or(tauri::Error::WindowNotFound)
}

/// Makes the window ahead of its first use, so that it opens at once.
pub fn prepare(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(MADE_AFTER);
        if let Err(e) = made(&app) {
            eprintln!("The capture window was not made: {e}");
        }
    });
}

/// Where a window of `size` goes in an area: centred, in the upper third, never outside.
fn spot(area: (PhysicalPosition<i32>, PhysicalSize<u32>), size: PhysicalSize<u32>) -> (i32, i32) {
    let (at, room) = area;
    let free = |all: u32, own: u32| i32::try_from(all.saturating_sub(own)).unwrap_or(0);
    (
        at.x + free(room.width, size.width) / 2,
        at.y + free(room.height, size.height) / 3,
    )
}

/// Moves it to the monitor with the pointer, in the size the look's zoom asks for.
fn move_to_pointer(app: &AppHandle, window: &WebviewWindow) -> tauri::Result<()> {
    let pointer = app.cursor_position()?;
    let monitor = match app.monitor_from_point(pointer.x, pointer.y)? {
        Some(monitor) => Some(monitor),
        None => app.primary_monitor()?,
    };
    let config = app.config().app.windows.iter().find(|w| w.label == WINDOW);
    let (Some(monitor), Some(config)) = (monitor, config) else {
        return Ok(());
    };
    let scale = monitor.scale_factor() * service::zoom(&app.state::<Engine>().look());
    let area = monitor.work_area();
    let fit = |wanted: f64, room: u32| ((wanted * scale).round() as u32).min(room);
    let size = PhysicalSize::new(
        fit(config.width, area.size.width),
        fit(config.height, area.size.height),
    );
    let (x, y) = spot((area.position, area.size), size);
    // The place first: entering a monitor of another scale changes the size.
    window.set_position(PhysicalPosition::new(x, y))?;
    window.set_size(size)
}

/// Shows the window, or hides it when it is the one in front.
pub fn toggle(app: &AppHandle) {
    let app = app.clone();
    // Making a window from the main thread would wait for itself.
    std::thread::spawn(move || {
        let outcome = made(&app).and_then(|window| {
            if window.is_visible()? && window.is_focused()? {
                return window.hide();
            }
            if !window.is_visible()? {
                move_to_pointer(&app, &window)?;
            }
            window.show()?;
            window.set_focus()?;
            app.emit("capture-shown", ())
        });
        if let Err(e) = outcome {
            eprintln!("The capture window did not open: {e}");
        }
    });
}

/// Holds `wanted` instead of the shortcut held now, which stays when Windows refuses the new one.
fn hold(app: &AppHandle, wanted: &str) -> std::result::Result<(), String> {
    let capture = app.state::<Capture>();
    let before = {
        let registered = capture.shortcut.lock().unwrap();
        if registered.held.as_deref() == Some(wanted) {
            return Ok(());
        }
        registered.held.clone()
    };
    let shortcuts = app.global_shortcut();
    shortcuts
        .on_shortcut(shortcut::for_windows(wanted).as_str(), |app, _, event| {
            if event.state == ShortcutState::Pressed {
                toggle(app);
            }
        })
        .map_err(|e| shortcut::refusal(wanted, &e.to_string()))?;
    if let Some(before) = before {
        let _ = shortcuts.unregister(shortcut::for_windows(&before).as_str());
    }
    *capture.shortcut.lock().unwrap() = Registered {
        held: Some(wanted.to_string()),
        refused: None,
    };
    Ok(())
}

/// Holds the shortcut of the settings; at the start, and after a change that an undo made.
pub fn follow_shortcut(app: &AppHandle) {
    let Ok(settings) = app.state::<Engine>().settings() else {
        return;
    };
    let held = shortcut::checked(&settings.capture_shortcut)
        .map_err(|e| e.message)
        .and_then(|wanted| hold(app, &wanted));
    app.state::<Capture>().shortcut.lock().unwrap().refused = held.err();
}

/// Why the shortcut of the settings does not work; `None` when it does.
#[tauri::command(async)]
pub fn capture_shortcut_problem(capture: State<'_, Capture>) -> Option<String> {
    capture.shortcut.lock().unwrap().refused.clone()
}

#[tauri::command(async)]
pub fn capture_shortcut_set(
    app: AppHandle,
    engine: State<'_, Engine>,
    shortcut: String,
) -> Result<AppInfo> {
    let wanted = shortcut::checked(&shortcut)?;
    hold(&app, &wanted).map_err(AppError::invalid)?;
    let saved = engine.capture_shortcut_set(&ChangeCtx::user("Change settings"), &wanted);
    if saved.is_err() {
        follow_shortcut(&app);
    }
    saved
}

/// The clipboard's text, to be offered in the capture window. Nothing else is done with it.
#[tauri::command(async)]
pub fn clipboard_offer(window: WebviewWindow) -> Option<String> {
    let looking = window.label() == WINDOW && window.is_visible().unwrap_or(false);
    looking.then(clipboard::text).flatten()
}

#[tauri::command(async)]
pub fn capture_hide(app: AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_window_stays_on_its_monitor() {
        let size = PhysicalSize::new(600, 300);
        let left = (
            PhysicalPosition::new(-1920, 0),
            PhysicalSize::new(1920, 1080),
        );
        assert_eq!(spot(left, size), (-1260, 260));
        let small = (PhysicalPosition::new(100, 50), PhysicalSize::new(500, 200));
        assert_eq!(spot(small, size), (100, 50));
    }
}
