//! Tauri commands and the event sink: with `lib.rs`, the only code that knows Tauri. A command
//! converts its arguments and calls the engine.

mod ask;
mod health;
mod history;
mod models;
mod notes;
mod requests;
mod search;
mod settings;
mod source;
mod vault;

pub use ask::*;
pub use health::*;
pub use history::*;
pub use models::*;
pub use notes::*;
pub use requests::*;
pub use search::*;
pub use settings::*;
pub use source::*;
pub use vault::*;

use crate::engine::EventSink;
use tauri::{AppHandle, Emitter};

/// Sends the engine's events to the webview.
pub struct WindowEvents(pub AppHandle);

impl EventSink for WindowEvents {
    fn emit(&self, name: &str, payload: serde_json::Value) {
        let _ = self.0.emit(name, payload);
    }
}
