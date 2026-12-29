//! What was read of a source: how many ideas each section gave, and reading one section again for
//! ideas the reader does not have yet. The text comes from the library, for the file is not kept.

use super::Engine;
use super::source::{SourceJob, open_in};
use crate::ai::source::{Doc, LibraryCopy, SectionRead};
use crate::error::{AppError, Result};
use crate::index::NoteRec;
use crate::knowledge;
use crate::library::Layout;
use crate::markdown::{self, PropValue};
use crate::notes::Workspace;
use crate::requests::Deeper;
use crate::vault;
use serde::Serialize;
use std::collections::HashSet;

/// One section of a reading copy.
#[derive(Debug, Clone, Serialize)]
pub struct ReadSection {
    /// The reading copy, and the position of the section in it.
    pub text: String,
    pub at: usize,
    pub title: String,
    pub words: usize,
    /// Ideas in the second brain that name a passage of it.
    pub ideas: usize,
    /// Ideas found when it was read; `None` when that is not known for this section alone.
    pub found: Option<usize>,
    /// Why it could not be read.
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SourceRead {
    pub sections: Vec<ReadSection>,
    /// Ideas of the source that name no passage of these sections.
    pub unplaced: usize,
}

fn text_prop(rec: &NoteRec, key: &str) -> String {
    match rec.prop(key) {
        Some(PropValue::Text(text)) => text.clone(),
        _ => String::new(),
    }
}

fn one_line(title: &str) -> String {
    title.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The ideas of a source, by path.
fn ideas_of(ws: &Workspace, source: &str) -> Vec<String> {
    let mut all = ws.index.source_ideas();
    all.remove(source).into_iter().flatten().collect()
}

impl Engine {
    /// What was read of a source, by section.
    pub fn source_read(&self, path: &str) -> Result<SourceRead> {
        let (mut out, wholes, vault) = self.with_ws(|ws| {
            let page = knowledge::page(&ws.index, path).ok_or_else(|| {
                AppError::not_found(format!("{path} is not in your second brain."))
            })?;
            let ideas = ideas_of(ws, path);
            // (reading copy, block) of every passage an idea names, with the idea.
            let mut passages: Vec<(usize, String, u32)> = Vec::new();
            for (i, rec) in ideas.iter().enumerate() {
                let Some(rec) = ws.index.get(rec) else {
                    continue;
                };
                for (source, links) in ws.index.sources_of(rec) {
                    if source.path != path {
                        continue;
                    }
                    for link in links {
                        let place = knowledge::passage(&ws.index, link, &rec.path);
                        let block = place.anchor.trim_start_matches("^p").parse();
                        if let (Some(text), Ok(block)) = (place.path, block) {
                            passages.push((i, text, block));
                        }
                    }
                }
            }
            let mut out = SourceRead::default();
            let mut wholes = Vec::new();
            let mut placed: HashSet<usize> = HashSet::new();
            for text in page.texts.iter().map(|t| &t.path) {
                let Some(rec) = ws.index.get(text) else {
                    continue;
                };
                let content = ws.vault.read(text)?;
                let (sections, layout) = Layout::of_copy(markdown::body(&content));
                for (at, (title, _)) in sections.iter().enumerate() {
                    let named: HashSet<usize> = passages
                        .iter()
                        .filter(|(_, of, n)| {
                            of == text && layout.block(*n).is_some_and(|b| b.section == at)
                        })
                        .map(|(idea, _, _)| *idea)
                        .collect();
                    let blocks = layout.blocks().filter(|b| b.section == at);
                    out.sections.push(ReadSection {
                        text: text.clone(),
                        at,
                        title: title.clone(),
                        words: blocks.map(|b| b.text.split_whitespace().count()).sum(),
                        ideas: named.len(),
                        found: None,
                        error: None,
                    });
                    placed.extend(named);
                    wholes.push(text_prop(rec, "whole"));
                }
            }
            out.unplaced = ideas.len() - placed.len();
            Ok((out, wholes, ws.vault.root().display().to_string()))
        })?;
        for read in self.reports_of(&vault, &wholes)? {
            let title = one_line(&read.title);
            for (section, whole) in out.sections.iter_mut().zip(&wholes) {
                if *whole == read.whole && section.title == title {
                    // Read again, a section gives what it gives beyond the first time.
                    *section.found.get_or_insert_default() += read.found;
                    section.error.clone_from(&read.error);
                }
            }
        }
        Ok(out)
    }

    /// What the saved reviews say of the texts with these fingerprints, the oldest first.
    fn reports_of(&self, vault: &str, wholes: &[String]) -> Result<Vec<SectionRead>> {
        let wholes: HashSet<&String> = wholes.iter().filter(|w| !w.is_empty()).collect();
        if wholes.is_empty() {
            return Ok(Vec::new());
        }
        let store = self.request_store()?;
        let mut out = Vec::new();
        for request in store.list(vault, usize::MAX)?.into_iter().rev() {
            // Looked for in the saved words first: a review is large and most are of other sources.
            let ours = |data: &String| wholes.iter().any(|whole| data.contains(*whole));
            if request.review_ref.is_none() && request.options.deeper.is_none()
                || !store.review(request.id)?.as_ref().is_some_and(ours)
            {
                continue;
            }
            let report = self
                .source_job(request.id)?
                .and_then(|job| job.review)
                .and_then(|review| review.report);
            out.extend(report.into_iter().flat_map(|r| r.read));
        }
        out.retain(|read| wholes.contains(&read.whole));
        Ok(out)
    }

    /// Keeps one section of a reading copy as the job of a request that looks for more in it.
    pub(crate) fn source_prepare_deeper(
        &self,
        id: i64,
        deeper: &Deeper,
        instruction: String,
        skip: bool,
    ) -> Result<()> {
        let request = self.request_store()?.get(id)?;
        let doc = self.with_ws(|ws| {
            open_in(ws, &request.vault)?;
            let gone = || AppError::not_found("This text is no longer in the library.");
            let rec = ws.index.get(&deeper.text).filter(|r| r.is_library());
            let rec = rec.ok_or_else(gone)?;
            let source = ws.index.get(&deeper.source).filter(|r| r.kind == "source");
            let source = source
                .ok_or_else(|| AppError::not_found("This source is no longer in your notes."))?;
            let content = ws.vault.read(&rec.path)?;
            let (sections, _) = Layout::of_copy(markdown::body(&content));
            if deeper.at >= sections.len() {
                return Err(AppError::invalid("The text no longer has this section."));
            }
            let kind = Some(text_prop(source, "kind")).filter(|kind| !kind.is_empty());
            let mut doc = Doc::new(
                vault::stem_of(&source.path).to_string(),
                Some(text_prop(source, "author")).filter(|author| !author.is_empty()),
                kind.unwrap_or_else(|| "article".into()),
                Vec::new(),
            );
            doc.sections = sections;
            doc.read = vec![deeper.at];
            doc.copy = Some(LibraryCopy {
                path: rec.path.clone(),
                source: source.path.clone(),
                whole: text_prop(rec, "whole"),
                held: ideas_of(ws, &source.path),
            });
            Ok(doc)
        })?;
        self.save_source_job(
            id,
            &SourceJob {
                instruction,
                docs: vec![doc],
                doc: None,
                skip,
                review: None,
            },
        )
    }
}
