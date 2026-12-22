//! Questions answered from the vault, and connection suggestions.

use super::Engine;
use crate::ai::ask::{self, Answer, Suggestion};
use crate::ai::model;
use crate::ai::readers;
use crate::error::Result;
use serde::Serialize;
use std::sync::Arc;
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
        self.inner.model.available(model::ASSISTANT)?;
        let sources = self.with_ws(|ws| Ok(ask::retrieve(ws, question, 8)))?;
        let cancel = CancellationToken::new();
        self.inner
            .asks
            .lock()
            .unwrap()
            .insert(id.to_string(), cancel.clone());
        let (engine, asked) = (self.clone(), id.to_string());
        let sink =
            Arc::new(move |text: &str| engine.emit("ask-delta", AskDelta { id: &asked, text }));
        let model = self.inner.model.as_ref();
        let outcome = ask::answer(model, question, history, sources, sink, cancel).await;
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
        self.inner.model.available(model::ASSISTANT)?;
        let (request, candidates) = self.with_ws(|ws| ask::suggestion_request(ws, path))?;
        let answered = self.inner.model.answer(model::ASSISTANT, request).await?;
        Ok(ask::parse_suggestions(&answered.text, &candidates))
    }

    /// The file extensions a source may have.
    pub fn supported_sources(&self) -> Vec<&'static str> {
        readers::SUPPORTED.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::model::Scripted;
    use crate::changes::{ChangeCtx, NoLog};
    use crate::engine::EventSink;
    use serde_json::{Value, json};
    use std::sync::Mutex;

    #[derive(Default)]
    struct Sink(Mutex<Vec<(String, Value)>>);

    impl EventSink for Sink {
        fn emit(&self, name: &str, payload: Value) {
            self.0.lock().unwrap().push((name.to_string(), payload));
        }
    }

    async fn engine(model: Arc<Scripted>) -> (Engine, Arc<Sink>, [tempfile::TempDir; 2]) {
        let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
        std::fs::write(dirs[1].path().join("Habits.md"), "Habits need a cue.").unwrap();
        let events = Arc::new(Sink::default());
        let log = Arc::new(NoLog::default());
        let engine =
            Engine::new(dirs[0].path().into(), "test", events.clone(), log).with_model(model);
        let vault = dirs[1].path().to_str().unwrap();
        engine
            .vault_open(&ChangeCtx::user("test"), vault)
            .await
            .unwrap();
        (engine, events, dirs)
    }

    #[tokio::test]
    async fn ask_streams_deltas_from_the_assistant_task() {
        let model = Arc::new(Scripted::replying(vec![Ok("A cue. [[Habits]]".into())]));
        let (engine, events, _dirs) = engine(model.clone()).await;
        let answer = engine
            .ask("ask-1", "What do habits need?", &[])
            .await
            .unwrap();
        let deltas: Vec<Value> = events
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|(name, _)| name == "ask-delta")
            .map(|(_, payload)| payload.clone())
            .collect();
        assert_eq!(deltas[0]["id"], "ask-1");
        let text: String = deltas.iter().filter_map(|d| d["text"].as_str()).collect();
        assert_eq!(text, answer.answer);
        assert_eq!(model.request(0).task, "engram.assistant");
    }

    #[tokio::test]
    async fn ask_without_a_model_says_so_and_asks_nothing() {
        let model = Arc::new(Scripted {
            unavailable: Some(crate::error::AppError::new(
                "no_model",
                "No model is chosen for Assistant.",
            )),
            ..Default::default()
        });
        let (engine, _events, _dirs) = engine(model.clone()).await;
        let err = engine.ask("ask-1", "What?", &[]).await.unwrap_err();
        assert_eq!(err.kind, "no_model");
        assert!(model.requests.lock().unwrap().is_empty());
        let info = serde_json::to_value(engine.app_info().unwrap()).unwrap();
        assert_eq!(info["ai_ready"], json!(false));
    }
}
