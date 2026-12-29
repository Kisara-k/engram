//! What the tray and the notifications ask of the saved requests.

use super::Engine;
use crate::error::Result;
use crate::requests::State;

/// A request as a notification needs it.
pub struct Progress {
    pub state: State,
    pub source: bool,
    /// What came of it, else what was asked.
    pub says: String,
}

impl Engine {
    pub fn request_progress(&self, id: i64) -> Result<Progress> {
        let request = self.request_store()?.get(id)?;
        let source = request.options.is_source() || self.source_pending(id)?;
        let failure = request.error.map(|e| e.message);
        let asked = request.user_words.trim().lines().next().unwrap_or_default();
        Ok(Progress {
            state: request.state,
            source,
            says: failure
                .or(request.summary)
                .unwrap_or_else(|| asked.to_string()),
        })
    }

    /// Whether a request of the open second brain waits for a review or an answer.
    pub fn something_waits(&self) -> bool {
        let Some(vault) = self.open_vault() else {
            return false;
        };
        self.request_store()
            .and_then(|store| store.list(&vault, usize::MAX))
            .is_ok_and(|all| {
                all.iter()
                    .any(|r| matches!(r.state, State::NeedsReview | State::NeedsAnswer))
            })
    }
}
