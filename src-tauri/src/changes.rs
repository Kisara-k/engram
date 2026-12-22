//! The one record of every write to the vault and to settings. Writers call `record` (or
//! `record_move`) before touching anything and `retract` when the write then fails. This module
//! holds the contract only; the journal that keeps the records plugs in behind `ChangeLog`.
//!
//! A `ChangeLog` is called while the vault or settings lock is held, so it must not call back into
//! the engine.

use crate::error::Result;
use std::sync::atomic::{AtomicI64, Ordering};

/// Who asked for a write.
#[allow(dead_code)] // The assistant and the connection construct the other two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The user, by hand, in Engram's own window.
    User,
    AppAi,
    Franziska,
}

#[allow(dead_code)] // Read by the journal.
#[derive(Debug, Clone)]
pub struct ChangeCtx {
    pub request: Option<i64>,
    pub origin: Origin,
    pub label: String,
    pub depends_on: Option<i64>,
}

impl ChangeCtx {
    pub fn user(label: impl Into<String>) -> ChangeCtx {
        ChangeCtx {
            request: None,
            origin: Origin::User,
            label: label.into(),
            depends_on: None,
        }
    }
}

/// One thing before and after a write. `None` means it did not exist, or is removed. A note's text
/// is given whole, a folder that exists is the empty string, a setting is JSON text.
#[allow(dead_code)] // Read by the journal.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// "note", "folder" or "setting".
    pub kind: String,
    /// Vault-relative path, or the settings field name.
    pub id: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

pub trait ChangeLog: Send + Sync {
    fn record(&self, ctx: &ChangeCtx, change: &Change) -> Result<i64>;
    /// Drops a record whose write did not happen, or was taken back.
    fn retract(&self, id: i64);
    fn record_move(&self, ctx: &ChangeCtx, kind: &str, from: &str, to: &str) -> Result<i64>;
}

/// Keeps nothing; ids still increase.
#[derive(Default)]
pub struct NoLog(AtomicI64);

impl NoLog {
    fn next(&self) -> i64 {
        self.0.fetch_add(1, Ordering::Relaxed) + 1
    }
}

impl ChangeLog for NoLog {
    fn record(&self, _ctx: &ChangeCtx, _change: &Change) -> Result<i64> {
        Ok(self.next())
    }

    fn retract(&self, _id: i64) {}

    fn record_move(&self, _ctx: &ChangeCtx, _kind: &str, _from: &str, _to: &str) -> Result<i64> {
        Ok(self.next())
    }
}
