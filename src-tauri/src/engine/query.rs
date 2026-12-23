//! Read-only questions to the index: search, connections, graph, health and links.

use super::Engine;
use crate::ai::readers;
use crate::collections::{self, CollectionResult, CollectionSpec};
use crate::error::{AppError, Result};
use crate::index::{Connections, Graph, Health, PropInfo, SearchHit, Section, TagNode};
use crate::knowledge::{self, PageContext, TopicItems};
use crate::library;
use crate::vault;
use std::path::PathBuf;

impl Engine {
    pub fn search(&self, query: &str, limit: Option<usize>) -> Result<Vec<SearchHit>> {
        self.with_ws(|ws| Ok(ws.index.search(query, limit.unwrap_or(30))))
    }

    pub fn connections(&self, path: &str) -> Result<Connections> {
        self.with_ws(|ws| {
            ws.index
                .connections(path)
                .ok_or_else(|| AppError::not_found(format!("{path} is not in your second brain.")))
        })
    }

    pub fn graph(&self) -> Result<Graph> {
        self.with_ws(|ws| Ok(ws.index.graph()))
    }

    /// Search among the reading copies of the library, which no other search reaches.
    pub fn library_search(&self, query: &str, limit: Option<usize>) -> Result<Vec<SearchHit>> {
        self.with_ws(|ws| Ok(ws.index.search_library(query, limit.unwrap_or(30))))
    }

    /// The file on disk of a kept original, so that the system can open it. Only a file of a type
    /// Engram reads, under the library's originals.
    pub fn original_file(&self, path: &str) -> Result<PathBuf> {
        let rel = vault::normalize_rel(path)?;
        let readable = rel.rsplit_once('.').is_some_and(|(_, ext)| {
            readers::SUPPORTED
                .iter()
                .any(|known| ext.eq_ignore_ascii_case(known))
        });
        let kept = rel
            .rsplit_once('/')
            .is_some_and(|(folder, _)| folder.eq_ignore_ascii_case(library::ORIGINALS));
        if !(kept && readable) {
            return Err(AppError::invalid("That is not a kept original."));
        }
        self.with_ws(|ws| {
            let file = ws.vault.abs(&rel)?;
            if file.is_file() {
                Ok(file)
            } else {
                Err(AppError::not_found("The original is no longer there."))
            }
        })
    }

    pub fn health(&self) -> Result<Health> {
        self.with_ws(|ws| Ok(ws.index.health()))
    }

    /// The text of a note, or of the heading section or block the anchor names.
    pub fn note_section(&self, path: &str, anchor: Option<&str>, limit: usize) -> Result<Section> {
        self.with_ws(|ws| {
            ws.index
                .section(path, anchor, limit)
                .ok_or_else(|| AppError::not_found(format!("{path} is not in your second brain.")))
        })
    }

    pub fn properties_catalogue(&self) -> Result<Vec<PropInfo>> {
        self.with_ws(|ws| Ok(ws.index.props_catalogue()))
    }

    pub fn tags_tree(&self) -> Result<Vec<TagNode>> {
        self.with_ws(|ws| Ok(ws.index.tag_tree()))
    }

    /// The sections of an item's page.
    pub fn knowledge_page(&self, path: &str) -> Result<PageContext> {
        self.with_ws(|ws| {
            knowledge::page(&ws.index, path)
                .ok_or_else(|| AppError::not_found(format!("{path} is not in your second brain.")))
        })
    }

    pub fn topic_items(&self, topic: &str) -> Result<Vec<TopicItems>> {
        self.with_ws(|ws| Ok(knowledge::topic_items(&ws.index, topic)))
    }

    /// The items of a kind or a topic with their cells, as the query asks.
    pub fn collection_query(&self, spec: &CollectionSpec) -> Result<CollectionResult> {
        self.with_ws(|ws| collections::query(&ws.index, spec))
    }

    pub fn resolve_link(&self, target: &str, from: &str) -> Result<Option<String>> {
        self.with_ws(|ws| match ws.index.resolve(target, from) {
            Some(path) => Ok(Some(path)),
            None => ws.vault.find_file(target, from),
        })
    }
}
