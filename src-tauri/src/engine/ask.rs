//! Answers kept as notes, questions to start with, and connection suggestions.

use super::Engine;
use crate::ai::ask::{self, Kept, Suggestion};
use crate::ai::model;
use crate::changes::ChangeCtx;
use crate::error::{AppError, Result};
use crate::notes;

impl Engine {
    /// Up to three questions to start with, from the owner's topics and open questions. No model is
    /// used.
    pub fn assistant_starters(&self) -> Result<Vec<String>> {
        self.with_ws(|ws| Ok(ask::starters(&ws.index)))
    }

    pub async fn suggest_connections(&self, path: &str) -> Result<Vec<Suggestion>> {
        self.inner.model.available(model::ASSISTANT)?;
        let (request, candidates) = self.with_ws(|ws| ask::suggestion_request(ws, path))?;
        let answered = self.inner.model.answer(model::ASSISTANT, request).await?;
        Ok(ask::parse_suggestions(&answered.text, &candidates))
    }

    /// Keeps an answer as a question note in `Questions/`, marked answered, as one request in the
    /// history. A note of the same name is
    /// left alone and the new one gets a number. Returns the new note's path and that request.
    pub(super) fn save_answer(
        &self,
        ctx: &ChangeCtx,
        kept: &Kept,
    ) -> Result<(String, Option<i64>)> {
        if kept.answer.trim().is_empty() {
            return Err(AppError::invalid("There is no answer to save."));
        }
        let base = ask::question_name(kept.question);
        let label = format!("Saved the answer to \"{base}\"");
        self.grouped(ctx, &label, |ctx| {
            self.write(|ws| {
                let links: Vec<String> = kept
                    .used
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
                let text = ask::question_note(kept, &links, &notes::today());
                Ok((ws.create(ctx, "Questions", &name, &text)?, ctx.request))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::JournalLog;
    use crate::engine::EventSink;
    use crate::markdown::PropValue;
    use serde_json::Value;
    use std::sync::Arc;

    struct Sink;

    impl EventSink for Sink {
        fn emit(&self, _name: &str, _payload: Value) {}
    }

    fn kept<'a>(question: &'a str, answer: &'a str, used: &'a [String]) -> Kept<'a> {
        Kept {
            question,
            answer,
            used,
            ..Kept::default()
        }
    }

    #[tokio::test]
    async fn ask_answer_is_saved_as_an_answered_question_and_undone() {
        let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
        std::fs::write(dirs[1].path().join("Habits.md"), "Habits need a cue.").unwrap();
        let log = Arc::new(JournalLog::new(dirs[0].path().into()));
        let engine = Engine::new(dirs[0].path().into(), "test", Arc::new(Sink), log);
        engine
            .vault_open(&ChangeCtx::user("test"), dirs[1].path().to_str().unwrap())
            .await
            .unwrap();
        let user = ChangeCtx::user("Save answer");
        let used = ["Habits.md".to_string(), "Gone.md".to_string()];
        assert!(!dirs[1].path().join("Questions").exists());

        let (path, _) = engine
            .save_answer(
                &user,
                &kept("What do habits need?", " A cue. [[Habits]] ", &used),
            )
            .unwrap();
        assert_eq!(path, "Questions/What do habits need.md");
        let doc = engine.note_read(&path).unwrap();
        let today = notes::today();
        assert_eq!(
            doc.content,
            format!(
                "---\ntype: question\nanswered: true\nwritten_by: Engram\ncreated: {today}\ntags: []\n---\n\
                 ## Answer\n\nA cue. [[Habits]]\n\n*Written by Engram on {today}. It is an \
                 answer, not evidence.*\n\n## Notes used\n\n- [[Habits]]\n"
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
        let (again, _) = engine
            .save_answer(&user, &kept("What do habits need?", "Still a cue.", &[]))
            .unwrap();
        assert_eq!(again, "Questions/What do habits need 2.md");
        let long = format!("Why: {}?", "habits ".repeat(20).trim());
        let (whole, _) = engine
            .save_answer(&user, &kept(&long, "Cues.", &[]))
            .unwrap();
        let text = engine.note_read(&whole).unwrap().content;
        assert!(
            text.contains(&format!("\n> {long}\n\n## Answer\n")),
            "{text}"
        );
        assert!(
            engine
                .save_answer(&user, &kept("Empty?", "  ", &[]))
                .is_err()
        );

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
}
