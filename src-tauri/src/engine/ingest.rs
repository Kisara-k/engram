//! The job store of the replaced ingestion, for the two `engine_ingest_*` tests in `tests.rs` only.
//! Delete together with `ai/ingest.rs` and those tests.

use super::Engine;
use crate::ai::ingest::{self, ApplyReport, Proposal};
use crate::ai::readers::Section;
use crate::changes::ChangeCtx;
use crate::error::{AppError, Result};
use crate::notes;
use tokio_util::sync::CancellationToken;

#[allow(dead_code)]
pub(super) struct Job {
    pub(super) title: String,
    pub(super) author: Option<String>,
    pub(super) kind: String,
    pub(super) status: &'static str,
    pub(super) total: usize,
    pub(super) sections: Vec<ingest::SectionResult>,
    pub(super) sections_text: Vec<Section>,
    pub(super) cancel: CancellationToken,
}

impl Engine {
    pub fn ingest_get(&self, job_id: &str) -> Result<()> {
        let jobs = self.inner.jobs.lock().unwrap();
        jobs.get(job_id)
            .map(|_| ())
            .ok_or_else(|| AppError::not_found("That ingestion no longer exists."))
    }

    pub fn ingest_apply(
        &self,
        ctx: &ChangeCtx,
        job_id: &str,
        proposal: &Proposal,
    ) -> Result<ApplyReport> {
        let sections_text = self.inner.jobs.lock().unwrap()[job_id]
            .sections_text
            .clone();
        let report = self.grouped(ctx, &format!("Added {}", proposal.title), |ctx| {
            self.write(|ws| ingest::apply(ws, ctx, &sections_text, proposal, &notes::today()))
        })?;
        self.inner.jobs.lock().unwrap().remove(job_id);
        Ok(report)
    }
}
