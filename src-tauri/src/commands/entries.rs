//! Action steps and evidence.

use crate::changes::ChangeCtx;
use crate::engine::{Engine, Entry, EntryQuery};
use crate::error::Result;
use crate::lines::StepState;
use tauri::State;

#[tauri::command]
pub fn entries_list(engine: State<'_, Engine>, query: EntryQuery) -> Result<Vec<Entry>> {
    engine.entries(&query)
}

#[tauri::command]
pub fn step_set(
    engine: State<'_, Engine>,
    path: String,
    line: usize,
    expected: String,
    state: Option<StepState>,
    text: Option<String>,
) -> Result<String> {
    engine.step_set(
        &ChangeCtx::user("Change action step"),
        &path,
        line,
        &expected,
        state,
        text.as_deref(),
    )
}

#[tauri::command]
pub fn step_add(engine: State<'_, Engine>, path: String, text: String) -> Result<()> {
    engine.step_add(&ChangeCtx::user("Add action step"), &path, &text)
}
