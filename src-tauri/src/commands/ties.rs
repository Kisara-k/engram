//! Connections with their reasons, what contradicts, and ideas that were replaced.

use crate::changes::ChangeCtx;
use crate::engine::{Disagreement, Engine, Outcome, TieSuggestions};
use crate::error::Result;
use crate::knowledge::{Relation, Strength};
use tauri::State;

#[tauri::command]
pub async fn suggest_connections(
    engine: State<'_, Engine>,
    path: String,
) -> Result<TieSuggestions> {
    engine.suggest_connections(&path).await
}

/// Keeps a suggestion from being made again for this item, or allows it again.
#[tauri::command]
pub fn suggestion_decline(
    engine: State<'_, Engine>,
    path: String,
    other: String,
    declined: bool,
) -> Result<()> {
    engine.suggestion_decline(&path, &other, declined)
}

#[tauri::command]
pub fn tie_add(
    engine: State<'_, Engine>,
    from: String,
    to: String,
    relation: Relation,
    strength: Strength,
    reason: String,
) -> Result<()> {
    engine.tie_add(
        &ChangeCtx::user("Connect"),
        &from,
        &to,
        relation,
        strength,
        &reason,
    )
}

/// Changes why a connection holds; empty words take the reason away.
#[tauri::command]
pub fn tie_reason(
    engine: State<'_, Engine>,
    from: String,
    to: String,
    relation: Relation,
    reason: String,
) -> Result<()> {
    engine.tie_reason(
        &ChangeCtx::user("Change reason"),
        &from,
        &to,
        relation,
        &reason,
    )
}

#[tauri::command]
pub fn disagreements(engine: State<'_, Engine>) -> Result<Vec<Disagreement>> {
    engine.disagreements()
}

/// Writes how two contradicting items stand. Returns the history request that undoes it.
#[tauri::command]
pub fn disagreement_settle(
    engine: State<'_, Engine>,
    one: String,
    other: String,
    outcome: Outcome,
) -> Result<i64> {
    engine.disagreement_settle(
        &ChangeCtx::user("Settle disagreement"),
        &one,
        &other,
        &outcome,
    )
}

/// Says which idea replaced this one, or that it stands again. Returns the history request that
/// undoes it.
#[tauri::command]
pub fn idea_supersede(
    engine: State<'_, Engine>,
    path: String,
    newer: Option<String>,
) -> Result<i64> {
    engine.idea_supersede(&ChangeCtx::user("Replace idea"), &path, newer.as_deref())
}
