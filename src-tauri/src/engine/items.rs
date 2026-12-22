//! Reading and writing notes, canvases and views as files. The bodies are M3's, over
//! `notes::Workspace::{read_item, save_item, create_item}`.

use super::{Engine, not_built};
use crate::changes::ChangeCtx;
use crate::error::Result;
use crate::notes::ItemDoc;
use crate::vault::ItemKind;

impl Engine {
    pub fn item_read(&self, _path: &str) -> Result<ItemDoc> {
        Err(not_built())
    }

    /// With a `label` the write is its own history entry.
    pub fn item_save(
        &self,
        _ctx: &ChangeCtx,
        _path: &str,
        _content: &str,
        _base_hash: Option<&str>,
        _label: Option<&str>,
    ) -> Result<ItemDoc> {
        Err(not_built())
    }

    pub fn item_create(
        &self,
        _ctx: &ChangeCtx,
        _folder: &str,
        _name: &str,
        _kind: ItemKind,
        _content: Option<&str>,
    ) -> Result<String> {
        Err(not_built())
    }
}
