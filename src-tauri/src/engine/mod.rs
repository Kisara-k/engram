//! The application below its callers: the open vault, the settings and the running jobs, with every
//! operation as a plain method. The UI's commands, the assistant's tools and the connection for
//! another application all call these. Knows nothing of Tauri; events leave through `EventSink`.
//! No lock is ever held across an await.
//!
//! Every method that writes takes a `ChangeCtx` saying who asked.

mod ask;
mod athand;
mod attention;
mod briefing;
mod bulk;
mod coverage;
mod decide;
mod entries;
pub(crate) mod gather;
mod highlight;
mod history;
mod items;
mod kept;
mod learned;
mod link;
mod notes;
mod outside;
mod page;
mod properties;
pub use properties::plain_value;
mod query;
mod remember;
mod requests;
mod review_preview;
mod settings;
mod source;
mod tags;
#[cfg(test)]
mod tests;
mod ties;
mod upkeep;
mod vault;
#[cfg(test)]
mod writing_tests;

pub use athand::AtHand;
pub use briefing::{About, Briefing, Sentence};
pub use bulk::{BulkAction, BulkDone};
pub use coverage::SourceRead;
pub use decide::{Decided, Decision, DecisionRow};
pub use entries::{Entry, EntryQuery, StepDraft, What};
pub use gather::SourceFile;
pub use highlight::{IdeaDraft, Selected};
pub use history::{HistoryQuery, NoteVersion};
pub use kept::{KeptSentence, Since};
pub use notes::Listing;
pub use remember::{Recall, Recalled};
pub use requests::VAULT_GONE;
pub use review_preview::{Gain, Passage};
use settings::SettingsChanged;
pub use settings::{SettingsPatch, WindowPatch};
pub(crate) use source::kind_named;
pub use source::{ReviewPatch, ReviewView};
pub use tags::{TagPreview, TagRename};
pub use ties::{Disagreement, Outcome, TieSuggestions};
pub use upkeep::{Upkeep, UpkeepAction};
pub use vault::AppInfo;

use crate::ai::model::{self, Model};
use crate::changes::ChangeLog;
use crate::error::{AppError, Result};
use crate::notes::{Changed, Workspace};
use crate::requests::Queue;
use crate::settings::Settings;
use crate::watch::VaultWatcher;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// The second brain that was asked about is not the one open any more.
fn open_vault_error() -> AppError {
    AppError::new(
        VAULT_GONE,
        "This was asked for another location of the second brain.",
    )
}

/// Where events go. `emit` may be called while a lock is held, so it must not call back into the
/// engine.
pub trait EventSink: Send + Sync {
    fn emit(&self, name: &str, payload: Value);
}

/// A handle; clones share one state.
#[derive(Clone)]
pub struct Engine {
    inner: Arc<Inner>,
}

struct Inner {
    config_dir: PathBuf,
    look: Arc<theme_kit::Store>,
    model: Arc<dyn Model>,
    events: Arc<dyn EventSink>,
    log: Arc<dyn ChangeLog>,
    /// None until the file has been read without error.
    settings: Mutex<Option<Settings>>,
    workspace: Mutex<Option<Workspace>>,
    watcher: Mutex<Option<VaultWatcher>>,
    /// Set while the second brain is being set up or moved.
    moving: AtomicBool,
    /// The folder `ENGRAM_LOCATION` names for this run; debug builds only.
    location_override: Option<PathBuf>,
    requests: Queue,
    /// Kept ideas whose question was asked for in this run, so that a failure is not repeated.
    questions: Mutex<HashSet<String>>,
    counter: AtomicU64,
}

/// The `vault-changed` payload.
#[derive(Serialize)]
struct VaultChanged {
    paths: Vec<String>,
    /// True when the whole vault was rescanned (folders moved, or events were lost).
    full: bool,
    /// "app" for the engine's own writes, "disk" for the file watcher.
    source: &'static str,
}

impl Engine {
    pub fn new(
        config_dir: PathBuf,
        _identifier: &str,
        events: Arc<dyn EventSink>,
        log: Arc<dyn ChangeLog>,
    ) -> Engine {
        Engine {
            inner: Arc::new(Inner {
                look: crate::look::open(&config_dir),
                config_dir,
                model: model::default_model(),
                events,
                log,
                settings: Mutex::default(),
                workspace: Mutex::default(),
                watcher: Mutex::default(),
                moving: AtomicBool::new(false),
                location_override: vault::override_from_env(),
                requests: Queue::default(),
                questions: Mutex::default(),
                counter: AtomicU64::new(1),
            }),
        }
    }

    /// How the window looks.
    pub fn look(&self) -> Arc<theme_kit::Store> {
        self.inner.look.clone()
    }

    /// Replaces the scripted model a test engine starts with.
    #[cfg(test)]
    pub(crate) fn with_model(mut self, model: Arc<dyn Model>) -> Engine {
        Arc::get_mut(&mut self.inner).expect("not shared yet").model = model;
        self
    }

    #[cfg(test)]
    pub(crate) fn with_location_override(mut self, folder: PathBuf) -> Engine {
        Arc::get_mut(&mut self.inner)
            .expect("not shared yet")
            .location_override = Some(folder);
        self
    }

    fn next_id(&self, prefix: &str) -> String {
        format!(
            "{prefix}{}",
            self.inner.counter.fetch_add(1, Ordering::Relaxed)
        )
    }

    fn emit(&self, name: &str, payload: impl Serialize) {
        if let Ok(value) = serde_json::to_value(payload) {
            self.inner.events.emit(name, value);
        }
    }

    fn moving(&self) -> bool {
        self.inner.moving.load(Ordering::SeqCst)
    }

    /// Nothing may read or write the folder while it moves. A running request waits, as it does
    /// for a folder that is not open.
    fn not_moving(&self) -> Result<()> {
        if self.moving() {
            return Err(AppError::new(
                VAULT_GONE,
                "The second brain is being moved. Try again when that has finished.",
            ));
        }
        Ok(())
    }

    fn with_ws<T>(&self, f: impl FnOnce(&mut Workspace) -> Result<T>) -> Result<T> {
        let mut guard = self.inner.workspace.lock().unwrap();
        self.not_moving()?;
        f(guard.as_mut().ok_or_else(AppError::no_vault)?)
    }

    /// Runs an operation that may write, then tells listeners what it wrote, also when it failed
    /// partway.
    fn write<T>(&self, f: impl FnOnce(&mut Workspace) -> Result<T>) -> Result<T> {
        self.write_reporting(f, |_| {})
    }

    fn write_reporting<T>(
        &self,
        f: impl FnOnce(&mut Workspace) -> Result<T>,
        adjust: impl FnOnce(&mut Changed),
    ) -> Result<T> {
        let (outcome, changed) = {
            let mut guard = self.inner.workspace.lock().unwrap();
            self.not_moving()?;
            let ws = guard.as_mut().ok_or_else(AppError::no_vault)?;
            let outcome = f(ws);
            (outcome, ws.take_changed())
        };
        if let Some(mut changed) = changed {
            adjust(&mut changed);
            self.emit(
                "vault-changed",
                VaultChanged {
                    paths: changed.paths.into_iter().collect(),
                    full: changed.full,
                    source: "app",
                },
            );
            self.history_changed();
        }
        outcome
    }
}
