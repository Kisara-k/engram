//! Read-only questions to the index: search, connections, graph, health and links.

use super::Engine;
use crate::error::{AppError, Result};
use crate::index::{Connections, Graph, Health, SearchHit};

impl Engine {
    pub fn search(&self, query: &str, limit: Option<usize>) -> Result<Vec<SearchHit>> {
        self.with_ws(|ws| Ok(ws.index.search(query, limit.unwrap_or(30))))
    }

    pub fn connections(&self, path: &str) -> Result<Connections> {
        self.with_ws(|ws| {
            ws.index
                .connections(path)
                .ok_or_else(|| AppError::not_found(format!("{path} is not in the vault.")))
        })
    }

    pub fn graph(&self) -> Result<Graph> {
        self.with_ws(|ws| Ok(ws.index.graph()))
    }

    pub fn health(&self) -> Result<Health> {
        self.with_ws(|ws| Ok(ws.index.health()))
    }

    pub fn resolve_link(&self, target: &str, from: &str) -> Result<Option<String>> {
        self.with_ws(|ws| Ok(ws.index.resolve(target, from)))
    }
}
