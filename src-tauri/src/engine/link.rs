//! What the connection for agents needs from the engine beyond what the UI's commands use:
//! follow-ups, its settings changes as one history request, copies of the files it hands over,
//! the switch that allows the connection, and the place where saved reviews will be read.

use super::{Engine, SettingsPatch};
use crate::changes::{ChangeCtx, Origin};
use crate::error::{AppError, Result};
use crate::requests::{NewRequest, Options, RequestView, Requester, Review, State};
use agent_kit::connect::caller;
use agent_kit::history::{RequestId, RequestState};
use serde_json::Value;
use std::path::Path;

/// Where the files handed over with a request are copied to, inside the config folder.
pub(super) const FILES: &str = "request-files";

impl Engine {
    pub fn has_vault(&self) -> bool {
        self.inner.workspace.lock().unwrap().is_some()
    }

    /// Turns the connection for agents on or off. Only Engram's own window does this.
    pub fn agent_access_set(&self, ctx: &ChangeCtx, allowed: bool) -> Result<()> {
        self.update_settings(ctx, |s| s.agent_access = allowed)
    }

    /// Changes settings for a connected agent as one history request, and returns the id of the change;
    /// `None` when nothing differed.
    pub fn settings_set_for_agent(&self, text: &str, patch: SettingsPatch) -> Result<Option<i64>> {
        let journal = self
            .inner
            .log
            .history()
            .ok_or_else(|| AppError::new("history", "No history is kept."))?
            .app()?;
        let id = journal.begin_request(Origin::Agent(caller()), text)?.0;
        let ctx = ChangeCtx {
            request: Some(-id),
            origin: Origin::Agent(caller()),
            label: "Change settings".into(),
            depends_on: None,
        };
        let outcome = self.settings_set(&ctx, patch);
        let state = match &outcome {
            Ok(_) => RequestState::Done,
            Err(e) => RequestState::Stopped(e.message.clone()),
        };
        journal.set_request_state(RequestId(id), state)?;
        self.history_changed();
        outcome?;
        let changes = self.history_changes(&super::HistoryQuery {
            request: Some(-id),
            ..Default::default()
        })?;
        Ok(changes.first().map(|c| c.id.0))
    }

    /// Copies files into the config folder, so a request keeps them whatever happens to the
    /// originals.
    pub fn keep_request_files(&self, paths: &[String]) -> Result<Vec<String>> {
        for path in paths {
            let path = Path::new(path);
            if !path.is_absolute() || !path.is_file() {
                return Err(AppError::invalid(format!(
                    "{} is not a file with a full path.",
                    path.display()
                )));
            }
        }
        let batch = chrono::Utc::now().format("%Y%m%d%H%M%S%f").to_string();
        let mut kept = Vec::new();
        for path in paths {
            // A folder each, so that two files of one name do not meet.
            let dir = self
                .inner
                .config_dir
                .join(FILES)
                .join(format!("{batch}-{}", self.next_id("f")));
            std::fs::create_dir_all(&dir)?;
            let name = Path::new(path).file_name().unwrap_or_default();
            let copy = dir.join(name);
            std::fs::copy(path, &copy)?;
            kept.push(copy.display().to_string());
        }
        Ok(kept)
    }

    /// Adds to an earlier request. A finished or stopped one is taken up again, a waiting one is
    /// extended, and one being carried out is followed by a new request that says what it follows.
    pub fn request_follow_up(
        &self,
        id: i64,
        text: &str,
        user_words: &str,
        files: Vec<String>,
        options: Options,
    ) -> Result<RequestView> {
        let text = text.trim();
        if text.is_empty() {
            return Err(AppError::invalid("Say what to add."));
        }
        let earlier = self.request_get(id)?;
        if earlier.state == State::NeedsReview {
            return Err(AppError::invalid(
                "This request waits for its review. Open the review in Engram to change or save it.",
            ));
        }
        // A source that was added is finished: more about it is a request of its own.
        let added = earlier.state == State::Done && self.source_pending(id)?;
        let extended = self.request_update(id, |r| {
            if r.state == State::Running || added {
                return Ok(false);
            }
            r.text
                .push_str(&format!("\n\nFollow-up, said after the above: {text}"));
            r.user_words.push('\n');
            r.user_words.push_str(user_words);
            r.files.extend(files.iter().cloned());
            if options.review != Review::Auto {
                r.options.review = options.review;
            }
            if options.preset.is_some() {
                r.options.preset.clone_from(&options.preset);
            }
            if matches!(r.state, State::Done | State::Failed | State::Cancelled) {
                r.state = State::Waiting;
                r.summary = None;
                r.answer = None;
                r.notes_used.clear();
                r.error = None;
            }
            Ok(true)
        })?;
        if extended.1 {
            self.inner.requests.wake.notify_one();
            return self.request_get(id);
        }
        self.request_submit(NewRequest {
            text: format!(
                "A follow-up to an earlier request, which is carried out before this one.\n\
                 The earlier request: {}\n\nThe follow-up: {text}",
                earlier.text
            ),
            user_words: Some(user_words.to_string()),
            origin: Requester::Agent(caller()),
            files,
            options,
        })
    }

    /// A saved review in full, for `read`. A review has the id of its request.
    pub fn review_for_link(&self, id: &str) -> Result<Value> {
        let id: i64 = id
            .parse()
            .map_err(|_| AppError::invalid("That is not the id of a review."))?;
        serde_json::to_value(self.review_get(id)?)
            .map_err(|e| AppError::new("internal", e.to_string()))
    }
}
