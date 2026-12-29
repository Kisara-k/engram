//! Engram as a guest in Windows: what it is started with, the shortcut that opens the capture
//! window, what the clipboard offers, when finished work is told, and its entry in "Send to".
//! Knows nothing of Tauri; `commands` connects it.

pub mod clipboard;
pub mod files;
pub mod notice;
pub mod send_to;
pub mod shortcut;
