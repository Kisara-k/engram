//! The look of the window: theme-kit's operations as one command, its stylesheet before the first
//! paint, and the changes made elsewhere (another app, the Assistant, a file edited by hand).

use crate::engine::Engine;
use serde_json::{Value, json};
use tauri::utils::config::{Color, WindowConfig};
use tauri::{AppHandle, Emitter, Manager, State, Theme, WebviewWindow, WebviewWindowBuilder};
use theme_kit::{Store, service, watch};

/// Runs one of theme-kit's operations (`theme_kit::service`) and answers with the new state.
#[tauri::command(async)]
pub fn theme(engine: State<'_, Engine>, op: String, args: Option<Value>) -> Result<Value, String> {
    service::handle(&engine.look(), &op, &args.unwrap_or(Value::Null)).map_err(|e| e.to_string())
}

/// Puts the stylesheet into the page as soon as there is one to put it into.
fn first_style(store: &Store) -> String {
    let service::Css { css, version } = service::css(store);
    format!(
        "(() => {{
  const {{ css, version }} = {};
  const add = () => {{
    const root = document.documentElement;
    if (!root) return false;
    const style = document.createElement('style');
    style.id = 'theme-kit-css';
    style.dataset.version = version;
    style.textContent = css;
    (document.head ?? root).append(style);
    const mode = getComputedStyle(root).getPropertyValue('--t-mode').trim();
    root.dataset.theme = mode === 'light' ? 'light' : 'dark';
    return true;
  }};
  if (add()) return;
  const waiting = new MutationObserver(() => add() && waiting.disconnect());
  waiting.observe(document, {{ childList: true }});
}})()",
        json!({ "css": css, "version": version })
    )
}

/// What the window itself takes from the look: its zoom, and the colour behind the page, seen while
/// it loads and while the window is resized.
fn dress(window: &WebviewWindow, store: &Store) {
    let _ = window.set_zoom(service::zoom(store));
    let dark = !matches!(window.theme(), Ok(Theme::Light));
    if let Ok(colour) = service::background(store, dark).parse::<Color>() {
        let _ = window.set_background_color(Some(colour));
    }
}

/// Opens the window in its look. It shows only once its background has the right colour.
pub fn open_window(app: &AppHandle, config: &WindowConfig) -> tauri::Result<()> {
    let store = app.state::<Engine>().look();
    let window = WebviewWindowBuilder::from_config(app, config)?
        .visible(false)
        .initialization_script(first_style(&store))
        .build()?;
    dress(&window, &store);
    if config.visible {
        window.show()?;
        if config.focus {
            window.set_focus()?;
        }
    }
    let dressed = window.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::ThemeChanged(_) = event {
            dress(&dressed, &dressed.state::<Engine>().look());
        }
    });
    Ok(())
}

/// Tells the window about every change of the look, whoever made it.
pub fn follow_look(app: &AppHandle) {
    let (handle, store) = (app.clone(), app.state::<Engine>().look());
    let changed = store.clone();
    let started = watch::start(vec![store], move |_, version| {
        let _ = handle.emit("theme-version", version);
        if let Some(window) = handle.get_webview_window("main") {
            dress(&window, &changed);
        }
    });
    // Without it the window still follows its own changes, and reads the look again when focused.
    match started {
        Ok(watcher) => _ = app.manage(watcher),
        Err(e) => eprintln!("The look is not watched for changes: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_first_style_carries_the_stylesheet_as_data() {
        let dir = tempfile::tempdir().unwrap();
        let store = crate::look::open(dir.path());
        let script = first_style(&store);
        let service::Css { css, version } = service::css(&store);
        assert!(script.contains(&json!(css).to_string()));
        assert!(script.contains(&json!(version).to_string()));
        // The background is a colour the window takes.
        assert!(service::background(&store, true).parse::<Color>().is_ok());
    }
}
