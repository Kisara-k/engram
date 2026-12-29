use crate::changes::ChangeCtx;
use crate::engine::{Engine, TagPreview, TagRename};
use crate::error::Result;
use crate::index::TagNode;
use tauri::State;

#[tauri::command]
pub fn tags_tree(engine: State<'_, Engine>) -> Result<Vec<TagNode>> {
    engine.tags_tree()
}

/// The items a rename would change, before anything does.
#[tauri::command]
pub fn tag_rename_preview(
    engine: State<'_, Engine>,
    from: String,
    to: String,
) -> Result<TagPreview> {
    engine.tag_rename_preview(&from, &to)
}

#[tauri::command(async)]
pub fn tag_rename(engine: State<'_, Engine>, from: String, to: String) -> Result<TagRename> {
    engine.tag_rename(&ChangeCtx::user("Rename tag"), &from, &to)
}
