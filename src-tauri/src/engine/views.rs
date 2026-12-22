//! Table views over `.base` files. The types are the frozen interface; the bodies are V1's.
#![allow(dead_code)] // V1 reads and builds these types.

use super::{Engine, not_built};
use crate::changes::ChangeCtx;
use crate::error::Result;
use crate::markdown::{PropType, PropValue};
use crate::notes::ItemDoc;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// `status`, `note.status`, `file.name`, `formula.x`.
pub type PropId = String;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Filter {
    Expression(String),
    And { and: Vec<Filter> },
    Or { or: Vec<Filter> },
    Not { not: Vec<Filter> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Direction {
    Asc,
    Desc,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PropertyDisplay {
    #[serde(rename = "displayName", skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SortKey {
    pub property: PropId,
    pub direction: Direction,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BaseDef {
    /// Of the whole file.
    pub filters: Option<Filter>,
    pub properties: BTreeMap<PropId, PropertyDisplay>,
    pub views: Vec<ViewDef>,
    /// Top-level keys kept untouched, for display only.
    pub kept: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewDef {
    /// Place in the file's `views` when read; -1 for a view not yet saved.
    pub index: i64,
    #[serde(rename = "type")]
    pub kind: String,
    pub supported: bool,
    pub name: String,
    pub filters: Option<Filter>,
    /// The columns, in order.
    pub order: Vec<PropId>,
    pub sort: Vec<SortKey>,
    #[serde(rename = "groupBy")]
    pub group_by: Option<SortKey>,
    pub limit: Option<usize>,
    #[serde(rename = "columnSize")]
    pub column_size: BTreeMap<PropId, f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ViewResult {
    /// The `ViewDef::index` that was run.
    pub view: i64,
    pub columns: Vec<Column>,
    pub groups: Vec<Group>,
    pub total: usize,
    /// Expressions that cannot be evaluated; when not empty, `groups` is empty.
    pub unsupported: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ColumnType {
    Property(PropType),
    Other(OtherColumn),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OtherColumn {
    /// `file.*` values.
    File,
    /// `formula.*`.
    Unsupported,
}

#[derive(Debug, Clone, Serialize)]
pub struct Column {
    pub id: PropId,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: ColumnType,
    pub editable: bool,
    pub width: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Group {
    pub key: Option<PropValue>,
    pub label: String,
    pub count: usize,
    pub rows: Vec<Row>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Row {
    pub path: String,
    pub name: String,
    /// The note type.
    pub kind: String,
    /// `cells[i]` belongs to `columns[i]`; `None` is empty.
    pub cells: Vec<Option<PropValue>>,
}

/// What a new view shows: `{ "tag": .. }`, `{ "type": .. }` or `{ "folder": .. }`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ViewSource {
    Tag(String),
    Type(String),
    Folder(String),
}

impl Engine {
    pub fn view_def(&self, _path: &str) -> Result<BaseDef> {
        Err(not_built())
    }

    /// Runs view `view` of the file, or `def` in its place while it is being edited.
    pub fn view_query(
        &self,
        _path: &str,
        _view: usize,
        _def: Option<ViewDef>,
    ) -> Result<ViewResult> {
        Err(not_built())
    }

    pub fn view_save(
        &self,
        _ctx: &ChangeCtx,
        _path: &str,
        _def: BaseDef,
        _base_hash: Option<&str>,
    ) -> Result<ItemDoc> {
        Err(not_built())
    }

    pub fn view_create_from(&self, _ctx: &ChangeCtx, _source: ViewSource) -> Result<String> {
        Err(not_built())
    }
}
