//! The saved queue of requests to the Assistant: what was asked, how far it got and what it needs.
//! What the Assistant does runs in order, sources are added beside it; `engine::requests` runs the queue and `ai::assistant` carries one
//! out. The queue lives in the app config folder, never in a vault or in the history journal, and
//! is never given to a model wholesale.

mod store;
#[cfg(test)]
mod tests;

pub use store::{Store, now};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// What the engine holds to run the queue.
#[derive(Default)]
pub struct Queue {
    /// Opened on first use.
    pub store: Mutex<Option<Arc<Store>>>,
    pub wake: Arc<Notify>,
    /// The requests being carried out.
    pub current: Mutex<Vec<Running>>,
    /// Held while a source is compared with the notes and saved, so that two sources read side by
    /// side do not add one idea twice.
    pub comparing: tokio::sync::Mutex<()>,
    pub runner: Mutex<Option<JoinHandle<()>>>,
}

/// A request being carried out and the switch that stops it.
pub struct Running {
    pub id: i64,
    pub cancel: CancellationToken,
    /// It only adds a source, which runs beside others.
    pub source: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Waiting,
    Running,
    NeedsAnswer,
    /// A source was added as far as a review the user has to decide.
    NeedsReview,
    Done,
    Failed,
    Cancelled,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Waiting => "waiting",
            State::Running => "running",
            State::NeedsAnswer => "needs_answer",
            State::NeedsReview => "needs_review",
            State::Done => "done",
            State::Failed => "failed",
            State::Cancelled => "cancelled",
        }
    }
}

/// Who handed the request over: the user, in Engram's instruction box, or a connected agent, in the
/// user's name.
pub use crate::changes::Origin as Requester;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Review {
    /// The application decides by its own rule.
    #[default]
    Auto,
    Ask,
    Skip,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub review: Review,
    /// A preset named for this one request.
    pub preset: Option<String>,
    /// The kind of the source to add, when the caller says it.
    pub kind: Option<String>,
    /// The titles of the sections to read; all when empty.
    pub sections: Vec<String>,
    /// A note to read where it is, by path: the request is that extraction.
    pub note: Option<String>,
    /// The sources to add, chosen in the window: the request is adding them.
    pub sources: Vec<SourcePick>,
    /// Set: the sources are parts of one, with this title.
    pub together: Option<String>,
    /// How much to take from the sources.
    pub depth: Depth,
    /// A section of a source in the library to read again for more.
    pub deeper: Option<Deeper>,
}

/// How much is taken from a source.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Depth {
    /// Few ideas, only the strongest.
    Key,
    #[default]
    Normal,
    Thorough,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Deeper {
    /// The path of the source note.
    pub source: String,
    /// The path of the reading copy.
    pub text: String,
    /// The position of the section in it.
    pub at: usize,
}

impl Options {
    /// The request says all there is to know about what to read, so the Assistant is not asked.
    pub fn is_source(&self) -> bool {
        self.note.is_some() || self.deeper.is_some() || !self.sources.is_empty()
    }
}

/// One source of a file, as chosen in the window.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SourcePick {
    pub file: String,
    /// Its position in the file.
    pub at: usize,
    pub title: Option<String>,
    pub kind: Option<String>,
    /// The positions of the sections to read; all when left out.
    pub sections: Option<Vec<usize>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionKind {
    Fact,
    Choice,
    /// A yes or no before something destructive.
    Approval,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub id: String,
    pub text: String,
    pub kind: QuestionKind,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub answer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Failure {
    pub kind: String,
    pub message: String,
}

/// One tool call of the transcript. It is saved before it runs, so a call cut off by a closed app
/// is known as such.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub id: u32,
    pub name: String,
    pub args: Value,
    /// `None` while the call runs, and for good when the app closed during it.
    pub result: Option<String>,
    pub is_error: bool,
}

/// A call held back until the user says yes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pending {
    pub question_id: String,
    pub name: String,
    pub args: Value,
    /// What a yes approves: note or folder paths.
    pub paths: Vec<String>,
    /// A yes also allows rewriting further notes.
    pub rewrite: bool,
}

/// What the request has deleted or rewritten of notes the user did not name, and what they
/// allowed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Guard {
    pub touched: Vec<String>,
    pub approved: Vec<String>,
    pub rewrites_allowed: bool,
    /// The user said no once: nothing more of the kind is done or asked.
    pub declined: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub id: i64,
    /// The vault it was asked in; it runs only while that vault is open.
    pub vault: String,
    /// The instruction as the Assistant gets it.
    pub text: String,
    /// The user's own words.
    pub user_words: String,
    pub origin: Requester,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub options: Options,
    pub state: State,
    /// Short lines saying what was done, oldest first.
    #[serde(default)]
    pub progress: Vec<String>,
    #[serde(default)]
    pub answer: Option<String>,
    #[serde(default)]
    pub notes_used: Vec<String>,
    #[serde(default)]
    pub summary: Option<String>,
    /// The request in the vault's history that groups its changes.
    #[serde(default)]
    pub history_id: Option<i64>,
    /// The same for settings changes, which have their own history (negative).
    #[serde(default)]
    pub settings_history_id: Option<i64>,
    /// The history request that saved the answer as a note. The note is read from the history, which
    /// follows renames and knows what was undone.
    #[serde(default)]
    pub answer_history_id: Option<i64>,
    #[serde(default)]
    pub questions: Vec<Question>,
    /// The saved review it waits for.
    #[serde(default)]
    pub review_ref: Option<String>,
    #[serde(default)]
    pub error: Option<Failure>,
    pub created: String,
    pub updated: String,
    #[serde(default)]
    pub steps: Vec<Step>,
    #[serde(default)]
    pub guard: Guard,
    #[serde(default)]
    pub pending: Option<Pending>,
}

impl Request {
    pub fn open_question(&self) -> Option<&Question> {
        (self.state == State::NeedsAnswer)
            .then(|| self.questions.iter().rev().find(|q| q.answer.is_none()))
            .flatten()
    }
}

/// A request as callers see it: the transcript and the guard stay inside.
#[derive(Debug, Clone, Serialize)]
pub struct RequestView {
    pub id: i64,
    pub text: String,
    pub user_words: String,
    pub origin: Requester,
    pub files: Vec<String>,
    pub options: Options,
    pub state: State,
    pub progress: Vec<String>,
    pub steps_done: usize,
    pub answer: Option<String>,
    /// The note the answer is saved as, while there is one.
    pub saved_as: Option<String>,
    pub notes_used: Vec<String>,
    pub summary: Option<String>,
    /// The history requests to undo: the settings' and the vault's.
    pub history_ids: Vec<i64>,
    pub changes: usize,
    pub undone: usize,
    pub question: Option<Question>,
    pub review_ref: Option<String>,
    pub error: Option<Failure>,
    pub created: String,
    pub updated: String,
}

/// What a caller hands over.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct NewRequest {
    pub text: String,
    /// The same as `text` when typed in Engram.
    pub user_words: Option<String>,
    pub origin: Requester,
    pub files: Vec<String>,
    pub options: Options,
}
