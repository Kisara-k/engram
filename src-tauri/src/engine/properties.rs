//! Property changes. The body is M2's.

use super::{Engine, not_built};
use crate::changes::ChangeCtx;
use crate::error::Result;
use crate::markdown::PropValue;
use crate::notes::NoteDoc;

impl Engine {
    /// Sets one top-level frontmatter key of the current file; `None` removes it.
    pub fn property_set(
        &self,
        _ctx: &ChangeCtx,
        _path: &str,
        _key: &str,
        _value: Option<PropValue>,
    ) -> Result<NoteDoc> {
        Err(not_built())
    }
}
