use crate::changes::ChangeCtx;
use crate::engine::Engine;
use crate::error::Result;
use crate::notes::ItemDoc;
use crate::vault::ItemKind;
use tauri::State;

#[tauri::command]
pub fn item_read(engine: State<'_, Engine>, path: String) -> Result<ItemDoc> {
    engine.item_read(&path)
}

#[tauri::command]
pub fn item_save(
    engine: State<'_, Engine>,
    path: String,
    content: String,
    base_hash: Option<String>,
    label: Option<String>,
) -> Result<ItemDoc> {
    engine.item_save(
        &ChangeCtx::user(label.as_deref().unwrap_or("Save file")),
        &path,
        &content,
        base_hash.as_deref(),
        label.as_deref(),
    )
}

#[tauri::command]
pub fn item_create(
    engine: State<'_, Engine>,
    folder: String,
    name: String,
    kind: ItemKind,
    content: Option<String>,
) -> Result<String> {
    engine.item_create(
        &ChangeCtx::user("Create file"),
        &folder,
        &name,
        kind,
        content.as_deref(),
    )
}
