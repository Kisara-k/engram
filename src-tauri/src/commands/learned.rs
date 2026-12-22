//! What was learned lately, Home, and the capture line. The types are the frozen interface; the
//! bodies are X3's.
#![allow(dead_code)] // X3 builds these types.

use super::{IdeaRef, ItemRef, Kind};
use crate::engine::not_built;
use crate::error::Result;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Who {
    User,
    Assistant,
    Franziska,
}

#[derive(Debug, Clone, Serialize)]
pub struct Learned {
    pub request: i64,
    pub title: String,
    pub when: i64,
    pub who: Who,
    pub source: Option<ItemRef>,
    pub new_ideas: usize,
    pub added_to: Vec<ItemRef>,
    pub concepts: usize,
    pub connections: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WaitingFor {
    Review,
    Question,
}

#[derive(Debug, Clone, Serialize)]
pub struct Waiting {
    pub request: i64,
    pub title: String,
    pub what: WaitingFor,
    pub review: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Home {
    pub waiting: Vec<Waiting>,
    pub learned: Vec<Learned>,
    pub revisit: Vec<IdeaRef>,
    pub open_questions: Vec<ItemRef>,
    /// Holds every kind, also with a count of zero.
    pub counts: BTreeMap<Kind, usize>,
}

/// With a `path`: the requests that created or changed that source and its ideas.
#[tauri::command]
pub fn learned(path: Option<String>, limit: usize) -> Result<Vec<Learned>> {
    let _ = (path, limit);
    Err(not_built())
}

#[tauri::command]
pub fn knowledge_home() -> Result<Home> {
    Err(not_built())
}

/// Appends a line to today's journal entry, creating it. Returns the entry's path.
#[tauri::command]
pub fn journal_add(text: String) -> Result<String> {
    let _ = text;
    Err(not_built())
}
