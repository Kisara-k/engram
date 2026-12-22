//! Questions answered from the vault, and connection suggestions.

use super::Engine;
use crate::ai::ask::{self, Answer, Suggestion};
use crate::ai::provider;
use crate::ai::readers;
use crate::error::Result;
use serde::Serialize;
use tokio_util::sync::CancellationToken;

/// The `ask-delta` payload.
#[derive(Serialize)]
struct AskDelta<'a> {
    id: &'a str,
    text: &'a str,
}

impl Engine {
    /// Answers from the vault; the text also arrives as `ask-delta` events while it is written.
    pub async fn ask(
        &self,
        id: &str,
        question: &str,
        history: &[(String, String)],
    ) -> Result<Answer> {
        let provider = self.provider()?;
        let sources = self.with_ws(|ws| Ok(ask::retrieve(ws, question, 8)))?;
        let cancel = CancellationToken::new();
        self.inner
            .asks
            .lock()
            .unwrap()
            .insert(id.to_string(), cancel.clone());
        let mut sink = |text: &str| self.emit("ask-delta", AskDelta { id, text });
        let outcome = ask::answer(&provider, question, history, sources, &mut sink, cancel).await;
        self.inner.asks.lock().unwrap().remove(id);
        outcome
    }

    pub fn ask_cancel(&self, id: &str) -> Result<()> {
        if let Some(cancel) = self.inner.asks.lock().unwrap().get(id) {
            cancel.cancel();
        }
        Ok(())
    }

    pub async fn suggest_connections(&self, path: &str) -> Result<Vec<Suggestion>> {
        let provider = self.provider()?;
        let (messages, candidates) = self.with_ws(|ws| ask::suggestion_request(ws, path))?;
        let answer = provider::complete(&provider, messages, &CancellationToken::new()).await?;
        Ok(ask::parse_suggestions(&answer, &candidates))
    }

    /// The file extensions a source may have.
    pub fn supported_sources(&self) -> Vec<&'static str> {
        readers::SUPPORTED.to_vec()
    }
}
