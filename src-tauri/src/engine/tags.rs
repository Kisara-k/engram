//! Tag changes across the vault. The body is M2's.

use super::{Engine, not_built};
use crate::changes::ChangeCtx;
use crate::error::Result;
use serde::Serialize;

/// What a tag rename did.
#[derive(Debug, Serialize)]
#[allow(dead_code)] // `tag_rename` (M2) returns it.
pub struct TagRename {
    /// Notes changed.
    pub notes: usize,
    /// The history request holding the changes.
    pub request: i64,
}

impl Engine {
    pub fn tag_rename(&self, _ctx: &ChangeCtx, _from: &str, _to: &str) -> Result<TagRename> {
        Err(not_built())
    }
}
