//! A structured query over the index: the items of a kind or a topic with typed cells, filtered by
//! conditions joined by "and", sorted by several columns and grouped by one. Pure over the index;
//! no definition of a collection is stored.

use crate::error::{AppError, Result};
use crate::index::{Index, ItemRef, Kind, NoteRec};
use crate::markdown::{self, PropType, PropValue};
use crate::vault;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};

/// A property name, or `name`, `kind`, `folder`, `changed`, `ideas`, `connections`,
/// `independent_sources`, `in_my_words`, `all_topics`.
pub type PropId = String;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Direction {
    Asc,
    Desc,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Is,
    IsNot,
    Contains,
    Gt,
    Lt,
    Before,
    After,
    Empty,
    NotEmpty,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Condition {
    pub property: PropId,
    pub op: Op,
    pub value: Option<PropValue>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SortKey {
    pub property: PropId,
    pub direction: Direction,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CollectionSpec {
    /// At least one of `kind` and `topic` is set.
    pub kind: Option<Kind>,
    pub topic: Option<String>,
    pub source: Option<String>,
    /// Joined by "and".
    #[serde(rename = "where")]
    pub conditions: Vec<Condition>,
    pub sort: Vec<SortKey>,
    pub group: Option<SortKey>,
    /// `None`: the kind's defaults.
    pub columns: Option<Vec<PropId>>,
    /// The most rows sent; groups and `total` still count every match.
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CollectionResult {
    pub columns: Vec<Column>,
    pub groups: Vec<Group>,
    pub total: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum BuiltIn {
    #[serde(rename = "built_in")]
    BuiltIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ColumnType {
    Property(PropType),
    BuiltIn(BuiltIn),
}

#[derive(Debug, Clone, Serialize)]
pub struct Column {
    pub id: PropId,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: ColumnType,
    pub editable: bool,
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
    pub item: ItemRef,
    /// `cells[i]` belongs to `columns[i]`; `None` is empty.
    pub cells: Vec<Option<PropValue>>,
}

/// What a property id reads.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Field<'a> {
    Name,
    Kind,
    Folder,
    Changed,
    Ideas,
    Connections,
    IndependentSources,
    InMyWords,
    /// The topics of the properties and of the text together.
    AllTopics,
    Property(&'a str),
}

impl<'a> Field<'a> {
    /// In the collection of sources `kind` is the source's own property (book, talk); the kind of
    /// every row there is the same.
    fn of(id: &'a str, kind: Option<Kind>) -> Field<'a> {
        match id {
            "name" => Field::Name,
            "kind" if kind != Some(Kind::Source) => Field::Kind,
            "folder" => Field::Folder,
            "changed" => Field::Changed,
            "ideas" => Field::Ideas,
            "connections" => Field::Connections,
            "independent_sources" => Field::IndependentSources,
            "in_my_words" => Field::InMyWords,
            "all_topics" => Field::AllTopics,
            _ => Field::Property(id),
        }
    }
}

/// One item that may become a row; a board has no note.
struct Entry<'a> {
    item: ItemRef,
    note: Option<&'a NoteRec>,
    mtime: i64,
}

struct Reader<'a> {
    index: &'a Index,
    kind: Option<Kind>,
    /// Per source its ideas; filled only when something asks.
    ideas: HashMap<String, BTreeSet<String>>,
}

impl Reader<'_> {
    fn cell(&self, entry: &Entry, id: &str) -> Option<PropValue> {
        let text = |s: &str| (!s.is_empty()).then(|| PropValue::Text(s.to_string()));
        match Field::of(id, self.kind) {
            Field::Name => text(&entry.item.name),
            Field::Kind => text(entry.item.kind.word()),
            Field::Folder => text(vault::folder_of(&entry.item.path)),
            Field::Changed => chrono::DateTime::from_timestamp_millis(entry.mtime).map(|t| {
                let local = t.with_timezone(&chrono::Local);
                PropValue::DateTime(local.format("%Y-%m-%dT%H:%M").to_string())
            }),
            Field::Ideas => (entry.item.kind == Kind::Source).then(|| {
                let count = self.ideas.get(&entry.item.path).map_or(0, BTreeSet::len);
                PropValue::Number(count as f64)
            }),
            Field::Connections => entry
                .note
                .map(|n| PropValue::Number(self.index.connection_count(&n.path) as f64)),
            Field::IndependentSources => entry
                .note
                .filter(|n| n.kind_of().like_idea())
                .map(|n| PropValue::Number(independent_sources(self.index, n) as f64)),
            Field::InMyWords => entry
                .note
                .filter(|n| n.kind_of().like_idea())
                .map(|n| PropValue::Checkbox(in_my_words(self.index, n))),
            Field::AllTopics => entry
                .note
                .filter(|n| !n.tags.is_empty())
                .map(|n| PropValue::Tags(n.tags.clone())),
            Field::Property(key) => entry
                .note?
                .prop(key)
                .filter(|value| !value.is_empty())
                .cloned(),
        }
    }
}

/// How many sources that do not depend on each other an idea comes from: sources that share an
/// author count once, and so do the owner's own notes and journal entries together.
pub fn independent_sources(index: &Index, idea: &NoteRec) -> usize {
    let mut voices: Vec<BTreeSet<String>> = Vec::new();
    for (source, _) in index.sources_of(idea) {
        let mut voice = if source.kind_of() == Kind::Source {
            authors(source)
        } else {
            BTreeSet::from(["\0own".to_string()])
        };
        if voice.is_empty() {
            voice.insert(format!("\0{}", source.path));
        }
        let (same, others): (Vec<_>, Vec<_>) =
            voices.into_iter().partition(|v| !v.is_disjoint(&voice));
        voice.extend(same.into_iter().flatten());
        voices = others;
        voices.push(voice);
    }
    voices.len()
}

/// The authors of a source. "Last, First" stays one name.
fn authors(source: &NoteRec) -> BTreeSet<String> {
    let written = match source.prop("author") {
        Some(PropValue::Text(text)) => vec![text.as_str()],
        Some(PropValue::List(items)) => items.iter().map(String::as_str).collect(),
        _ => Vec::new(),
    };
    written
        .into_iter()
        .flat_map(|text| text.split([';', '&']))
        .flat_map(|text| text.split(" and "))
        .map(|name| plain(name).trim().to_lowercase())
        .filter(|name| !name.is_empty())
        .collect()
}

/// The idea has a section `In my words` that says something.
fn in_my_words(index: &Index, idea: &NoteRec) -> bool {
    const HEADING: &str = "In my words";
    let named = |h: &markdown::Heading| h.text.eq_ignore_ascii_case(HEADING);
    idea.headings.iter().any(named)
        && index
            .section(&idea.path, Some(HEADING), 400)
            .is_some_and(|s| {
                s.text
                    .lines()
                    .any(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
            })
}

/// A query as a model or a connected agent writes it: everything optional, values as plain JSON.
pub fn plain_spec(given: &serde_json::Value) -> Result<CollectionSpec> {
    use serde_json::{Value, json};
    let pick = |value: &Value, otherwise: Value| {
        if value.is_null() {
            otherwise
        } else {
            value.clone()
        }
    };
    let direction = |d: &Value| match d.as_str() {
        Some(d) => d.to_uppercase(),
        None => "ASC".to_string(),
    };
    let key = |k: &Value| match k {
        Value::String(property) => json!({ "property": property, "direction": "ASC" }),
        k => json!({ "property": k["property"], "direction": direction(&k["direction"]) }),
    };
    let mut conditions = Vec::new();
    for c in given["where"].as_array().into_iter().flatten() {
        let property = c["property"].as_str().unwrap_or_default();
        let value = crate::engine::plain_value(property, &c["value"])?;
        conditions.push(json!({ "property": property, "op": c["op"], "value": value }));
    }
    let sort: Vec<Value> = given["sort"]
        .as_array()
        .into_iter()
        .flatten()
        .map(key)
        .collect();
    let group = match &given["group"] {
        Value::Null => Value::Null,
        group => key(group),
    };
    serde_json::from_value(json!({
        "kind": given["kind"],
        "topic": given["topic"],
        "source": given["source"],
        "where": conditions,
        "sort": sort,
        "group": group,
        "columns": given["columns"],
        "limit": pick(&given["limit"], json!(100)),
    }))
    .map_err(|e| AppError::invalid(format!("That is not a collection query: {e}.")))
}

/// The note a wikilink names; other text as it is.
fn plain(text: &str) -> &str {
    let inner = text
        .trim()
        .strip_prefix("[[")
        .and_then(|t| t.strip_suffix("]]"))
        .filter(|t| !t.contains("]]"));
    match inner {
        Some(inner) => inner.split(['|', '#']).next().unwrap_or(inner).trim(),
        None => text,
    }
}

fn number_text(n: f64) -> String {
    format!("{n}")
}

/// The texts of a value as comparisons read them: lower case, links by the note they name.
fn texts(value: &PropValue) -> Vec<String> {
    let lower = |s: &str| plain(s).to_lowercase();
    match value {
        PropValue::Text(s) | PropValue::Date(s) | PropValue::DateTime(s) => vec![lower(s)],
        PropValue::Number(n) => vec![number_text(*n)],
        PropValue::Checkbox(b) => vec![b.to_string()],
        PropValue::List(items) | PropValue::Tags(items) => items.iter().map(|s| lower(s)).collect(),
    }
}

fn number(value: &PropValue) -> Option<f64> {
    match value {
        PropValue::Number(n) => Some(*n),
        PropValue::Text(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// A date or date and time, also one that was typed as text.
fn moment(value: &PropValue) -> Option<&str> {
    let text = match value {
        PropValue::Date(s) | PropValue::DateTime(s) | PropValue::Text(s) => s.trim(),
        _ => return None,
    };
    let day = text.get(..10)?;
    chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d")
        .is_ok()
        .then_some(text)
}

/// Two moments at the precision of the coarser one.
fn compare_moments(a: &str, b: &str) -> Ordering {
    let len = a.len().min(b.len());
    a.as_bytes()[..len].cmp(&b.as_bytes()[..len])
}

/// The order of two values for `gt` and `lt`; `None` when they cannot be compared.
fn compare_values(cell: &PropValue, value: &PropValue) -> Option<Ordering> {
    match cell {
        PropValue::Number(n) => n.partial_cmp(&number(value)?),
        PropValue::Date(_) | PropValue::DateTime(_) => {
            Some(compare_moments(moment(cell)?, moment(value)?))
        }
        PropValue::Text(s) => match (number(cell), number(value)) {
            (Some(a), Some(b)) => a.partial_cmp(&b),
            _ => match value {
                PropValue::Text(other) => Some(plain(s).to_lowercase().cmp(&other.to_lowercase())),
                _ => None,
            },
        },
        _ => None,
    }
}

/// A list holds what it is asked for; any other value equals it.
fn equals(cell: &PropValue, value: &PropValue) -> bool {
    if let (PropValue::Number(n), Some(wanted)) = (cell, number(value)) {
        return *n == wanted;
    }
    if let PropValue::DateTime(_) = cell
        && let PropValue::Date(_) = value
        && let (Some(a), Some(b)) = (moment(cell), moment(value))
    {
        return compare_moments(a, b) == Ordering::Equal;
    }
    let held = texts(cell);
    let wanted = texts(value);
    !wanted.is_empty() && wanted.iter().all(|w| held.contains(w))
}

fn holds(cell: Option<&PropValue>, op: Op, value: Option<&PropValue>) -> bool {
    match (op, cell, value) {
        (Op::Empty, cell, _) => cell.is_none(),
        (Op::NotEmpty, cell, _) => cell.is_some(),
        (Op::IsNot, cell, value) => !holds(cell, Op::Is, value),
        (_, None, _) | (_, _, None) => false,
        (Op::Is, Some(cell), Some(value)) => equals(cell, value),
        (Op::Contains, Some(cell), Some(value)) => {
            let held = texts(cell);
            texts(value)
                .iter()
                .all(|w| held.iter().any(|h| h.contains(w.as_str())))
        }
        (Op::Gt, Some(cell), Some(value)) => compare_values(cell, value) == Some(Ordering::Greater),
        (Op::Lt, Some(cell), Some(value)) => compare_values(cell, value) == Some(Ordering::Less),
        (Op::Before | Op::After, Some(cell), Some(value)) => {
            let wanted = if op == Op::Before {
                Ordering::Less
            } else {
                Ordering::Greater
            };
            match (cell, moment(cell), moment(value)) {
                // Text that looks like a date is still text.
                (PropValue::Date(_) | PropValue::DateTime(_), Some(a), Some(b)) => {
                    compare_moments(a, b) == wanted
                }
                _ => false,
            }
        }
    }
}

/// How cells of different types stand to each other, then within a type.
#[derive(PartialEq, PartialOrd)]
enum Rank {
    Checkbox(bool),
    Number(f64),
    Moment(String),
    Text(String),
    List(String),
}

fn rank(value: &PropValue) -> Rank {
    match value {
        PropValue::Checkbox(b) => Rank::Checkbox(*b),
        PropValue::Number(n) => Rank::Number(*n),
        PropValue::Date(s) | PropValue::DateTime(s) => Rank::Moment(s.clone()),
        PropValue::Text(s) => Rank::Text(plain(s).to_lowercase()),
        PropValue::List(_) | PropValue::Tags(_) => Rank::List(texts(value).join(", ")),
    }
}

/// Empty cells come last in either direction.
fn order(a: &Option<Rank>, b: &Option<Rank>, direction: Direction) -> Ordering {
    match (a, b) {
        (Some(a), Some(b)) => {
            let found = a.partial_cmp(b).unwrap_or(Ordering::Equal);
            match direction {
                Direction::Asc => found,
                Direction::Desc => found.reverse(),
            }
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

fn label(id: &str) -> String {
    match id {
        "created" => "Added".to_string(),
        "tags" | "all_topics" => "Topics".to_string(),
        "independent_sources" => "Support".to_string(),
        "in_my_words" => "In my words".to_string(),
        "superseded_by" => "Replaced by".to_string(),
        _ => capitalised(id),
    }
}

fn default_columns(kind: Option<Kind>) -> &'static [&'static str] {
    match kind {
        Some(Kind::Source) => &["name", "author", "kind", "created", "ideas"],
        Some(Kind::Idea | Kind::Own(_)) => &["name", "importance", "source", "tags", "created"],
        Some(Kind::Concept) => &["name", "tags", "changed"],
        Some(Kind::Question) => &["name", "answered", "tags", "created"],
        Some(Kind::Journal) => &["name", "created", "changed"],
        Some(Kind::Note) => &["name", "tags", "changed"],
        Some(Kind::Board) => &["name", "changed"],
        None => &["name", "kind", "tags", "changed"],
    }
}

/// The items of the kind and the topic. The notes include the journal.
fn entries<'a>(index: &'a Index, spec: &CollectionSpec) -> Vec<Entry<'a>> {
    if spec.kind == Some(Kind::Board) {
        // A board has no topics and no source.
        if spec.topic.is_some() {
            return Vec::new();
        }
        return index
            .items()
            .into_iter()
            .map(|board| Entry {
                item: ItemRef {
                    path: board.path,
                    name: board.name,
                    kind: Kind::Board,
                },
                note: None,
                mtime: board.mtime,
            })
            .collect();
    }
    let wanted = |kind: Kind| match spec.kind {
        None => true,
        Some(Kind::Note) => matches!(kind, Kind::Note | Kind::Journal),
        Some(asked) => asked == kind,
    };
    let tagged: Option<BTreeSet<String>> = spec
        .topic
        .as_deref()
        .map(|topic| index.notes_with_tag(topic).into_iter().collect());
    index
        .records()
        .filter(|r| r.is_item() && wanted(r.kind_of()))
        .filter(|r| tagged.as_ref().is_none_or(|t| t.contains(&r.path)))
        .map(|r| Entry {
            item: ItemRef {
                path: r.path.clone(),
                name: r.stem.clone(),
                kind: r.kind_of(),
            },
            note: Some(r),
            mtime: r.mtime,
        })
        .collect()
}

fn columns(index: &Index, spec: &CollectionSpec) -> Vec<Column> {
    let catalogue = index.props_catalogue();
    let ids: Vec<String> = match &spec.columns {
        Some(ids) => ids.clone(),
        None => default_columns(spec.kind)
            .iter()
            .map(|id| id.to_string())
            .collect(),
    };
    ids.into_iter()
        .map(|id| {
            let property = match Field::of(&id, spec.kind) {
                Field::Property(key) => Some(
                    catalogue
                        .iter()
                        .find(|p| p.key.eq_ignore_ascii_case(key))
                        .map_or_else(
                            || match key {
                                "tags" => PropType::Tags,
                                _ => PropType::Text,
                            },
                            |p| p.kind,
                        ),
                ),
                _ => None,
            };
            Column {
                label: label(&id),
                kind: property.map_or(ColumnType::BuiltIn(BuiltIn::BuiltIn), ColumnType::Property),
                editable: property.is_some() && spec.kind != Some(Kind::Board),
                id,
            }
        })
        .collect()
}

/// The groups a cell puts its row in: one per item of a list, so that a row with two topics is
/// found under both.
fn group_keys(cell: Option<PropValue>) -> Vec<Option<PropValue>> {
    match cell {
        Some(PropValue::Tags(items) | PropValue::List(items)) => {
            let mut seen = BTreeSet::new();
            items
                .into_iter()
                .filter(|item| seen.insert(plain(item).to_lowercase()))
                .map(|item| Some(PropValue::Text(item)))
                .collect()
        }
        other => vec![other],
    }
}

fn group_label(property: &str, kind: Option<Kind>, key: Option<&PropValue>) -> String {
    match key {
        None => format!("No {}", label(property).to_lowercase()),
        Some(PropValue::Checkbox(true)) => "Yes".to_string(),
        Some(PropValue::Checkbox(false)) => "No".to_string(),
        Some(PropValue::Number(n)) => number_text(*n),
        Some(PropValue::Text(s)) if Field::of(property, kind) == Field::Kind => capitalised(s),
        Some(PropValue::Text(s) | PropValue::Date(s) | PropValue::DateTime(s)) => {
            plain(s).to_string()
        }
        Some(PropValue::List(items) | PropValue::Tags(items)) => items.join(", "),
    }
}

fn check(index: &Index, spec: &CollectionSpec) -> Result<()> {
    if let Some(Kind::Own(name)) = spec.kind
        && !index.own_kinds().any(|k| k.name == name)
    {
        return Err(AppError::invalid(format!(
            "\"{name}\" is not a kind of your second brain."
        )));
    }
    if spec.kind.is_none()
        && spec
            .topic
            .as_deref()
            .is_none_or(|t| markdown::clean_tag(t).is_empty())
    {
        return Err(AppError::invalid(
            "A collection is of a kind or of a topic.",
        ));
    }
    for condition in &spec.conditions {
        let fits = match (condition.op, &condition.value) {
            (Op::Empty | Op::NotEmpty, _) => true,
            (Op::Before | Op::After, Some(value)) => moment(value).is_some(),
            (_, value) => value.is_some(),
        };
        if !fits {
            return Err(AppError::invalid(format!(
                "The condition on {} needs a value it can compare with.",
                condition.property
            )));
        }
    }
    Ok(())
}

pub fn query(index: &Index, spec: &CollectionSpec) -> Result<CollectionResult> {
    check(index, spec)?;
    let columns = columns(index, spec);
    let used = columns
        .iter()
        .map(|c| c.id.as_str())
        .chain(spec.conditions.iter().map(|c| c.property.as_str()))
        .chain(spec.sort.iter().map(|s| s.property.as_str()))
        .chain(spec.group.iter().map(|g| g.property.as_str()));
    let counts_ideas = spec.source.is_some()
        || used
            .into_iter()
            .any(|id| Field::of(id, spec.kind) == Field::Ideas);
    let reader = Reader {
        index,
        kind: spec.kind,
        ideas: if counts_ideas {
            index.source_ideas()
        } else {
            HashMap::new()
        },
    };
    let mut found = entries(index, spec);

    if let Some(asked) = spec.source.as_deref() {
        let source = match index.get(asked) {
            Some(rec) => Some(rec.path.clone()),
            None => index.resolve(plain(asked), ""),
        };
        found.retain(|entry| {
            let (Some(source), Some(note)) = (&source, entry.note) else {
                return false;
            };
            index
                .linked_by(note, "source")
                .is_some_and(|s| s.path == *source)
                || reader
                    .ideas
                    .get(source)
                    .is_some_and(|ideas| ideas.contains(&note.path))
        });
    }
    found.retain(|entry| {
        spec.conditions.iter().all(|c| {
            let cell = reader.cell(entry, &c.property);
            holds(cell.as_ref(), c.op, c.value.as_ref())
        })
    });

    // Each row with its sort cells and, to break ties, its name and path.
    struct Sorted<'e, 'a> {
        keys: Vec<Option<Rank>>,
        name: (String, &'e str),
        entry: &'e Entry<'a>,
    }
    let mut sorted: Vec<Sorted> = found
        .iter()
        .map(|entry| {
            let keys = spec
                .sort
                .iter()
                .map(|s| reader.cell(entry, &s.property).map(|v| rank(&v)))
                .collect();
            let name = (entry.item.name.to_lowercase(), entry.item.path.as_str());
            Sorted { keys, name, entry }
        })
        .collect();
    sorted.sort_by(|a, b| {
        spec.sort
            .iter()
            .enumerate()
            .map(|(i, s)| order(&a.keys[i], &b.keys[i], s.direction))
            .find(|o| o.is_ne())
            .unwrap_or_else(|| a.name.cmp(&b.name))
    });

    struct Bucket<'e, 'a> {
        rank: Option<Rank>,
        key: Option<PropValue>,
        entries: Vec<&'e Entry<'a>>,
    }
    let mut buckets: Vec<Bucket> = Vec::new();
    let mut places: HashMap<Option<String>, usize> = HashMap::new();
    for Sorted { entry, .. } in &sorted {
        let keys = match &spec.group {
            Some(group) => group_keys(reader.cell(entry, &group.property)),
            None => vec![None],
        };
        for key in keys {
            let same = key.as_ref().map(|k| texts(k).join(", "));
            let at = *places.entry(same).or_insert_with(|| {
                buckets.push(Bucket {
                    rank: key.as_ref().map(rank),
                    key,
                    entries: Vec::new(),
                });
                buckets.len() - 1
            });
            buckets[at].entries.push(entry);
        }
    }
    if let Some(group) = &spec.group {
        buckets.sort_by(|a, b| order(&a.rank, &b.rank, group.direction));
    }

    // Cells are built only for the rows sent.
    let mut left = spec.limit.unwrap_or(usize::MAX);
    let groups = buckets
        .into_iter()
        .map(|bucket| {
            let take = left.min(bucket.entries.len());
            left -= take;
            Group {
                label: spec.group.as_ref().map_or_else(String::new, |g| {
                    group_label(&g.property, spec.kind, bucket.key.as_ref())
                }),
                key: bucket.key,
                count: bucket.entries.len(),
                rows: bucket
                    .entries
                    .iter()
                    .take(take)
                    .map(|entry| Row {
                        item: entry.item.clone(),
                        cells: columns.iter().map(|c| reader.cell(entry, &c.id)).collect(),
                    })
                    .collect(),
            }
        })
        .collect();
    Ok(CollectionResult {
        columns,
        groups,
        total: sorted.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::testing::{SAMPLE, fixture};
    use crate::vault::Vault;
    use serde_json::{Value, json};

    /// A spec as the window sends it; what is not given is unset.
    fn spec(given: Value) -> CollectionSpec {
        let mut all = json!({ "kind": null, "topic": null, "source": null, "where": [],
            "sort": [], "group": null, "columns": null, "limit": null });
        for (key, value) in given.as_object().unwrap() {
            all[key] = value.clone();
        }
        serde_json::from_value(all).unwrap()
    }

    fn run(index: &Index, given: Value) -> CollectionResult {
        query(index, &spec(given)).unwrap()
    }

    /// Each group with its label, count and row names.
    fn shape(result: &CollectionResult) -> Vec<(&str, usize, Vec<&str>)> {
        result
            .groups
            .iter()
            .map(|g| {
                let rows = g.rows.iter().map(|r| r.item.name.as_str()).collect();
                (g.label.as_str(), g.count, rows)
            })
            .collect()
    }

    fn rows(result: &CollectionResult) -> Vec<&str> {
        shape(result).into_iter().flat_map(|g| g.2).collect()
    }

    fn text(value: &str) -> Value {
        json!({ "type": "text", "value": value })
    }

    fn whose(property: &str, op: &str, value: Value) -> Value {
        json!({ "property": property, "op": op, "value": value })
    }

    fn by(property: &str, direction: &str) -> Value {
        json!({ "property": property, "direction": direction })
    }

    #[test]
    fn collections_ideas_filtered_sorted_and_grouped_by_source() {
        let (_d, _v, index) = fixture(SAMPLE);
        let result = run(
            &index,
            json!({
                "kind": "idea",
                "topic": "learning",
                "where": [whose("importance", "is", text("High"))],
                "sort": [by("created", "DESC"), by("name", "DESC")],
                "group": by("source", "ASC"),
            }),
        );
        assert_eq!(result.total, 3);
        assert_eq!(
            shape(&result),
            vec![
                (
                    "Desirable Difficulties",
                    2,
                    vec!["Testing is a way of learning", "Mixing kinds of problems"]
                ),
                ("Talk on Forgetting", 1, vec!["Gaps should grow"]),
            ]
        );
        assert_eq!(
            serde_json::to_value(&result.columns[1]).unwrap(),
            json!({ "id": "importance", "label": "Importance", "type": "text", "editable": true })
        );
        assert_eq!(
            serde_json::to_value(&result.groups[1].rows[0].cells).unwrap(),
            json!([
                text("Gaps should grow"),
                text("high"),
                text("[[Talk on Forgetting]]"),
                { "type": "tags", "value": ["learning/memory"] },
                { "type": "date", "value": "2026-10-12" },
            ])
        );
        assert_eq!(
            result.groups[1].key,
            Some(PropValue::Text("[[Talk on Forgetting]]".into()))
        );
    }

    #[test]
    fn collections_ideas_of_one_source_by_importance_then_name() {
        let (_d, _v, index) = fixture(SAMPLE);
        for source in [
            "Sources/Desirable Difficulties.md",
            "Desirable Difficulties",
        ] {
            let result = run(
                &index,
                json!({ "kind": "idea", "source": source,
                    "sort": [by("importance", "ASC"), by("name", "ASC")] }),
            );
            assert_eq!(
                rows(&result),
                vec![
                    "Mixing kinds of problems",
                    "Testing is a way of learning",
                    "Rereading feels like knowing",
                ]
            );
        }
        assert_eq!(
            run(&index, json!({ "kind": "idea", "source": "None" })).total,
            0
        );
    }

    #[test]
    fn collections_sources_count_their_ideas_and_show_their_own_kind() {
        let (_d, _v, index) = fixture(SAMPLE);
        let result = run(
            &index,
            json!({ "kind": "source",
                "where": [whose("ideas", "gt", json!({ "type": "number", "value": 0 }))],
                "sort": [by("created", "DESC")] }),
        );
        assert_eq!(
            rows(&result),
            vec!["Talk on Forgetting", "Desirable Difficulties"]
        );
        let ids: Vec<&str> = result.columns.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["name", "author", "kind", "created", "ideas"]);
        assert_eq!(result.columns[2].kind, ColumnType::Property(PropType::Text));
        assert!(result.columns[2].editable && !result.columns[4].editable);
        assert_eq!(
            result.groups[0].rows[0].cells[2..],
            [
                Some(PropValue::Text("talk".into())),
                Some(PropValue::Date("2026-10-12".into())),
                Some(PropValue::Number(2.0)),
            ]
        );
    }

    #[test]
    fn collections_notes_include_the_journal_and_group_by_folder() {
        let (_d, _v, index) = fixture(SAMPLE);
        let result = run(
            &index,
            json!({ "kind": "note", "group": by("folder", "ASC") }),
        );
        assert_eq!(
            shape(&result),
            vec![
                ("Journal", 3, vec!["2026-10-01", "2026-10-03", "2026-10-14"]),
                ("Notes", 1, vec!["Reading habits"]),
                ("No folder", 1, vec!["Typed properties"]),
            ]
        );
        assert_eq!(result.groups[2].key, None);
        let by_kind = run(
            &index,
            json!({ "kind": "note", "group": by("kind", "ASC") }),
        );
        let labels: Vec<&str> = by_kind.groups.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(labels, vec!["Journal", "Note"]);
    }

    #[test]
    fn collections_a_topic_across_kinds() {
        let (_d, _v, index) = fixture(SAMPLE);
        let result = run(
            &index,
            json!({ "topic": "learning/memory", "group": by("kind", "ASC") }),
        );
        let groups: Vec<(&str, usize)> = result
            .groups
            .iter()
            .map(|g| (g.label.as_str(), g.count))
            .collect();
        assert_eq!(
            groups,
            vec![
                ("Concept", 2),
                ("Idea", 2),
                ("Note", 1),
                ("Question", 2),
                ("Source", 1),
            ]
        );
        assert_eq!(result.total, 8);
    }

    #[test]
    fn collections_a_list_groups_a_row_under_each_item_and_a_limit_keeps_the_counts() {
        let (_d, _v, index) = fixture(SAMPLE);
        let given = json!({ "kind": "idea", "topic": "project", "group": by("tags", "ASC") });
        let result = run(&index, given.clone());
        assert_eq!(result.total, 2);
        assert_eq!(
            shape(&result),
            vec![
                ("a", 1, vec!["Garden plan"]),
                ("a/b", 1, vec!["Reading club"]),
                ("project/club", 1, vec!["Reading club"]),
                ("project/garden", 1, vec!["Garden plan"]),
            ]
        );
        let mut limited = given;
        limited["limit"] = json!(1);
        let limited = run(&index, limited);
        assert_eq!(rows(&limited), vec!["Garden plan"]);
        assert_eq!((limited.total, limited.groups.len()), (2, 4));
        assert_eq!(limited.groups[3].count, 1);
    }

    #[test]
    fn collections_a_property_no_note_has_gives_no_rows_and_no_error() {
        let (_d, _v, index) = fixture(SAMPLE);
        for op in ["is", "contains", "gt", "not_empty"] {
            let result = run(
                &index,
                json!({ "kind": "idea", "where": [whose("unheard", op, text("x"))],
                    "group": by("source", "ASC") }),
            );
            assert_eq!((result.total, result.groups.len()), (0, 0), "{op}");
            assert_eq!(result.columns.len(), 5);
        }
        let all = run(
            &index,
            json!({ "kind": "idea", "where": [whose("unheard", "empty", Value::Null)] }),
        );
        assert_eq!(all.total, 7);
    }

    #[test]
    fn collections_each_cell_is_read_by_its_own_type() {
        let (_d, _v, index) = fixture(&[
            ("Number.md", "---\nwhen: 5\n---\n"),
            ("Date.md", "---\nwhen: 2026-03-01\n---\n"),
            ("Time.md", "---\nWhen: 2026-03-02T10:00\n---\n"),
            ("Text.md", "---\nwhen: soon\n---\n"),
            ("List.md", "---\nwhen: [soon, later]\n---\n"),
            ("Done.md", "---\nwhen: true\n---\n"),
            ("None.md", "---\nwhen:\n---\n"),
        ]);
        let ask = |conditions: Value, direction: &str| {
            run(
                &index,
                json!({ "kind": "note", "columns": ["when"], "where": conditions,
                    "sort": [by("when", direction)] }),
            )
        };
        let all = ask(json!([]), "ASC");
        assert_eq!(
            rows(&all),
            vec!["Done", "Number", "Date", "Time", "Text", "List", "None"]
        );
        // Empty stays last when the direction turns.
        assert_eq!(rows(&ask(json!([]), "DESC")).last(), Some(&"None"));
        assert_eq!(
            all.groups[0].rows[1].cells,
            vec![Some(PropValue::Number(5.0))]
        );
        assert_eq!(all.groups[0].rows[6].cells, vec![None]);
        let date = json!({ "type": "date", "value": "2026-03-02" });
        let found = |op: &str, value: Value| {
            let result = ask(json!([whose("when", op, value)]), "ASC");
            rows(&result)
                .into_iter()
                .map(str::to_string)
                .collect::<Vec<_>>()
        };
        assert_eq!(found("before", date.clone()), ["Date"]);
        assert_eq!(found("is", date.clone()), ["Time"]);
        assert_eq!(found("after", text("2026-03-01")), ["Time"]);
        assert_eq!(
            found("gt", json!({ "type": "number", "value": 4 })),
            ["Number"]
        );
        assert_eq!(found("is", text("Soon")), ["Text", "List"]);
        assert_eq!(found("contains", text("late")), ["List"]);
        assert_eq!(
            found("is", json!({ "type": "checkbox", "value": true })),
            ["Done"]
        );
        assert_eq!(found("is_not", text("soon")).len(), 5);
    }

    #[test]
    fn collections_ideas_by_independent_sources_own_words_and_what_replaced_them() {
        let (_d, _v, index) = fixture(&[
            (
                "Sources/A.md",
                "---\ntype: source\nauthor: Lee, Ann and Bo Ray\n---\n",
            ),
            ("Sources/B.md", "---\ntype: source\nauthor: bo ray\n---\n"),
            ("Sources/C.md", "---\ntype: source\n---\n"),
            ("Sources/D.md", "---\ntype: source\n---\n"),
            ("Notes/N.md", "mine\n"),
            ("Notes/O.md", "mine too\n"),
            (
                "Ideas/One.md",
                "---\ntype: idea\nsource: \"[[A]]\"\n---\nx #tag\n\n## In my words\n\n## Connections\n\n- Source: [[B]]\n",
            ),
            (
                "Ideas/Many.md",
                "---\ntype: idea\nsource: \"[[A]]\"\n---\n## In my words\n\nSaid so.\n\n## Connections\n\n- Source: [[C]]\n- Source: [[D]]\n- Source: [[N]]\n- Source: [[O]]\n",
            ),
            (
                "Ideas/Old.md",
                "---\ntype: idea\nsuperseded_by: \"[[Many]]\"\n---\nx\n",
            ),
        ]);
        let all = run(
            &index,
            json!({ "kind": "idea", "columns": ["name", "independent_sources", "in_my_words"],
                "sort": [by("independent_sources", "DESC")] }),
        );
        let cells: Vec<(&str, Value)> = all.groups[0]
            .rows
            .iter()
            .map(|r| (r.item.name.as_str(), json!([r.cells[1], r.cells[2]])))
            .collect();
        let cell = |n: i32, own: bool| json!([{ "type": "number", "value": f64::from(n) }, { "type": "checkbox", "value": own }]);
        assert_eq!(
            cells,
            vec![
                ("Many", cell(4, true)),
                ("One", cell(1, false)),
                ("Old", cell(0, false))
            ]
        );
        let labels: Vec<&str> = all.columns.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, ["Name", "Support", "In my words"]);
        let of = |condition: Value| {
            let found = run(&index, json!({ "kind": "idea", "where": [condition] }));
            rows(&found).join(" ")
        };
        assert_eq!(of(whose("superseded_by", "empty", Value::Null)), "Many One");
        // A topic written in the text counts.
        assert_eq!(of(whose("all_topics", "empty", Value::Null)), "Many Old");
    }

    #[test]
    fn collections_boards_and_what_is_refused() {
        let (_d, _v, index) = fixture(SAMPLE);
        let boards = run(&index, json!({ "kind": "board" }));
        assert_eq!(rows(&boards), vec!["Map"]);
        assert!(matches!(
            boards.groups[0].rows[0].cells[1],
            Some(PropValue::DateTime(_))
        ));
        assert_eq!(
            run(&index, json!({ "kind": "board", "topic": "learning" })).total,
            0
        );
        for bad in [
            json!({}),
            json!({ "topic": "#" }),
            json!({ "kind": "idea", "where": [whose("created", "before", text("soon"))] }),
            json!({ "kind": "idea", "where": [whose("created", "is", Value::Null)] }),
        ] {
            assert_eq!(query(&index, &spec(bad)).unwrap_err().kind, "invalid");
        }
    }

    #[test]
    #[ignore = "benchmark: cargo test bench_collection -- --ignored --nocapture"]
    fn bench_collection() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::open(dir.path()).unwrap();
        for i in 0..100 {
            let listed: String = (0..19)
                .map(|j| format!("- [[Idea {}]]\n", i + j * 100))
                .collect();
            let text = format!(
                "---\ntype: source\nauthor: A{i}\ncreated: 2026-01-01\n---\n## Ideas\n{listed}"
            );
            vault
                .create_new(&format!("Sources/Source {i}.md"), &text)
                .unwrap();
        }
        for i in 0..5000 {
            let text = format!(
                "---\ntype: idea\nsource: \"[[Source {}]]\"\nimportance: {}\ncreated: 2026-{:02}-{:02}\ntags: [learning/t{}]\n---\nThe idea.\n\n## Connections\n- Source: [[Source {}]]\n- Supports: [[Idea {}]] (strong)\n- Applies to: [[Idea {}]] (weak)\n",
                i % 100,
                if i % 3 == 0 { "high" } else { "low" },
                1 + i % 12,
                1 + i % 28,
                i % 20,
                i % 100,
                (i + 1) % 5000,
                (i * 7) % 5000,
            );
            vault
                .create_new(&format!("Ideas/Idea {i}.md"), &text)
                .unwrap();
        }
        let index = Index::build(&vault).unwrap();
        let timed = |name: &str, given: Value| {
            let spec = spec(given);
            let start = std::time::Instant::now();
            let result = query(&index, &spec).unwrap();
            let took = start.elapsed();
            println!("{name}: {took:?} ({} rows)", result.total);
            assert!(took.as_millis() < 200, "{name}: {took:?}");
        };
        timed(
            "ideas, filtered, sorted, grouped, with connections",
            json!({ "kind": "idea", "topic": "learning",
                "where": [whose("importance", "not_empty", Value::Null)],
                "sort": [by("importance", "ASC"), by("created", "DESC")],
                "group": by("source", "ASC"),
                "columns": ["name", "importance", "source", "tags", "created", "connections"] }),
        );
        timed(
            "ideas by independent sources, with own words",
            json!({ "kind": "idea", "sort": [by("independent_sources", "DESC")],
                "columns": ["name", "importance", "source", "tags", "created",
                    "independent_sources", "in_my_words"] }),
        );
        timed("sources with idea counts", json!({ "kind": "source" }));
        timed(
            "ideas of one source",
            json!({ "kind": "idea", "source": "Source 3" }),
        );
        timed(
            "everything under a topic",
            json!({ "topic": "learning", "group": by("kind", "ASC") }),
        );
    }
}
