//! Tauri commands and the event sink: with `lib.rs`, the only code that knows Tauri. A command
//! converts its arguments and calls the engine.

mod ask;
mod brain;
mod briefing;
mod bulk;
pub mod capture;
mod collections;
mod decide;
mod entries;
mod health;
mod history;
mod items;
mod knowledge;
mod learned;
pub mod leave;
mod models;
mod notes;
mod properties;
mod reader;
mod remember;
mod requests;
mod search;
mod settings;
mod source;
mod tags;
mod theme;
mod ties;
pub mod tray;

pub use ask::*;
pub use brain::*;
pub use briefing::*;
pub use bulk::*;
pub use collections::*;
pub use decide::*;
pub use entries::*;
pub use health::*;
pub use history::*;
pub use items::*;
pub use knowledge::*;
pub use learned::*;
pub use models::*;
pub use notes::*;
pub use properties::*;
pub use reader::*;
pub use remember::*;
pub use requests::*;
pub use search::*;
pub use settings::*;
pub use source::*;
pub use tags::*;
pub use theme::*;
pub use ties::*;
pub use tray::show_main;

use crate::engine::EventSink;
use tauri::{AppHandle, Emitter};

/// Sends the engine's events to the webview.
pub struct WindowEvents(pub AppHandle);

impl EventSink for WindowEvents {
    fn emit(&self, name: &str, payload: serde_json::Value) {
        let _ = self.0.emit(name, payload);
    }
}
