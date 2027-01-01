//! The briefing with its kept notes, what is at hand while writing, and the upkeep proposal.

use crate::changes::ChangeCtx;
use crate::engine::{
    About, AtHand, Briefing, Engine, KeptSentence, Sentence, Since, Upkeep, UpkeepAction,
};
use crate::error::Result;
use tauri::State;

/// `ideas` reads a question's briefing again without asking a model, and `words` gives the first
/// look at a question by its words alone.
#[tauri::command]
pub async fn briefing(
    engine: State<'_, Engine>,
    about: About,
    ideas: Option<Vec<String>>,
    words: Option<bool>,
) -> Result<Briefing> {
    match about {
        About::Topic(topic) => engine.briefing_topic(&topic),
        About::Source(path) => engine.briefing_source(&path),
        About::Question(question) => match ideas {
            Some(ideas) => engine.briefing_ideas(&question, &ideas),
            None if words == Some(true) => engine.briefing_words(&question),
            None => engine.briefing_question(&question).await,
        },
    }
}

#[tauri::command]
pub async fn briefing_write(
    engine: State<'_, Engine>,
    title: String,
    paths: Vec<String>,
) -> Result<Vec<Sentence>> {
    engine.briefing_write(&title, &paths).await
}

#[tauri::command]
pub fn briefing_keep(
    engine: State<'_, Engine>,
    about: About,
    paths: Vec<String>,
    text: Vec<KeptSentence>,
) -> Result<String> {
    engine.briefing_keep(&ChangeCtx::user("Keep a briefing"), &about, &paths, &text)
}

#[tauri::command]
pub fn briefing_since(engine: State<'_, Engine>, path: String) -> Result<Since> {
    engine.briefing_since(&path)
}

#[tauri::command]
pub fn briefing_update(engine: State<'_, Engine>, path: String) -> Result<Option<i64>> {
    engine.briefing_update(&ChangeCtx::user("Update a briefing"), &path)
}

#[tauri::command]
pub fn at_hand(
    engine: State<'_, Engine>,
    path: String,
    text: String,
    linked: Vec<String>,
    hidden: Vec<String>,
) -> Result<Vec<AtHand>> {
    engine.at_hand(&path, &text, &linked, &hidden)
}

#[tauri::command]
pub async fn upkeep_propose(engine: State<'_, Engine>) -> Result<Upkeep> {
    engine.upkeep_propose().await
}

#[tauri::command]
pub fn upkeep_apply(engine: State<'_, Engine>, action: UpkeepAction) -> Result<i64> {
    engine.upkeep_apply(&ChangeCtx::user("Upkeep"), &action)
}
