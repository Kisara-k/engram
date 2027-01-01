//! What was learned lately, Home, and the capture line.

use super::{ItemRef, Kind};
use crate::changes::ChangeCtx;
use crate::engine::{Engine, Entry};
use crate::error::Result;
use crate::knowledge::{Revisit, Why};
use serde::Serialize;
use std::collections::BTreeMap;
use tauri::State;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Who {
    User,
    Assistant,
    Agent,
}

#[derive(Debug, Clone, Serialize)]
pub struct Learned {
    pub request: i64,
    pub title: String,
    /// Milliseconds since 1970, of the latest change counted.
    pub when: i64,
    pub who: Who,
    /// The source this request created.
    pub source: Option<ItemRef>,
    /// How many sources it created.
    pub sources: usize,
    pub new_ideas: usize,
    /// Notes that were there before and got text.
    pub added_to: Vec<ItemRef>,
    pub concepts: usize,
    /// Connection lines written.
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
    /// How many ideas a review has to be decided; `title` is then the source's name.
    pub ideas: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Home {
    pub waiting: Vec<Waiting>,
    /// Planned steps, at most three.
    pub trying: Vec<Entry>,
    /// The one step whose outcome may be asked today.
    pub ask: Option<Entry>,
    pub learned: Vec<Learned>,
    pub revisit: Vec<Revisit>,
    pub open_questions: Vec<ItemRef>,
    /// Holds every kind, also with a count of zero.
    pub counts: BTreeMap<Kind, usize>,
}

/// With a `path`: the requests that created or changed that source and its ideas.
#[tauri::command]
pub fn learned(
    engine: State<'_, Engine>,
    path: Option<String>,
    limit: usize,
) -> Result<Vec<Learned>> {
    engine.learned(path.as_deref(), limit)
}

#[tauri::command]
pub fn knowledge_home(engine: State<'_, Engine>) -> Result<Home> {
    engine.knowledge_home()
}

/// Home offered an idea: it was seen, or with `less` fewer offers for that reason are wanted.
#[tauri::command]
pub fn revisit_answer(engine: State<'_, Engine>, path: String, less: Option<Why>) -> Result<()> {
    engine.revisit_answer(&path, less)
}

#[tauri::command]
pub fn revisit_unanswer(engine: State<'_, Engine>, path: String) -> Result<()> {
    engine.revisit_unanswer(&path)
}

/// Appends a line to today's journal entry, creating it. Returns the entry's path.
#[tauri::command]
pub fn journal_add(engine: State<'_, Engine>, text: String) -> Result<String> {
    engine.journal_add(&ChangeCtx::user("Added to the journal"), &text)
}
