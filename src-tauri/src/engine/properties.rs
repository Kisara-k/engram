//! Property changes.

use super::Engine;
use crate::changes::ChangeCtx;
use crate::error::{AppError, Result};
use crate::markdown::PropValue;
use crate::notes::NoteDoc;
use crate::props;
use crate::vault::stem_of;

impl Engine {
    /// Sets one top-level frontmatter key of the current file; `None` removes it. One history entry
    /// of its own, which the editor's next save does not extend.
    pub fn property_set(
        &self,
        ctx: &ChangeCtx,
        path: &str,
        key: &str,
        value: Option<PropValue>,
    ) -> Result<NoteDoc> {
        let note = stem_of(path);
        let text = match value {
            Some(_) => format!("Changed {key} in {note}"),
            None => format!("Removed {key} from {note}"),
        };
        self.grouped(ctx, &text, |ctx| {
            self.write(|ws| {
                let doc = ws.read(path)?;
                let content = props::set(&doc.content, key, value)?;
                if content == doc.content {
                    return Ok(doc);
                }
                ws.save(ctx, &doc.meta.path, &content, Some(&doc.hash))
            })
        })
    }
}

/// A property value as a model or a connected agent writes it: the JSON value alone, its type read from
/// it. `null` means remove.
pub fn plain_value(key: &str, value: &serde_json::Value) -> Result<Option<PropValue>> {
    use serde_json::Value;
    let unfit = || {
        AppError::invalid(format!(
            "\"{key}\" takes a text, a number, true or false, a list of texts, or null."
        ))
    };
    let dated = |text: &str, format: &str| chrono::NaiveDateTime::parse_from_str(text, format);
    Ok(Some(match value {
        Value::Null => return Ok(None),
        Value::Bool(b) => PropValue::Checkbox(*b),
        Value::Number(n) => PropValue::Number(n.as_f64().ok_or_else(unfit)?),
        Value::String(s) if chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok() => {
            PropValue::Date(s.clone())
        }
        Value::String(s) if dated(s, "%Y-%m-%dT%H:%M").is_ok() => PropValue::DateTime(s.clone()),
        Value::String(s) => PropValue::Text(s.clone()),
        Value::Array(items) => {
            let items = items
                .iter()
                .map(|i| i.as_str().map(str::to_string).ok_or_else(unfit))
                .collect::<Result<Vec<_>>>()?;
            if key == "tags" {
                PropValue::Tags(items)
            } else {
                PropValue::List(items)
            }
        }
        Value::Object(_) => return Err(unfit()),
    }))
}

/// An engine on a temporary vault with a real journal.
#[cfg(test)]
pub(super) mod testing {
    use crate::ai::model::Scripted;
    use crate::ai::model::Model;
    use crate::changes::{ChangeCtx, JournalLog};
    use crate::engine::{Engine, EventSink, HistoryQuery};
    use serde_json::Value;
    use std::fs;
    use std::sync::Arc;

    struct Silent;

    impl EventSink for Silent {
        fn emit(&self, _name: &str, _payload: Value) {}
    }

    pub struct Fixture {
        pub engine: Engine,
        vault: tempfile::TempDir,
        _config: tempfile::TempDir,
    }

    impl Fixture {
        pub async fn new(notes: &[(&str, &str)]) -> Fixture {
            Self::with(notes, |engine| engine).await
        }

        pub async fn with_model(notes: &[(&str, &str)], model: Arc<dyn Model>) -> Fixture {
            Self::with(notes, |engine| engine.with_model(model)).await
        }

        /// With the engine set up further before anything is open, as with a model.
        pub async fn with(
            notes: &[(&str, &str)],
            set_up: impl FnOnce(Engine) -> Engine,
        ) -> Fixture {
            let vault = tempfile::tempdir().unwrap();
            let config = tempfile::tempdir().unwrap();
            for (path, content) in notes {
                let path = vault.path().join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, content).unwrap();
            }
            let engine = Engine::new(
                config.path().to_path_buf(),
                "engram-property-test",
                Arc::new(Silent),
                Arc::new(JournalLog::new(config.path().to_path_buf())),
            );
            let engine = set_up(engine);
            engine
                .vault_open(&ctx(), vault.path().to_str().unwrap())
                .await
                .unwrap();
            Fixture {
                engine,
                vault,
                _config: config,
            }
        }

        pub fn read(&self, path: &str) -> String {
            fs::read_to_string(self.vault.path().join(path)).unwrap()
        }

        /// The texts of the history's requests and how many changes each holds, newest first.
        pub fn requests(&self) -> Vec<(i64, String, usize)> {
            self.engine
                .history_requests(100)
                .unwrap()
                .into_iter()
                .filter(|r| r.id.0 > 0)
                .map(|r| (r.id.0, r.text, r.changes))
                .collect()
        }

        pub fn changes(&self) -> usize {
            let all = self.engine.history_changes(&HistoryQuery::default());
            all.unwrap().into_iter().filter(|r| r.id.0 > 0).count()
        }
    }

    pub fn ctx() -> ChangeCtx {
        ChangeCtx::user("Edit")
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{Fixture, ctx};
    use crate::markdown::PropValue;

    const TYPED: &str = include_str!("../../../scripts/sample-vault/Typed properties.md");

    #[tokio::test]
    async fn props_each_change_is_one_history_entry_that_undoes_alone() {
        let f = Fixture::new(&[("T.md", TYPED)]).await;
        let e = &f.engine;
        let done = e
            .property_set(
                &ctx(),
                "T.md",
                "status",
                Some(PropValue::Text("done".into())),
            )
            .unwrap();
        assert_eq!(done.content, f.read("T.md"));
        assert_eq!(done.content, TYPED.replace("status: draft", "status: done"));
        e.property_set(&ctx(), "T.md", "count", None).unwrap();
        // The editor's next save does not join either entry.
        let saved = f.read("T.md") + "more\n";
        e.note_save(&ctx(), "T.md", &saved, None).unwrap();
        assert_eq!(f.changes(), 3);
        let requests = f.requests();
        let texts: Vec<&str> = requests.iter().map(|r| r.1.as_str()).collect();
        assert_eq!(texts, ["Removed count from T", "Changed status in T"]);

        let outcome = e.history_undo_request(&ctx(), requests[1].0).unwrap();
        assert!(outcome.conflicts.is_empty());
        assert_eq!(
            f.read("T.md"),
            saved.replace("status: done", "status: draft")
        );
    }

    #[tokio::test]
    async fn props_a_refused_or_empty_change_records_nothing() {
        let f = Fixture::new(&[("T.md", TYPED), ("B.md", "---\na: \"\n---\n")]).await;
        let e = &f.engine;
        let value = || Some(PropValue::Text("x".into()));
        for (path, key) in [("T.md", "nested"), ("B.md", "a")] {
            let err = e.property_set(&ctx(), path, key, value()).unwrap_err();
            assert_eq!(err.kind, "invalid");
        }
        let draft = Some(PropValue::Text("draft".into()));
        e.property_set(&ctx(), "T.md", "status", draft).unwrap();
        assert_eq!(f.read("T.md"), TYPED);
        assert_eq!(f.changes(), 0);
    }
}
