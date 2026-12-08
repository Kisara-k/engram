//! File watcher on the vault folder. Debounced paths are handed to a callback; this module knows
//! nothing about the index or Tauri.

use crate::error::{AppError, Result};
use notify_debouncer_mini::{
    DebounceEventResult, DebouncedEventBatch, Debouncer, new_debouncer, notify::RecommendedWatcher,
    notify::RecursiveMode,
};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub type VaultWatcher = Debouncer<RecommendedWatcher>;

/// `on_change` gets the changed paths, or None when events were lost and everything must be rescanned.
pub fn watch(
    root: &Path,
    on_change: impl Fn(Option<Vec<PathBuf>>) + Send + 'static,
) -> Result<VaultWatcher> {
    let mut debouncer = new_debouncer(
        Duration::from_millis(350),
        move |result: DebounceEventResult| match result {
            Ok(DebouncedEventBatch::Events(events)) => {
                on_change(Some(events.into_iter().map(|e| e.path).collect()))
            }
            _ => on_change(None),
        },
    )
    .map_err(|e| AppError::new("io", format!("Changes on disk cannot be watched: {e}")))?;
    debouncer
        .watcher()
        .watch(root, RecursiveMode::Recursive)
        .map_err(|e| AppError::new("io", format!("Changes on disk cannot be watched: {e}")))?;
    Ok(debouncer)
}
