//! The briefing and the upkeep proposal.

use crate::changes::ChangeCtx;
use crate::engine::{Briefing, Engine, Upkeep, UpkeepAction};
use crate::error::{AppError, Result};
use tauri::State;

#[tauri::command]
pub async fn briefing(
    engine: State<'_, Engine>,
    topic: Option<String>,
    question: Option<String>,
    ideas: Option<Vec<String>>,
) -> Result<Briefing> {
    match (topic, question) {
        (Some(topic), _) => engine.briefing_topic(&topic),
        (None, Some(question)) => match ideas {
            Some(ideas) => engine.briefing_ideas(&question, &ideas),
            None => engine.briefing_question(&question).await,
        },
        (None, None) => Err(AppError::invalid("Choose a topic or ask a question.")),
    }
}

#[tauri::command]
pub async fn upkeep_propose(engine: State<'_, Engine>) -> Result<Upkeep> {
    engine.upkeep_propose().await
}

#[tauri::command]
pub fn upkeep_apply(engine: State<'_, Engine>, action: UpkeepAction) -> Result<i64> {
    engine.upkeep_apply(&ChangeCtx::user("Upkeep"), &action)
}
