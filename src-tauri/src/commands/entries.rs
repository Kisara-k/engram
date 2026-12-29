//! Action steps and evidence.

use crate::changes::ChangeCtx;
use crate::engine::{Engine, Entry, EntryQuery, StepDraft};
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

/// A step worded as "When ..., I will ..."; null when no model could.
#[tauri::command]
pub async fn step_draft(
    engine: State<'_, Engine>,
    path: String,
    text: String,
) -> Result<Option<StepDraft>> {
    engine.step_draft(&path, &text).await
}

/// Marks a step done and keeps what came of it under its idea.
#[tauri::command]
pub fn step_outcome(
    engine: State<'_, Engine>,
    path: String,
    line: usize,
    expected: String,
    worked: bool,
    said: String,
) -> Result<()> {
    let ctx = ChangeCtx::user("Keep what came of a step");
    engine.step_outcome(&ctx, &path, line, &expected, worked, &said)
}

/// The question what came of a step was shown, or answered with "not yet".
#[tauri::command]
pub fn step_asked(
    engine: State<'_, Engine>,
    path: String,
    text: String,
    not_yet: bool,
) -> Result<()> {
    engine.step_asked(&path, &text, not_yet)
}

#[tauri::command]
pub fn step_add(engine: State<'_, Engine>, path: String, text: String) -> Result<()> {
    engine.step_add(&ChangeCtx::user("Add action step"), &path, &text)
}
