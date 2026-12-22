use crate::changes::ChangeCtx;
use crate::engine::{BaseDef, Engine, ViewDef, ViewResult, ViewSource};
use crate::error::Result;
use crate::notes::ItemDoc;
use tauri::State;

#[tauri::command]
pub fn view_def(engine: State<'_, Engine>, path: String) -> Result<BaseDef> {
    engine.view_def(&path)
}

#[tauri::command]
pub fn view_query(
    engine: State<'_, Engine>,
    path: String,
    view: usize,
    def: Option<ViewDef>,
) -> Result<ViewResult> {
    engine.view_query(&path, view, def)
}

#[tauri::command]
pub fn view_save(
    engine: State<'_, Engine>,
    path: String,
    def: BaseDef,
    base_hash: Option<String>,
) -> Result<ItemDoc> {
    engine.view_save(
        &ChangeCtx::user("Change view"),
        &path,
        def,
        base_hash.as_deref(),
    )
}

#[tauri::command]
pub fn view_create_from(engine: State<'_, Engine>, source: ViewSource) -> Result<String> {
    engine.view_create_from(&ChangeCtx::user("Create view"), source)
}
