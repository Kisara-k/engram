//! Closing the window and quitting. The window writes what is still being typed and then says that
//! it may go; one that does not answer is not waited for.

use crate::engine::Engine;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

/// How long the window has to say that it heard. Writing may then take as long as it takes.
const HEARD_WITHIN: Duration = Duration::from_secs(4);

#[derive(Default)]
pub struct Leaving {
    asked: AtomicU64,
    heard: AtomicU64,
    /// Quitting was asked and is not settled.
    quitting: AtomicBool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    /// Tell the owner that Engram can stay, and let them choose.
    Ask,
    Hide,
    Quit,
}

impl Way {
    /// What closing the window does. Settings that cannot be read could not keep an answer either.
    fn on_close(keep: Result<Option<bool>, ()>) -> Way {
        match keep {
            Ok(None) => Way::Ask,
            Ok(Some(true)) => Way::Hide,
            Ok(Some(false)) | Err(()) => Way::Quit,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Way::Ask => "ask",
            Way::Hide => "hide",
            Way::Quit => "quit",
        }
    }
}

fn go(app: &AppHandle, quit: bool) {
    match app.get_webview_window("main") {
        Some(window) if !quit => _ = window.hide(),
        _ => app.exit(0),
    }
}

fn ask_window(app: &AppHandle, way: Way) {
    let number = app.state::<Leaving>().asked.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = app.emit("leaving", way.name());
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(HEARD_WITHIN);
        if app.state::<Leaving>().heard.load(Ordering::SeqCst) < number {
            go(&app, way != Way::Hide);
        }
    });
}

/// The owner closed the main window.
pub fn close(app: &AppHandle) {
    let settings = app.state::<Engine>().settings();
    let way = Way::on_close(settings.map(|s| s.keep_running).map_err(|_| ()));
    ask_window(app, way);
}

/// Ends Engram. Asked for a second time, it does not wait for the window.
pub fn quit(app: &AppHandle) {
    if app.state::<Leaving>().quitting.swap(true, Ordering::SeqCst) {
        app.exit(0);
    } else {
        ask_window(app, Way::Quit);
    }
}

/// The window takes care of it.
#[tauri::command]
pub fn leave_heard(leaving: State<'_, Leaving>) {
    leaving
        .heard
        .store(leaving.asked.load(Ordering::SeqCst), Ordering::SeqCst);
}

/// Everything is written: hides the window, or ends Engram.
#[tauri::command]
pub fn leave_go(app: AppHandle, quit: bool) {
    go(&app, quit);
}

/// The window stays, for something in it is not saved.
#[tauri::command]
pub fn leave_stay(app: AppHandle, leaving: State<'_, Leaving>) {
    leaving.quitting.store(false, Ordering::SeqCst);
    super::show_main(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_asks_once_and_then_does_as_told() {
        assert_eq!(Way::on_close(Ok(None)), Way::Ask);
        assert_eq!(Way::on_close(Ok(Some(true))), Way::Hide);
        assert_eq!(Way::on_close(Ok(Some(false))), Way::Quit);
        assert_eq!(Way::on_close(Err(())), Way::Quit);
    }
}
