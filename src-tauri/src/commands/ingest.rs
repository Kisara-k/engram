use crate::ai::ingest::{ApplyReport, Proposal};
use crate::changes::ChangeCtx;
use crate::engine::{DocOutline, Engine, IngestRequest, JobView};
use crate::error::Result;
use tauri::State;

#[tauri::command]
pub async fn ingest_preview(
    engine: State<'_, Engine>,
    path: Option<String>,
    title: Option<String>,
    text: Option<String>,
) -> Result<DocOutline> {
    engine.ingest_preview(path, title, text).await
}

#[tauri::command]
pub async fn ingest_start(engine: State<'_, Engine>, request: IngestRequest) -> Result<JobView> {
    engine.ingest_start(request).await
}

#[tauri::command]
pub fn ingest_get(engine: State<'_, Engine>, job_id: String) -> Result<JobView> {
    engine.ingest_get(&job_id)
}

#[tauri::command]
pub fn ingest_cancel(engine: State<'_, Engine>, job_id: String) -> Result<()> {
    engine.ingest_cancel(&job_id)
}

#[tauri::command]
pub fn ingest_discard(engine: State<'_, Engine>, job_id: String) -> Result<()> {
    engine.ingest_discard(&job_id)
}

#[tauri::command]
pub fn ingest_apply(
    engine: State<'_, Engine>,
    job_id: String,
    proposal: Proposal,
) -> Result<ApplyReport> {
    engine.ingest_apply(&ChangeCtx::user("Add source"), &job_id, &proposal)
}
