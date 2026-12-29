use crate::engine::Engine;
use crate::error::Result;
use crate::requests::{NewRequest, Options, RequestView};
use tauri::State;

/// A request typed by the user: their words are the instruction.
#[tauri::command]
pub fn request_submit(
    engine: State<'_, Engine>,
    text: String,
    files: Option<Vec<String>>,
    options: Option<Options>,
) -> Result<RequestView> {
    engine.request_submit(NewRequest {
        text,
        files: files.unwrap_or_default(),
        options: options.unwrap_or_default(),
        ..NewRequest::default()
    })
}

/// Goes on with a finished request: the reply is answered with what was said before.
#[tauri::command]
pub fn request_follow_up(engine: State<'_, Engine>, id: i64, text: String) -> Result<RequestView> {
    engine.request_follow_up(
        id,
        NewRequest {
            text,
            ..NewRequest::default()
        },
    )
}

#[tauri::command]
pub fn requests_list(engine: State<'_, Engine>, limit: usize) -> Result<Vec<RequestView>> {
    engine.requests_list(limit)
}

#[tauri::command]
pub fn request_get(engine: State<'_, Engine>, id: i64) -> Result<RequestView> {
    engine.request_get(id)
}

#[tauri::command]
pub fn request_answer(
    engine: State<'_, Engine>,
    id: i64,
    question_id: String,
    answer: String,
) -> Result<RequestView> {
    engine.request_answer(id, &question_id, &answer)
}

#[tauri::command]
pub fn request_cancel(engine: State<'_, Engine>, id: i64) -> Result<RequestView> {
    engine.request_cancel(id)
}

#[tauri::command]
pub fn request_retry(engine: State<'_, Engine>, id: i64) -> Result<RequestView> {
    engine.request_retry(id)
}
