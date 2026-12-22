//! The ingestion jobs: read a source, extract proposals in the background, apply what was reviewed.

use super::Engine;
use crate::ai::ingest::{self, ApplyReport, Proposal, SectionResult};
use crate::ai::model;
use crate::ai::readers::{self, Section};
use crate::changes::ChangeCtx;
use crate::error::{AppError, Result};
use crate::notes;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tokio_util::sync::CancellationToken;

pub(super) struct Job {
    pub(super) title: String,
    pub(super) author: Option<String>,
    pub(super) kind: String,
    pub(super) status: &'static str,
    pub(super) total: usize,
    pub(super) sections: Vec<SectionResult>,
    pub(super) sections_text: Vec<Section>,
    pub(super) cancel: CancellationToken,
}

/// Also the `ingest-progress` payload.
#[derive(Serialize, Clone)]
pub struct JobView {
    id: String,
    title: String,
    status: &'static str,
    total: usize,
    done: usize,
    proposal: Proposal,
}

#[derive(Serialize)]
struct SectionOutline {
    title: String,
    words: usize,
}

#[derive(Serialize)]
pub struct DocOutline {
    doc_id: String,
    title: String,
    author: Option<String>,
    kind: String,
    sections: Vec<SectionOutline>,
}

#[derive(Deserialize)]
pub struct IngestRequest {
    doc_id: String,
    sections: Vec<usize>,
    title: String,
    author: Option<String>,
    kind: String,
    guidance: Option<String>,
}

fn job_view(id: &str, job: &Job) -> JobView {
    JobView {
        id: id.to_string(),
        title: job.title.clone(),
        status: job.status,
        total: job.total,
        done: job.sections.len(),
        proposal: Proposal {
            title: job.title.clone(),
            author: job.author.clone(),
            kind: job.kind.clone(),
            sections: job.sections.clone(),
        },
    }
}

fn no_job() -> AppError {
    AppError::not_found("That ingestion no longer exists.")
}

impl Engine {
    /// Reads a source (a picked file, or pasted text) and returns its outline to choose from.
    pub async fn ingest_preview(
        &self,
        path: Option<String>,
        title: Option<String>,
        text: Option<String>,
    ) -> Result<DocOutline> {
        let doc = match (path, text) {
            (Some(path), _) => {
                tokio::task::spawn_blocking(move || readers::read_file(Path::new(&path)))
                    .await
                    .map_err(|e| {
                        AppError::new("io", format!("The file could not be read: {e}"))
                    })??
            }
            (None, Some(text)) if !text.trim().is_empty() => {
                readers::from_text(title.as_deref().unwrap_or(""), &text)
            }
            _ => return Err(AppError::invalid("Choose a file or paste some text.")),
        };
        let outline = DocOutline {
            doc_id: self.next_id("doc"),
            title: doc.title.clone(),
            author: doc.author.clone(),
            kind: doc.kind.clone(),
            sections: doc
                .sections
                .iter()
                .map(|s| SectionOutline {
                    title: s.title.clone(),
                    words: s.text.split_whitespace().count(),
                })
                .collect(),
        };
        let mut docs = self.inner.docs.lock().unwrap();
        docs.clear();
        docs.insert(outline.doc_id.clone(), doc);
        Ok(outline)
    }

    /// Starts extraction in the background. Progress arrives as `ingest-progress` events carrying
    /// the job. Must be called inside a Tokio runtime.
    pub async fn ingest_start(&self, request: IngestRequest) -> Result<JobView> {
        self.inner.model.available(model::ADD_SOURCE)?;
        let model = self.inner.model.clone();
        self.with_ws(|_| Ok(()))?;
        let doc = self
            .inner
            .docs
            .lock()
            .unwrap()
            .get(&request.doc_id)
            .cloned()
            .ok_or_else(|| AppError::not_found("That source is no longer loaded. Add it again."))?;
        let mut picked: Vec<Section> = request
            .sections
            .iter()
            .filter_map(|i| doc.sections.get(*i).cloned())
            .collect();
        if picked.is_empty() {
            return Err(AppError::invalid("Choose at least one section."));
        }
        let title = if request.title.trim().is_empty() {
            doc.title.clone()
        } else {
            request.title.trim().to_string()
        };
        // Section titles are headings in the source note; keep them distinct and non-empty.
        for (i, section) in picked.iter_mut().enumerate() {
            if section.title.trim().is_empty() {
                section.title = format!("Section {}", i + 1);
            }
        }
        let id = self.next_id("job");
        let cancel = CancellationToken::new();
        let job = Job {
            title: title.clone(),
            author: request.author.filter(|a| !a.trim().is_empty()),
            kind: request.kind,
            status: "running",
            total: picked.len(),
            sections: Vec::new(),
            sections_text: picked.clone(),
            cancel: cancel.clone(),
        };
        let view = job_view(&id, &job);
        self.inner.jobs.lock().unwrap().insert(id.clone(), job);

        let (engine, guidance, job_id) = (self.clone(), request.guidance.unwrap_or_default(), id);
        tokio::spawn(async move {
            let context = |text: &str| {
                engine
                    .with_ws(|ws| Ok(ingest::context_for(&ws.index, text)))
                    .unwrap_or_default()
            };
            let model = model.as_ref();
            let (title, guidance, cancel, context) = (&title, &guidance, &cancel, &context);
            let mut results = futures_util::stream::iter(picked.into_iter().enumerate())
                .map(|(i, section)| async move {
                    (
                        i,
                        ingest::extract_section(model, title, &section, context, guidance, cancel)
                            .await,
                    )
                })
                .buffer_unordered(3);
            let mut finished: Vec<(usize, SectionResult)> = Vec::new();
            let mut cancelled = false;
            while let Some((i, outcome)) = results.next().await {
                match outcome {
                    Ok(result) => finished.push((i, result)),
                    Err(_) => cancelled = true,
                }
                finished.sort_by_key(|(i, _)| *i);
                let mut guard = engine.inner.jobs.lock().unwrap();
                let Some(job) = guard.get_mut(&job_id) else {
                    return;
                };
                job.sections = finished.iter().map(|(_, r)| r.clone()).collect();
                engine.emit("ingest-progress", job_view(&job_id, job));
            }
            let mut guard = engine.inner.jobs.lock().unwrap();
            if let Some(job) = guard.get_mut(&job_id) {
                job.status = if cancelled { "cancelled" } else { "done" };
                engine.emit("ingest-progress", job_view(&job_id, job));
            }
        });
        Ok(view)
    }

    pub fn ingest_get(&self, job_id: &str) -> Result<JobView> {
        let jobs = self.inner.jobs.lock().unwrap();
        jobs.get(job_id)
            .map(|job| job_view(job_id, job))
            .ok_or_else(no_job)
    }

    pub fn ingest_cancel(&self, job_id: &str) -> Result<()> {
        if let Some(job) = self.inner.jobs.lock().unwrap().get(job_id) {
            job.cancel.cancel();
        }
        Ok(())
    }

    pub fn ingest_discard(&self, job_id: &str) -> Result<()> {
        if let Some(job) = self.inner.jobs.lock().unwrap().remove(job_id) {
            job.cancel.cancel();
        }
        Ok(())
    }

    /// Writes the reviewed proposal. The job is kept when writing fails, so nothing reviewed is
    /// lost.
    pub fn ingest_apply(
        &self,
        ctx: &ChangeCtx,
        job_id: &str,
        proposal: &Proposal,
    ) -> Result<ApplyReport> {
        let sections_text = {
            let jobs = self.inner.jobs.lock().unwrap();
            let job = jobs.get(job_id).ok_or_else(no_job)?;
            if job.status == "running" {
                return Err(AppError::invalid(
                    "Wait until extraction has finished, or stop it first.",
                ));
            }
            job.sections_text.clone()
        };
        let report = self.grouped(ctx, &format!("Added {}", proposal.title), |ctx| {
            self.write(|ws| ingest::apply(ws, ctx, &sections_text, proposal, &notes::today()))
        })?;
        self.inner.jobs.lock().unwrap().remove(job_id);
        Ok(report)
    }
}
