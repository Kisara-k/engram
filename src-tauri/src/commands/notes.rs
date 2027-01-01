use crate::changes::ChangeCtx;
use crate::engine::{Engine, Listing};
use crate::error::Result;
use crate::index::Section;
use crate::notes::{NoteDoc, RenameReport};
use tauri::State;

#[tauri::command]
pub fn notes_list(engine: State<'_, Engine>) -> Result<Listing> {
    engine.notes_list()
}

#[tauri::command]
pub fn note_read(engine: State<'_, Engine>, path: String) -> Result<NoteDoc> {
    engine.note_read(&path)
}

/// `limit` is the most characters of text to return.
#[tauri::command]
pub fn note_section(
    engine: State<'_, Engine>,
    path: String,
    anchor: Option<String>,
    limit: usize,
) -> Result<Section> {
    engine.note_section(&path, anchor.as_deref(), limit)
}

#[tauri::command]
pub fn note_save(
    engine: State<'_, Engine>,
    path: String,
    content: String,
    base_hash: Option<String>,
) -> Result<NoteDoc> {
    engine.note_save(
        &ChangeCtx::user("Save note"),
        &path,
        &content,
        base_hash.as_deref(),
    )
}

#[tauri::command]
pub fn note_create(
    engine: State<'_, Engine>,
    folder: String,
    name: String,
    template: Option<String>,
    content: Option<String>,
) -> Result<String> {
    engine.note_create(
        &ChangeCtx::user("Create note"),
        &folder,
        &name,
        template.as_deref(),
        content,
    )
}

#[tauri::command]
pub fn note_rename(engine: State<'_, Engine>, from: String, to: String) -> Result<RenameReport> {
    engine.note_rename(&ChangeCtx::user("Rename note"), &from, &to)
}

/// Changes a note's text outside its editor, as a request of its own. Returns its number, to undo it.
#[tauri::command]
pub fn note_change(
    engine: State<'_, Engine>,
    path: String,
    content: String,
    base_hash: String,
    text: String,
) -> Result<Option<i64>> {
    engine.note_change(&ChangeCtx::user(&text), &path, &content, &base_hash, &text)
}

/// Returns the number of the request, to undo it.
#[tauri::command]
pub fn note_delete(engine: State<'_, Engine>, path: String) -> Result<Option<i64>> {
    engine.note_delete(&ChangeCtx::user("Delete note"), &path)
}

#[tauri::command]
pub fn note_append(engine: State<'_, Engine>, path: String, text: String) -> Result<()> {
    engine.note_append(&ChangeCtx::user("Add to note"), &path, &text)
}

#[tauri::command]
pub fn folder_create(engine: State<'_, Engine>, path: String) -> Result<()> {
    engine.folder_create(&ChangeCtx::user("Create folder"), &path)
}

#[tauri::command]
pub fn folder_rename(engine: State<'_, Engine>, from: String, to: String) -> Result<()> {
    engine.folder_rename(&ChangeCtx::user("Rename folder"), &from, &to)
}

#[tauri::command]
pub fn folder_delete(engine: State<'_, Engine>, path: String) -> Result<()> {
    engine.folder_delete(&ChangeCtx::user("Delete folder"), &path)
}

#[tauri::command]
pub fn daily_note(engine: State<'_, Engine>) -> Result<String> {
    engine.daily_note(&ChangeCtx::user("Open today's note"))
}
