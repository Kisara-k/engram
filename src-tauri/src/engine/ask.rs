//! Questions answered from the vault, and connection suggestions.

use super::Engine;
use crate::ai::ask::{self, Answer, Suggestion};
use crate::ai::model;
use crate::ai::readers;
use crate::changes::ChangeCtx;
use crate::error::{AppError, Result};
use crate::notes;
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
        let outcome = ask::answer(
            model,
            question,
            history,
            sources,
            sink,
            &self.writing_style(),
            cancel,
        )
        .await;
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
        let style = self.writing_style();
        let (request, candidates) = self.with_ws(|ws| ask::suggestion_request(ws, path, &style))?;
        let answered = self.inner.model.answer(model::ASSISTANT, request).await?;
        Ok(ask::parse_suggestions(&answered.text, &candidates))
    }

    /// Keeps an answer as a question note in `Questions/`, marked answered, as one request in the
    /// history. `used` are the paths of the notes the answer drew on. A note of the same name is
    /// left alone and the new one gets a number. Returns the new note's path.
    pub fn save_answer(
        &self,
        ctx: &ChangeCtx,
        question: &str,
        answer: &str,
        used: &[String],
    ) -> Result<String> {
        if answer.trim().is_empty() {
            return Err(AppError::invalid("There is no answer to save."));
        }
        let base = ask::question_name(question);
        let label = format!("Saved the answer to \"{base}\"");
        self.grouped(ctx, &label, |ctx| {
            self.write(|ws| {
                let links: Vec<String> = used
                    .iter()
                    .filter(|path| ws.index.get(path).is_some())
                    .map(|path| ws.index.link_text_for(path, "Questions/x.md"))
                    .collect();
                let mut name = base.clone();
                let mut n = 2;
                while ws.index.resolve(&name, "Questions/x.md").is_some()
                    || ws.vault.exists(&format!("Questions/{name}.md"))
                {
                    name = format!("{base} {n}");
                    n += 1;
                }
                let text = ask::question_note(question, answer, &links, &notes::today());
                ws.create(ctx, "Questions", &name, &text)
            })
        })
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
    use crate::changes::{ChangeCtx, JournalLog, NoLog};
    use crate::engine::EventSink;
    use crate::markdown::PropValue;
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
    async fn ask_answer_is_saved_as_an_answered_question_and_undone() {
        let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
        std::fs::write(dirs[1].path().join("Habits.md"), "Habits need a cue.").unwrap();
        let log = Arc::new(JournalLog::new(dirs[0].path().into()));
        let engine = Engine::new(
            dirs[0].path().into(),
            "test",
            Arc::new(Sink::default()),
            log,
        );
        engine
            .vault_open(&ChangeCtx::user("test"), dirs[1].path().to_str().unwrap())
            .await
            .unwrap();
        let user = ChangeCtx::user("Save answer");
        let used = ["Habits.md".to_string(), "Gone.md".to_string()];
        assert!(!dirs[1].path().join("Questions").exists());

        let path = engine
            .save_answer(&user, "What do habits need?", " A cue. [[Habits]] ", &used)
            .unwrap();
        assert_eq!(path, "Questions/What do habits need.md");
        let doc = engine.note_read(&path).unwrap();
        let today = notes::today();
        assert_eq!(
            doc.content,
            format!(
                "---\ntype: question\nanswered: true\ncreated: {today}\ntags: []\n---\n\
                 ## Answer\n\nA cue. [[Habits]]\n\n## Notes used\n\n- [[Habits]]\n"
            )
        );
        assert_eq!(doc.meta.kind, "question");
        let value = |key: &str| {
            let found = doc.properties.iter().find(|p| p.key == key);
            found.map(|p| p.value.clone())
        };
        assert_eq!(value("answered"), Some(PropValue::Checkbox(true)));
        assert_eq!(value("created"), Some(PropValue::Date(today)));
        assert_eq!(value("tags"), Some(PropValue::Tags(Vec::new())));

        // The same question again keeps the first note; a long one keeps all of its words.
        let again = engine
            .save_answer(&user, "What do habits need?", "Still a cue.", &[])
            .unwrap();
        assert_eq!(again, "Questions/What do habits need 2.md");
        let long = format!("Why: {}?", "habits ".repeat(20).trim());
        let kept = engine.save_answer(&user, &long, "Cues.", &[]).unwrap();
        let text = engine.note_read(&kept).unwrap().content;
        assert!(
            text.contains(&format!("\n> {long}\n\n## Answer\n")),
            "{text}"
        );
        assert!(engine.save_answer(&user, "Empty?", "  ", &[]).is_err());

        let saved = engine.history_requests(10).unwrap();
        assert_eq!(saved.len(), 3, "{saved:?}");
        let first = saved.last().unwrap();
        assert_eq!(first.text, "Saved the answer to \"What do habits need\"");
        engine
            .history_undo_request(&ChangeCtx::user("Undo"), first.id.0)
            .unwrap();
        assert!(!dirs[1].path().join(&path).exists());
        assert!(dirs[1].path().join(&again).exists());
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
