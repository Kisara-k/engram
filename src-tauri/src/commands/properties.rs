use crate::changes::ChangeCtx;
use crate::engine::Engine;
use crate::error::Result;
use crate::index::PropInfo;
use crate::markdown::PropValue;
use crate::notes::NoteDoc;
use tauri::State;

/// `value` null removes the property.
#[tauri::command]
pub fn property_set(
    engine: State<'_, Engine>,
    path: String,
    key: String,
    value: Option<PropValue>,
) -> Result<NoteDoc> {
    engine.property_set(&ChangeCtx::user("Change property"), &path, &key, value)
}

#[tauri::command]
pub fn properties_catalogue(engine: State<'_, Engine>) -> Result<Vec<PropInfo>> {
    engine.properties_catalogue()
}
