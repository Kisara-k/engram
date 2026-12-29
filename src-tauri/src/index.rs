//! The in-memory picture of the vault: every note's links, tags and names in Rust structures, plus
//! an in-memory SQLite FTS5 table for full-text search. Rebuilt when a vault opens; never persisted.
//!
//! `resolve` is the one place that decides what a link points to. Backlinks, the graph, health
//! checks and rename all go through it.

use crate::error::Result;
use crate::markdown::{
    self, Heading, Link, PropType, PropValue, Property, Relation, Strength, TieLine,
};
use crate::taxonomy::{self, KindDef};
use crate::vault::{self, FileEntry, ItemKind, Vault};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Mutex;

pub const MARK_OPEN: &str = "\u{e000}";
pub const MARK_CLOSE: &str = "\u{e001}";

#[derive(Debug, Clone)]
pub struct NoteRec {
    pub path: String,
    pub stem: String,
    /// The word its `type` holds; "note" for a built-in kind the owner took off the list.
    pub kind: String,
    /// The word as written, in lower case.
    word: String,
    of: Kind,
    pub mtime: i64,
    #[allow(dead_code)] // The view engine (V1) shows it as `file.ctime`.
    pub ctime: i64,
    pub hash: u64,
    pub words: usize,
    pub tags: Vec<String>,
    pub aliases: Vec<String>,
    pub links: Vec<Link>,
    pub link_context: Vec<String>,
    pub headings: Vec<Heading>,
    pub excerpt: String,
    /// Typed frontmatter, as `markdown::Parsed` reads it.
    pub props: Vec<Property>,
    /// Block ids with the line each is written on.
    pub blocks: Vec<(String, usize)>,
    /// 1-based line of the file where the body starts.
    pub body_line: usize,
    /// The connections written in the note.
    pub ties: Vec<TieLine>,
}

/// What a note is, by its `type` property; a canvas is a board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    Source,
    Idea,
    Concept,
    Question,
    Journal,
    Note,
    Board,
    /// One of the owner's (`taxonomy`). It behaves like an idea: it comes from a source, has
    /// connections, steps and evidence, and is compared with when a source is added.
    Own(&'static str),
}

/// The names of the owner's kinds, each kept once for as long as the app runs.
fn interned(name: &str) -> &'static str {
    static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut names = NAMES.lock().unwrap();
    if let Some(known) = names.get(name) {
        return known;
    }
    let kept: &'static str = Box::leak(name.to_string().into_boxed_str());
    names.insert(kept);
    kept
}

impl Serialize for Kind {
    fn serialize<S: serde::Serializer>(&self, to: S) -> std::result::Result<S::Ok, S::Error> {
        to.serialize_str(self.word())
    }
}

impl<'de> Deserialize<'de> for Kind {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> std::result::Result<Kind, D::Error> {
        Ok(Kind::named(&String::deserialize(from)?))
    }
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::Source,
        Kind::Idea,
        Kind::Concept,
        Kind::Question,
        Kind::Journal,
        Kind::Note,
        Kind::Board,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Kind::Source => "source",
            Kind::Idea => "idea",
            Kind::Concept => "concept",
            Kind::Question => "question",
            Kind::Journal => "journal",
            Kind::Note => "note",
            Kind::Board => "board",
            Kind::Own(name) => name,
        }
    }

    /// The kind a word names, whether or not the owner keeps it.
    pub fn named(word: &str) -> Kind {
        Kind::ALL
            .into_iter()
            .find(|k| k.word() == word)
            .unwrap_or_else(|| Kind::Own(interned(word)))
    }

    /// The kind of a note by the word its `type` holds; one that is not kept is a plain note.
    fn of(word: &str, kinds: &[KindDef]) -> Kind {
        match word {
            "source" => Kind::Source,
            "idea" => Kind::Idea,
            "concept" => Kind::Concept,
            word if kinds.iter().any(|k| k.name == word) => Kind::named(word),
            _ => Kind::Note,
        }
    }

    /// An idea or one of the owner's kinds.
    pub fn like_idea(self) -> bool {
        matches!(self, Kind::Idea | Kind::Own(_))
    }
}

/// An item of the second brain as lists show it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemRef {
    pub path: String,
    pub name: String,
    pub kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Importance {
    High,
    Low,
}

impl NoteRec {
    pub fn kind_of(&self) -> Kind {
        self.of
    }

    /// False for what only serves another item: a source's extracted text and the ingest log.
    pub fn is_item(&self) -> bool {
        !self.is_library() && self.path != "log.md"
    }

    /// A source's reading copy: library text, searched on its own and never counted, rewritten or
    /// tagged.
    pub fn is_library(&self) -> bool {
        self.kind == "source-text"
    }
    /// True when it names the newer idea that took its place.
    pub fn replaced(&self) -> bool {
        match self.prop("superseded_by") {
            Some(PropValue::Text(newer)) => !newer.trim().is_empty(),
            Some(PropValue::List(newer)) => !newer.is_empty(),
            _ => false,
        }
    }

    /// A note Engram wrote from other notes, such as a kept briefing. It is never evidence and
    /// never a source.
    pub fn by_engram(&self) -> bool {
        matches!(self.prop("written_by"), Some(PropValue::Text(s)) if s.eq_ignore_ascii_case("engram"))
    }

    /// A frontmatter value; names differing only in case are one.
    pub fn prop(&self, key: &str) -> Option<&PropValue> {
        self.props
            .iter()
            .find(|p| p.key.eq_ignore_ascii_case(key))
            .map(|p| &p.value)
    }

    /// The note the first wikilink of a property names, as written.
    pub fn link_prop(&self, key: &str) -> Option<String> {
        let texts: Vec<&String> = match self.prop(key)? {
            PropValue::Text(text) => vec![text],
            PropValue::List(items) => items.iter().collect(),
            _ => return None,
        };
        texts
            .into_iter()
            .find_map(|text| markdown::scan_links(text, 0).into_iter().next())
            .map(|link| link.target)
    }

    pub fn importance(&self) -> Option<Importance> {
        match self.prop("importance")? {
            PropValue::Text(s) if s.eq_ignore_ascii_case("high") => Some(Importance::High),
            PropValue::Text(s) if s.eq_ignore_ascii_case("low") => Some(Importance::Low),
            _ => None,
        }
    }

    /// The links written in the sections under a heading of this name, in order.
    pub fn links_under(&self, heading: &str) -> Vec<&Link> {
        let mut out = Vec::new();
        for (i, at) in self.headings.iter().enumerate() {
            if !at.text.eq_ignore_ascii_case(heading) {
                continue;
            }
            let end = self.headings[i + 1..]
                .iter()
                .find(|h| h.level <= at.level)
                .map_or(usize::MAX, |h| h.line);
            out.extend(
                self.links
                    .iter()
                    .filter(|l| l.line > at.line && l.line < end),
            );
        }
        out
    }
}

/// A connection with both ends resolved, seen from one of them.
#[derive(Debug, Clone, Copy)]
pub struct Connected<'a> {
    /// The other end.
    pub other: &'a NoteRec,
    pub relation: Relation,
    pub strength: Option<Strength>,
    /// True when the other note wrote it.
    pub incoming: bool,
    pub written: &'a TieLine,
}

/// What is kept of a canvas file.
#[derive(Debug, Clone)]
pub struct ItemRec {
    pub kind: ItemKind,
    pub mtime: i64,
    pub hash: u64,
    /// The files a canvas shows as cards, as written.
    pub files: Vec<String>,
}

/// A canvas in the listing.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ItemMeta {
    pub path: String,
    pub name: String,
    pub folder: String,
    pub kind: ItemKind,
    pub mtime: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct TagNode {
    /// The whole name, `a/b`.
    pub tag: String,
    /// The last level, `b`.
    pub name: String,
    /// Notes with exactly this tag.
    pub own: usize,
    /// Notes with this tag or one below it.
    pub count: usize,
    pub children: Vec<TagNode>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PropInfo {
    pub key: String,
    /// The type most of its filled values have; text when all are empty.
    #[serde(rename = "type")]
    pub kind: PropType,
    pub count: usize,
    /// The kinds of the items that carry it.
    pub used_by: BTreeSet<Kind>,
}

/// A heading's section or a block, for embeds and previews.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Section {
    pub text: String,
    /// The file line it starts on; none without an anchor or when the anchor is missing.
    pub line: Option<usize>,
    pub found: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct NoteMeta {
    /// A newer idea took its place (`superseded_by`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub replaced: bool,
    pub path: String,
    pub name: String,
    pub folder: String,
    pub kind: String,
    pub mtime: i64,
    pub words: usize,
    pub tags: Vec<String>,
    pub aliases: Vec<String>,
    pub excerpt: String,
    /// `NoteRec::is_item`: offered and listed as one of the user's own.
    pub item: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LinkRef {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub line: usize,
    pub context: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Outgoing {
    pub target: String,
    pub path: Option<String>,
    pub name: String,
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Related {
    pub path: String,
    pub name: String,
    pub kind: String,
    pub score: f32,
    pub reasons: Vec<String>,
    pub linked: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Connections {
    pub backlinks: Vec<LinkRef>,
    pub outgoing: Vec<Outgoing>,
    pub mentions: Vec<LinkRef>,
    pub related: Vec<Related>,
    pub headings: Vec<Heading>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchHit {
    pub path: String,
    pub name: String,
    pub kind: String,
    /// Excerpt with matches wrapped in MARK_OPEN / MARK_CLOSE.
    pub snippet: String,
    /// The passage of a reading copy the match is in (library search only).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block: Option<String>,
    /// The heading the excerpt stands under.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    pub matched: Matched,
    /// False when it holds only some of the words.
    pub all_words: bool,
    /// Found by words spelled nearly like those typed, because one of them is written nowhere.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub near: bool,
    /// A newer idea took its place (`superseded_by`): listed after everything else.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub replaced: bool,
}

/// Where the words of a search stand in a note, the best place first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Matched {
    Title,
    Alias,
    Heading,
    Text,
}

#[derive(Debug, Clone, Serialize)]
pub struct GraphNode {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub tags: Vec<String>,
    pub degree: usize,
    pub missing: bool,
}

/// One linked pair. Sent as `[source, target, strength, relation]`, so that a reader of the first
/// two still reads it.
#[derive(Debug, Clone, Serialize)]
#[serde(into = "(String, String, Option<Strength>, Option<Relation>)")]
pub struct GraphEdge {
    pub source: String,
    pub target: String,
    /// The strongest connection the source writes to the target.
    pub strength: Option<Strength>,
    /// What that connection says; `None` for a plain link.
    pub relation: Option<Relation>,
}

impl From<GraphEdge> for (String, String, Option<Strength>, Option<Relation>) {
    fn from(edge: GraphEdge) -> Self {
        (edge.source, edge.target, edge.strength, edge.relation)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Graph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TagCount {
    pub tag: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Unresolved {
    pub target: String,
    pub sources: Vec<LinkRef>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Stats {
    pub notes: usize,
    pub links: usize,
    pub words: usize,
    pub tags: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Health {
    pub unresolved: Vec<Unresolved>,
    pub orphans: Vec<NoteMeta>,
    pub empty: Vec<NoteMeta>,
    pub untagged: Vec<NoteMeta>,
    pub stats: Stats,
}

#[derive(Debug, PartialEq)]
pub enum Change {
    Unchanged,
    Updated,
    Removed,
}

#[derive(Default)]
struct Names {
    by_stem: HashMap<String, Vec<String>>,
    by_path: HashMap<String, String>,
    by_alias: HashMap<String, String>,
}

pub struct Index {
    /// The kinds the owner keeps beside the fixed ones.
    kinds: Vec<KindDef>,
    notes: BTreeMap<String, NoteRec>,
    items: BTreeMap<String, ItemRec>,
    names: Names,
    /// Per note, where each of its ties leads: its place in `ties` and the target's path.
    ties_out: HashMap<String, Vec<(usize, String)>>,
    /// Per target, the ties coming in: the writing note and the place in its `ties`.
    ties_in: HashMap<String, Vec<(String, usize)>>,
    /// Every longer word written in the notes, and in the library, with its `letters`, for typing
    /// errors. Only grows:
    /// whether a word is still there is asked of the full-text table.
    vocabulary: [HashMap<String, u64>; 2],
    conn: Connection,
}

pub fn content_hash(content: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    content.hash(&mut hasher);
    hasher.finish()
}

const ATTACHMENTS: &[&str] = &[
    "png",
    "jpg",
    "jpeg",
    "gif",
    "svg",
    "webp",
    "bmp",
    "pdf",
    "mp3",
    "mp4",
    "wav",
    "mov",
    "webm",
    "canvas",
    "base",
    "excalidraw",
];

fn is_attachment(target: &str) -> bool {
    target
        .rsplit_once('.')
        .map(|(_, ext)| ATTACHMENTS.contains(&ext.to_lowercase().as_str()))
        .unwrap_or(false)
}

const STOPWORDS: &[&str] = &[
    "about", "above", "after", "again", "also", "among", "another", "because", "been", "before",
    "being", "below", "between", "both", "cannot", "could", "does", "doing", "down", "during",
    "each", "either", "even", "every", "from", "further", "have", "having", "here", "however",
    "into", "itself", "just", "like", "many", "might", "more", "most", "much", "must", "only",
    "other", "ought", "over", "same", "should", "since", "some", "such", "than", "that", "their",
    "theirs", "them", "then", "there", "these", "they", "this", "those", "through", "thus",
    "under", "until", "upon", "very", "what", "when", "where", "which", "while", "will", "with",
    "within", "without", "would", "your", "yours", "were", "whom", "whose", "note", "notes",
    "source", "idea", "ideas", "concept", "concepts", "related", "type", "tags", "created", "http",
    "https",
];

/// How much a match counts by its column: path, title, aliases, headings, body.
const WEIGHTS: &str = "0.0, 6.0, 5.0, 3.0, 1.0";

/// A tag as the tree compares it: empty levels dropped.
fn tag_key(tag: &str) -> String {
    tag.split('/')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

/// Words worth searching for: lowercased, at least 3 letters, no stopwords.
pub fn key_terms(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 3)
        .map(str::to_lowercase)
        .filter(|w| !STOPWORDS.contains(&w.as_str()) && !w.chars().all(|c| c.is_ascii_digit()))
        .collect()
}

/// The most frequent key terms of a text, most frequent first.
pub fn top_terms(text: &str, n: usize) -> Vec<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for term in key_terms(text) {
        if term.chars().count() >= 4 {
            *counts.entry(term).or_default() += 1;
        }
    }
    let mut ranked: Vec<(String, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    ranked.into_iter().take(n).map(|(t, _)| t).collect()
}

/// The `file` of every file card of a canvas; nothing when the text is not a canvas.
fn canvas_files(content: &str) -> Vec<String> {
    let Ok(canvas) = serde_json::from_str::<serde_json::Value>(content) else {
        return Vec::new();
    };
    canvas["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|node| node["type"] == "file")
        .filter_map(|node| node["file"].as_str().map(str::to_string))
        .collect()
}

fn fts_or(terms: &[String]) -> String {
    terms
        .iter()
        .map(|t| format!("\"{}\"", t.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" OR ")
}

fn words_of(query: &str) -> Vec<String> {
    query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// The letters a word may differ by and still be taken for the one typed.
fn tolerance(word: &str) -> usize {
    match word.chars().count() {
        _ if word.chars().any(|c| c.is_ascii_digit()) => 0,
        0..=3 => 0,
        4..=5 => 1,
        _ => 2,
    }
}

/// The letters of a word as a set of bits: words that differ in more of them than a word may differ
/// by need no closer look.
fn letters(word: &str) -> u64 {
    word.chars()
        .fold(0, |set, c| set | 1 << (u32::from(c) % 64))
}

/// Typing errors between two words: letters missing, added, wrong or swapped with the next one.
/// While the word is still being typed (`open`), only the best fitting beginning of `other` counts.
fn typing_errors(typed: &[char], other: &[char], open: bool) -> usize {
    let mut before: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=other.len()).collect();
    for i in 1..=typed.len() {
        let mut row = vec![i];
        for j in 1..=other.len() {
            let same = typed[i - 1] == other[j - 1];
            let mut cost = (last[j - 1] + usize::from(!same))
                .min(last[j] + 1)
                .min(row[j - 1] + 1);
            if i > 1 && j > 1 && typed[i - 1] == other[j - 2] && typed[i - 2] == other[j - 1] {
                cost = cost.min(before[j - 2] + 1);
            }
            row.push(cost);
        }
        before = std::mem::replace(&mut last, row);
    }
    if open {
        last.into_iter().min().unwrap_or_default()
    } else {
        last[other.len()]
    }
}

/// Around the first match of a marked line, at most `EXCERPT` characters.
fn cropped(line: &str) -> String {
    const EXCERPT: usize = 180;
    const LEAD: usize = 60;
    let chars: Vec<char> = line.trim().chars().collect();
    if chars.len() <= EXCERPT {
        return chars.into_iter().collect();
    }
    let [open, close] = [MARK_OPEN, MARK_CLOSE].map(|m| m.chars().next().unwrap_or_default());
    let first = chars.iter().position(|c| *c == open).unwrap_or(0);
    let mut start = first.saturating_sub(LEAD);
    if start > 0 {
        // At the beginning of a word.
        start = (start..first)
            .find(|i| chars[*i].is_whitespace())
            .map_or(first, |i| i + 1);
    }
    let mut end = (start + EXCERPT).min(chars.len());
    if end < chars.len() {
        end = (first + 1..end)
            .rev()
            .find(|i| chars[*i].is_whitespace())
            .unwrap_or(end);
    }
    let shown = &chars[start..end];
    let count = |mark: char| shown.iter().filter(|c| **c == mark).count();
    let mut out = String::new();
    if start > 0 {
        out.push('…');
    }
    out.extend(shown);
    if count(open) > count(close) {
        out.push(close);
    }
    if end < chars.len() {
        out.push('…');
    }
    out
}

/// How a note's `type` is shown: a built-in kind that is off the list reads as a plain note.
fn shown_word(word: &str, kinds: &[KindDef]) -> String {
    let off = taxonomy::REMOVABLE.contains(&word) && !kinds.iter().any(|k| k.name == word);
    if off { "note" } else { word }.to_string()
}

impl Index {
    /// Sorts every note by these kinds from now on.
    pub fn set_kinds(&mut self, kinds: Vec<KindDef>) {
        for rec in self.notes.values_mut() {
            rec.of = Kind::of(&rec.word, &kinds);
            rec.kind = shown_word(&rec.word, &kinds);
        }
        self.kinds = kinds;
    }

    /// The owner's own kinds.
    pub fn own_kinds(&self) -> impl Iterator<Item = &KindDef> {
        self.kinds.iter().filter(|k| k.is_own())
    }

    /// Read again from disk, with the same kinds.
    pub fn rebuilt(&self, vault: &Vault) -> Result<Index> {
        let mut index = Index::build(vault)?;
        index.set_kinds(self.kinds.clone());
        Ok(index)
    }

    /// The ideas and the notes of the owner's kinds, by path.
    pub fn idea_paths(&self) -> Vec<String> {
        self.notes
            .iter()
            .filter(|(_, r)| r.of.like_idea())
            .map(|(path, _)| path.clone())
            .collect()
    }

    pub fn new() -> Result<Index> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(
            "CREATE VIRTUAL TABLE fts USING fts5(path UNINDEXED, title, aliases, headings, body, library UNINDEXED, tokenize='porter unicode61');",
        )?;
        Ok(Index {
            notes: BTreeMap::new(),
            items: BTreeMap::new(),
            names: Names::default(),
            kinds: taxonomy::default_kinds(),
            ties_out: HashMap::new(),
            ties_in: HashMap::new(),
            vocabulary: Default::default(),
            conn,
        })
    }

    pub fn build(vault: &Vault) -> Result<Index> {
        let mut index = Index::new()?;
        let entries = vault.list_items()?;
        index.conn.execute_batch("BEGIN")?;
        for entry in entries {
            if let Ok(content) = vault.read(&entry.path) {
                index.put(&entry, &content)?;
            }
        }
        index.conn.execute_batch("COMMIT")?;
        index.rebuild_names();
        Ok(index)
    }

    fn put(&mut self, entry: &FileEntry, content: &str) -> Result<()> {
        let path = entry.path.as_str();
        let kind = vault::item_kind(path).unwrap_or(ItemKind::Note);
        if kind != ItemKind::Note {
            let files = match kind {
                ItemKind::Canvas => canvas_files(content),
                _ => Vec::new(),
            };
            self.items.insert(
                path.to_string(),
                ItemRec {
                    kind,
                    mtime: entry.mtime,
                    hash: content_hash(content),
                    files,
                },
            );
            return Ok(());
        }
        let parsed = markdown::parse(content);
        let lines: Vec<&str> = content.lines().collect();
        let stem = vault::stem_of(path).to_string();
        // The type alone says what a note is; the folder is never read for it.
        let kind = match parsed.note_type() {
            Some(t) => t.to_lowercase(),
            None => "note".to_string(),
        };
        let library = kind == "source-text";
        let ties = if library || path == "log.md" {
            Vec::new()
        } else {
            markdown::ties(content)
        };
        // What a source's own text writes is not the owner's: only the properties of its reading
        // copy link and nothing in it is a tag.
        let body_line = content[..parsed.body_start].matches('\n').count() + 1;
        let aliases = parsed.aliases();
        let (mut links, mut tags) = (parsed.links, parsed.tags);
        if library {
            links.retain(|l| l.line < body_line);
            tags.clear();
        }
        let link_context = links
            .iter()
            .map(|l| {
                let line = lines.get(l.line - 1).map(|s| s.trim()).unwrap_or("");
                line.chars().take(240).collect()
            })
            .collect();
        let rec = NoteRec {
            path: path.to_string(),
            of: Kind::of(&kind, &self.kinds),
            kind: shown_word(&kind, &self.kinds),
            word: kind,
            mtime: entry.mtime,
            ctime: entry.ctime,
            hash: content_hash(content),
            words: markdown::word_count(content),
            aliases,
            body_line,
            blocks: parsed.blocks,
            props: parsed.props,
            excerpt: markdown::excerpt(content, 180),
            tags,
            links,
            link_context,
            headings: parsed.headings,
            stem: stem.clone(),
            ties,
        };
        // Looks through every row, so only for a note that has one.
        if self.notes.contains_key(path) {
            self.conn
                .execute("DELETE FROM fts WHERE path = ?1", params![path])?;
        }
        let aliases = rec.aliases.join("\n");
        let headings: Vec<&str> = rec.headings.iter().map(|h| h.text.as_str()).collect();
        let body = markdown::body(content);
        self.conn.execute(
            "INSERT INTO fts(path, title, aliases, headings, body, library) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![path, stem, aliases, headings.join("\n"), body, library],
        )?;
        let known = &mut self.vocabulary[usize::from(library)];
        for text in [stem.as_str(), &aliases, body] {
            let text = text.to_lowercase();
            for word in text.split(|c: char| !c.is_alphanumeric()) {
                if (4..=40).contains(&word.len()) && !known.contains_key(word) {
                    known.insert(word.to_string(), letters(word));
                }
            }
        }
        self.notes.insert(path.to_string(), rec);
        Ok(())
    }

    fn rebuild_names(&mut self) {
        let mut names = Names::default();
        for rec in self.notes.values() {
            names
                .by_stem
                .entry(rec.stem.to_lowercase())
                .or_default()
                .push(rec.path.clone());
            let key = rec.path[..rec.path.len() - 3].to_lowercase();
            names.by_path.insert(key, rec.path.clone());
        }
        // Aliases never shadow a real note name; the first note (by path) claiming an alias keeps it.
        for rec in self.notes.values() {
            for alias in &rec.aliases {
                let key = alias.to_lowercase();
                if !names.by_stem.contains_key(&key) {
                    names
                        .by_alias
                        .entry(key)
                        .or_insert_with(|| rec.path.clone());
                }
            }
        }
        for paths in names.by_stem.values_mut() {
            paths.sort_by(|a, b| {
                a.matches('/')
                    .count()
                    .cmp(&b.matches('/').count())
                    .then(a.cmp(b))
            });
        }
        self.names = names;
        self.rebuild_ties();
    }

    /// Where ties lead depends on every name, so they are resolved again with the names.
    fn rebuild_ties(&mut self) {
        let mut out: HashMap<String, Vec<(usize, String)>> = HashMap::new();
        let mut into: HashMap<String, Vec<(String, usize)>> = HashMap::new();
        for rec in self.notes.values() {
            for (i, tie) in rec.ties.iter().enumerate() {
                let Some(target) = self.resolve(&tie.target, &rec.path) else {
                    continue;
                };
                if target == rec.path {
                    continue;
                }
                into.entry(target.clone())
                    .or_default()
                    .push((rec.path.clone(), i));
                out.entry(rec.path.clone()).or_default().push((i, target));
            }
        }
        self.ties_out = out;
        self.ties_in = into;
    }

    /// The connections of a note from both ends: those it writes, then those written to it.
    pub fn ties_of<'a>(&'a self, rel: &str) -> Vec<Connected<'a>> {
        let mut found = Vec::new();
        if let Some(rec) = self.notes.get(rel) {
            for (i, target) in self.ties_out.get(rel).into_iter().flatten() {
                if let Some(other) = self.notes.get(target) {
                    found.push((other, &rec.ties[*i], false));
                }
            }
        }
        for (source, i) in self.ties_in.get(rel).into_iter().flatten() {
            if let Some(other) = self.notes.get(source) {
                found.push((other, &other.ties[*i], true));
            }
        }
        found
            .into_iter()
            .map(|(other, written, incoming)| Connected {
                other,
                relation: written.relation,
                strength: written.strength,
                incoming,
                written,
            })
            .collect()
    }

    /// How many connections with a relation and a strength a note has, from both ends.
    pub fn connection_count(&self, rel: &str) -> usize {
        self.ties_of(rel)
            .into_iter()
            .filter(|t| t.strength.is_some())
            .map(|t| (t.relation, t.other.path.as_str()))
            .collect::<HashSet<_>>()
            .len()
    }

    /// The note a link property of a note leads to, as `source: "[[X]]"`.
    pub fn linked_by(&self, rec: &NoteRec, key: &str) -> Option<&NoteRec> {
        let target = rec.link_prop(key)?;
        self.notes.get(&self.resolve(&target, &rec.path)?)
    }

    /// The idea that replaced this one, by its `superseded_by: "[[Newer idea]]"`. `None` when it
    /// still stands, and when the newer one is gone.
    pub fn superseded(&self, rel: &str) -> Option<ItemRef> {
        let rec = self.notes.get(rel)?;
        self.linked_by(rec, "superseded_by")
            .filter(|newer| newer.path != rec.path)
            .map(crate::knowledge::item_ref)
    }

    /// The sources of a note, each once with the passages its `Source` lines name: the one of its
    /// `source` property first, then those of the further lines.
    pub fn sources_of<'a>(&'a self, rec: &'a NoteRec) -> Vec<(&'a NoteRec, Vec<&'a str>)> {
        let mut out: Vec<(&NoteRec, Vec<&str>)> = Vec::new();
        // A journal entry or a note read where it is is a source of its ideas too.
        let is_source = |r: &NoteRec| {
            matches!(r.kind_of(), Kind::Source | Kind::Journal | Kind::Note) && !r.by_engram()
        };
        if let Some(first) = self.linked_by(rec, "source")
            && is_source(first)
        {
            out.push((first, Vec::new()));
        }
        for (i, target) in self.ties_out.get(&rec.path).into_iter().flatten() {
            let tie = &rec.ties[*i];
            if tie.relation != Relation::Source {
                continue;
            }
            let Some(source) = self.notes.get(target).filter(|r| is_source(r)) else {
                continue;
            };
            let at = match out.iter().position(|(s, _)| s.path == source.path) {
                Some(at) => at,
                None => {
                    out.push((source, Vec::new()));
                    out.len() - 1
                }
            };
            if let Some(passage) = tie.passage.as_deref()
                && !out[at].1.contains(&passage)
            {
                out[at].1.push(passage);
            }
        }
        out
    }

    /// The ideas a note lists under its `## Ideas` heading, with their place in the list.
    pub fn listed_ideas(&self, rec: &NoteRec) -> HashMap<String, usize> {
        let mut out = HashMap::new();
        for link in rec.links_under("Ideas") {
            let Some(path) = self.resolve(&link.target, &rec.path) else {
                continue;
            };
            if self
                .notes
                .get(&path)
                .is_some_and(|n| n.kind_of().like_idea())
            {
                let place = out.len();
                out.entry(path).or_insert(place);
            }
        }
        out
    }

    /// Per source, its ideas: those naming it in `source` and those it lists.
    pub fn source_ideas(&self) -> HashMap<String, BTreeSet<String>> {
        let mut out: HashMap<String, BTreeSet<String>> = HashMap::new();
        for rec in self.notes.values() {
            match rec.kind_of() {
                Kind::Idea | Kind::Own(_) => {
                    for (source, _) in self.sources_of(rec) {
                        out.entry(source.path.clone())
                            .or_default()
                            .insert(rec.path.clone());
                    }
                }
                Kind::Source => {
                    let listed = self.listed_ideas(rec);
                    if !listed.is_empty() {
                        out.entry(rec.path.clone())
                            .or_default()
                            .extend(listed.into_keys());
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Reads one file from disk into the index, or drops it when the file is gone.
    pub fn update_file(&mut self, vault: &Vault, rel: &str) -> Result<Change> {
        let change = self.take_in(vault, rel)?;
        if !matches!(change, Change::Unchanged) {
            self.rebuild_names();
        }
        Ok(change)
    }

    /// Resolves names and connections after `take_in`.
    pub fn resolve_names(&mut self) {
        self.rebuild_names();
    }

    /// Brings in several files. Names and connections are resolved once at the end, not once a
    /// file.
    pub fn update_files<'a>(
        &mut self,
        vault: &Vault,
        rels: impl IntoIterator<Item = &'a str>,
    ) -> Result<()> {
        let outcome = rels
            .into_iter()
            .try_for_each(|rel| self.take_in(vault, rel).map(|_| ()));
        self.rebuild_names();
        outcome
    }

    /// Reads one file into the index. Names and connections stay as they were until
    /// `resolve_names`, for a caller that brings in many.
    pub fn take_in(&mut self, vault: &Vault, rel: &str) -> Result<Change> {
        if !vault::is_item_path(rel) {
            return Ok(Change::Unchanged);
        }
        let abs = vault.abs(rel)?;
        let Ok(meta) = std::fs::metadata(&abs) else {
            return Ok(if self.drop_entry(rel)? {
                Change::Removed
            } else {
                Change::Unchanged
            });
        };
        let content = vault.read(rel)?;
        let held = self.notes.get(rel).map(|n| n.hash);
        if held.or_else(|| self.items.get(rel).map(|i| i.hash)) == Some(content_hash(&content)) {
            return Ok(Change::Unchanged);
        }
        // A file renamed by letter case only keeps one entry.
        let stale: Vec<String> = self
            .notes
            .keys()
            .chain(self.items.keys())
            .filter(|k| k.as_str() != rel && k.to_lowercase() == rel.to_lowercase())
            .cloned()
            .collect();
        for key in stale {
            self.drop_entry(&key)?;
        }
        let entry = FileEntry {
            path: rel.to_string(),
            mtime: vault::mtime_of(&meta),
            ctime: vault::ctime_of(&meta),
        };
        self.put(&entry, &content)?;
        Ok(Change::Updated)
    }

    pub fn remove(&mut self, rel: &str) -> Result<bool> {
        let existed = self.drop_entry(rel)?;
        if existed {
            self.rebuild_names();
        }
        Ok(existed)
    }

    fn drop_entry(&mut self, rel: &str) -> Result<bool> {
        if self.items.remove(rel).is_some() {
            return Ok(true);
        }
        let existed = self.notes.remove(rel).is_some();
        if existed {
            self.conn
                .execute("DELETE FROM fts WHERE path = ?1", params![rel])?;
        }
        Ok(existed)
    }

    pub fn len(&self) -> usize {
        self.notes.len()
    }

    pub fn get(&self, rel: &str) -> Option<&NoteRec> {
        self.notes.get(rel)
    }

    pub fn contains_path_ci(&self, rel: &str) -> bool {
        if vault::item_kind(rel) != Some(ItemKind::Note) {
            let rel = rel.to_lowercase();
            return self.items.keys().any(|k| k.to_lowercase() == rel);
        }
        let rel = rel.to_lowercase();
        rel.len() > 3 && self.names.by_path.contains_key(&rel[..rel.len() - 3])
    }

    fn meta_of(rec: &NoteRec) -> NoteMeta {
        NoteMeta {
            replaced: rec.replaced(),
            path: rec.path.clone(),
            name: rec.stem.clone(),
            folder: vault::folder_of(&rec.path).to_string(),
            kind: rec.kind.clone(),
            mtime: rec.mtime,
            words: rec.words,
            tags: rec.tags.clone(),
            aliases: rec.aliases.clone(),
            excerpt: rec.excerpt.clone(),
            item: rec.is_item(),
        }
    }

    /// The canvases of the vault.
    pub fn items(&self) -> Vec<ItemMeta> {
        self.items
            .iter()
            .map(|(path, rec)| ItemMeta {
                path: path.clone(),
                name: vault::name_of(path).to_string(),
                folder: vault::folder_of(path).to_string(),
                kind: rec.kind,
                mtime: rec.mtime,
            })
            .collect()
    }

    /// Canvases with a card showing a file whose path passes `test`.
    pub fn canvases_showing(&self, test: impl Fn(&str) -> bool) -> Vec<String> {
        self.items
            .iter()
            .filter(|(_, rec)| rec.files.iter().any(|f| test(f)))
            .map(|(path, _)| path.clone())
            .collect()
    }

    /// Every note, for knowledge and the collections.
    pub fn records(&self) -> impl Iterator<Item = &NoteRec> {
        self.notes.values()
    }

    fn anchor_in(&self, rec: &NoteRec, body: &[&str], anchor: &str) -> Option<(usize, usize)> {
        markdown::anchor_range(body, rec.body_line, &rec.headings, &rec.blocks, anchor)
    }

    /// The line a `#Heading`, `#Heading#Sub` or `#^id` anchor of a note starts on.
    #[allow(dead_code)] // Commands use `section`; this is for callers that only need the line.
    pub fn anchor(&self, rel: &str, anchor: &str) -> Option<usize> {
        let rec = self.notes.get(rel)?;
        let text = self.body_of(rel);
        let body: Vec<&str> = text.lines().collect();
        self.anchor_in(rec, &body, anchor).map(|(start, _)| start)
    }

    /// The text of a note, or of the heading section or block the anchor names, at most `limit`
    /// characters. `None` when there is no such note.
    pub fn section(&self, rel: &str, anchor: Option<&str>, limit: usize) -> Option<Section> {
        let rec = self.notes.get(rel)?;
        let text = self.body_of(rel);
        let body: Vec<&str> = text.lines().collect();
        let Some(anchor) = anchor else {
            return Some(Section {
                text: markdown::text_of(&body, limit),
                line: None,
                found: true,
            });
        };
        Some(match self.anchor_in(rec, &body, anchor) {
            Some((start, end)) => Section {
                text: markdown::text_of(&body[start - rec.body_line..=end - rec.body_line], limit),
                line: Some(start),
                found: true,
            },
            None => Section {
                text: String::new(),
                line: None,
                found: false,
            },
        })
    }

    /// The tree of nested tags (`a/b` is below `a`), siblings by name.
    pub fn tag_tree(&self) -> Vec<TagNode> {
        #[derive(Default)]
        struct Node {
            own: usize,
            count: usize,
            children: BTreeMap<String, Node>,
        }
        let mut root = Node::default();
        for rec in self.notes.values().filter(|r| !r.is_library()) {
            let own: HashSet<String> = rec.tags.iter().map(|t| tag_key(t)).collect();
            let mut all: HashSet<String> = HashSet::new();
            for tag in &own {
                let mut prefix = String::new();
                for part in tag.split('/') {
                    if !prefix.is_empty() {
                        prefix.push('/');
                    }
                    prefix.push_str(part);
                    all.insert(prefix.clone());
                }
            }
            for tag in all.iter().filter(|t| !t.is_empty()) {
                let node = tag.split('/').fold(&mut root, |node, part| {
                    node.children.entry(part.to_string()).or_default()
                });
                node.count += 1;
                node.own += usize::from(own.contains(tag));
            }
        }
        fn build(prefix: &str, children: BTreeMap<String, Node>) -> Vec<TagNode> {
            children
                .into_iter()
                .map(|(name, node)| {
                    let tag = if prefix.is_empty() {
                        name.clone()
                    } else {
                        format!("{prefix}/{name}")
                    };
                    TagNode {
                        own: node.own,
                        count: node.count,
                        children: build(&tag, node.children),
                        tag,
                        name,
                    }
                })
                .collect()
        }
        build("", root.children)
    }

    /// The notes with a tag or one below it.
    #[allow(dead_code)] // The tag rename (M2) finds its notes with it.
    pub fn notes_with_tag(&self, tag: &str) -> Vec<String> {
        let wanted = tag_key(&markdown::clean_tag(tag));
        let below = format!("{wanted}/");
        self.notes
            .values()
            .filter(|n| !n.is_library())
            .filter(|n| {
                n.tags.iter().any(|t| {
                    let t = tag_key(t);
                    t == wanted || t.starts_with(&below)
                })
            })
            .map(|n| n.path.clone())
            .collect()
    }

    /// Every property name in the vault, the most used first. Names differing only in case are one.
    pub fn props_catalogue(&self) -> Vec<PropInfo> {
        type Found = (String, usize, BTreeMap<PropType, usize>, BTreeSet<Kind>);
        let mut found: BTreeMap<String, Found> = BTreeMap::new();
        for rec in self.notes.values().filter(|r| !r.is_library()) {
            for prop in &rec.props {
                let entry = found
                    .entry(prop.key.to_lowercase())
                    .or_insert_with(|| (prop.key.clone(), 0, BTreeMap::new(), BTreeSet::new()));
                entry.1 += 1;
                entry.3.insert(rec.kind_of());
                if prop.editable && !prop.value.is_empty() {
                    *entry.2.entry(prop.value.kind()).or_default() += 1;
                }
            }
        }
        let mut out: Vec<PropInfo> = found
            .into_values()
            .map(|(key, count, types, used_by)| PropInfo {
                used_by,
                kind: types
                    .into_iter()
                    .rev()
                    .max_by_key(|(_, n)| *n)
                    .map_or(PropType::Text, |(kind, _)| kind),
                key,
                count,
            })
            .collect();
        out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.key.cmp(&b.key)));
        out
    }

    pub fn meta(&self, rel: &str) -> Option<NoteMeta> {
        self.notes.get(rel).map(Self::meta_of)
    }

    pub fn list(&self) -> Vec<NoteMeta> {
        self.notes.values().map(Self::meta_of).collect()
    }

    /// What a link target points to, seen from the note at `from`. Obsidian's "shortest path" rule:
    /// a bare name matches a note of that name anywhere (the same folder first, then the shallowest),
    /// a path matches that path or any path ending with it, then aliases.
    pub fn resolve(&self, target: &str, from: &str) -> Option<String> {
        // `[[#Heading]]` points into the note it is written in.
        if target.trim().is_empty() {
            return self.notes.contains_key(from).then(|| from.to_string());
        }
        let t = target.trim().replace('\\', "/");
        let t = t.trim_start_matches("./");
        let lower = t.to_lowercase();
        let lower = lower.strip_suffix(".md").unwrap_or(&lower);
        if lower.is_empty() {
            return None;
        }
        if lower.contains('/') {
            if let Some(path) = self.names.by_path.get(lower.trim_start_matches('/')) {
                return Some(path.clone());
            }
            let suffix = format!("/{}", lower.trim_start_matches('/'));
            let mut hits: Vec<&String> = self
                .names
                .by_path
                .iter()
                .filter(|(k, _)| k.ends_with(&suffix))
                .map(|(_, v)| v)
                .collect();
            hits.sort_by(|a, b| a.len().cmp(&b.len()).then(a.cmp(b)));
            return hits.first().map(|p| (*p).clone());
        }
        if let Some(paths) = self.names.by_stem.get(lower) {
            let here = vault::folder_of(from).to_lowercase();
            return paths
                .iter()
                .find(|p| vault::folder_of(p).to_lowercase() == here)
                .or(paths.first())
                .cloned();
        }
        self.names.by_alias.get(lower).cloned()
    }

    /// True when a bare name would be ambiguous or would not reach `path` from `from`.
    pub fn link_text_for(&self, path: &str, from: &str) -> String {
        let stem = vault::stem_of(path);
        match self.resolve(stem, from) {
            Some(p) if p == path => stem.to_string(),
            _ => path[..path.len() - 3].to_string(),
        }
    }

    /// Notes with at least one link that resolves to `rel`.
    pub fn linking_sources(&self, rel: &str) -> Vec<String> {
        self.notes
            .values()
            .filter(|n| {
                n.path != rel
                    && n.links
                        .iter()
                        .any(|l| self.resolve(&l.target, &n.path).as_deref() == Some(rel))
            })
            .map(|n| n.path.clone())
            .collect()
    }

    pub(crate) fn body_of(&self, rel: &str) -> String {
        self.conn
            .query_row("SELECT body FROM fts WHERE path = ?1", params![rel], |r| {
                r.get(0)
            })
            .unwrap_or_default()
    }

    /// True when a reading copy's text is no longer what it was written as. Its reader's
    /// highlights do not count.
    pub fn edited(&self, rel: &str) -> bool {
        self.notes.get(rel).is_some_and(|rec| {
            let Some(PropValue::Text(hash)) = rec.prop("sha256") else {
                return false;
            };
            let body = self.body_of(rel);
            *hash != crate::library::hash(&body)
                && *hash != crate::library::hash(&crate::marks::without_highlights(&body))
        })
    }

    /// The first sentence of a note's first line of prose.
    pub fn opening(&self, rel: &str) -> Option<String> {
        let body = self.body_of(rel);
        let line = body.lines().map(str::trim).find(|l| {
            !l.is_empty() && !l.starts_with(['#', '-', '*', '>', '|', '!']) && !l.starts_with("```")
        })?;
        let end = [". ", "? ", "! "]
            .iter()
            .filter_map(|stop| line.find(stop))
            .min()
            .map_or(line.len(), |at| at + 1);
        Some(line[..end].chars().take(240).collect())
    }

    /// Full-text matches among the notes, or among the reading copies of the library. The one kind
    /// is told from the other inside the query, so the other never takes a place under the limit.
    fn fts_query(&self, query: &str, limit: usize, library: bool) -> Vec<(String, String)> {
        let sql = format!(
            "SELECT path, snippet(fts, 4, '{MARK_OPEN}', '{MARK_CLOSE}', '…', 18) FROM fts WHERE fts MATCH ?1 AND library = ?3 ORDER BY bm25(fts, {WEIGHTS}) LIMIT ?2"
        );
        let Ok(mut stmt) = self.conn.prepare(&sql) else {
            return Vec::new();
        };
        stmt.query_map(params![query, limit as i64, library], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
    }

    fn hit(&self, path: &str, snippet: String, matched: Matched) -> Option<SearchHit> {
        let rec = self.notes.get(path)?;
        Some(SearchHit {
            path: rec.path.clone(),
            name: rec.stem.clone(),
            kind: rec.kind.clone(),
            snippet,
            block: None,
            section: None,
            matched,
            all_words: false,
            near: false,
            replaced: rec.replaced(),
        })
    }

    /// Search as the user types, the best first: the title, an alias, a heading, then the text with
    /// every word, in any form and order; then what holds only some of the words. A word written
    /// nowhere is read as the nearest ones that are. Replaced ideas come last.
    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchHit> {
        self.search_in(query, limit, false)
    }

    /// The same over the library's reading copies only; a match in the text names its passage.
    pub fn search_library(&self, query: &str, limit: usize) -> Vec<SearchHit> {
        self.search_in(query, limit, true)
    }

    /// Paths and rows matching a full-text expression, best first.
    fn matches(&self, query: &str, limit: usize, library: bool) -> Vec<(String, i64)> {
        let sql = format!(
            "SELECT path, rowid FROM fts WHERE fts MATCH ?1 AND library = ?3 ORDER BY bm25(fts, {WEIGHTS}) LIMIT ?2"
        );
        let Ok(mut stmt) = self.conn.prepare_cached(&sql) else {
            return Vec::new();
        };
        stmt.query_map(params![query, limit as i64, library], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
    }

    fn written(&self, query: &str, library: bool) -> bool {
        self.conn
            .prepare_cached("SELECT 1 FROM fts WHERE fts MATCH ?1 AND library = ?2 LIMIT 1")
            .and_then(|mut stmt| stmt.exists(params![query, library]))
            .unwrap_or(false)
    }

    /// The written words nearest to one that is written nowhere, the fewest typing errors only.
    fn nearest(&self, word: &str, open: bool, library: bool) -> Vec<String> {
        const MOST: usize = 8;
        let allowed = tolerance(word);
        let typed: Vec<char> = word.chars().collect();
        let wanted = letters(word);
        let mut near: Vec<(usize, usize, &str)> =
            self.vocabulary[usize::from(library)]
                .iter()
                .filter(|(_, has)| (wanted & !*has).count_ones() as usize <= allowed)
                .filter_map(|(known, _)| {
                    let other: Vec<char> = known.chars().collect();
                    if other.len() + allowed < typed.len()
                        || (!open && other.len() > typed.len() + allowed)
                    {
                        return None;
                    }
                    let errors = typing_errors(&typed, &other, open);
                    // Two errors and another first letter is mostly another word.
                    (errors <= allowed && (errors < 2 || typed.first() == other.first()))
                        .then_some((errors, other.len(), known.as_str()))
                })
                .collect();
        near.sort_unstable();
        let mut out: Vec<String> = Vec::new();
        let mut fewest = allowed;
        for (errors, _, known) in near {
            if out.len() == MOST || errors > fewest {
                break;
            }
            if self.written(&format!("\"{known}\""), library) {
                fewest = errors;
                out.push(known.to_string());
            }
        }
        out
    }

    /// The line of a note that says best why it was found, with the matches marked, the heading it
    /// stands under and the passage id that follows it. `None` when the text holds no match.
    fn found_line(
        &self,
        rec: &NoteRec,
        row: i64,
        query: &str,
        matched: Matched,
    ) -> Option<(String, Option<String>, Option<String>)> {
        let marked: String = self
            .conn
            .prepare_cached(&format!(
                "SELECT highlight(fts, 4, '{MARK_OPEN}', '{MARK_CLOSE}') FROM fts WHERE fts MATCH ?1 AND rowid = ?2"
            ))
            .and_then(|mut stmt| stmt.query_row(params![query, row], |r| r.get(0)))
            .ok()?;
        let lines: Vec<&str> = marked.lines().collect();
        let is_heading = |at: usize| rec.headings.iter().any(|h| h.line == rec.body_line + at);
        let mut best: Option<(usize, usize)> = None;
        for (at, line) in lines.iter().enumerate() {
            let words: HashSet<String> = line
                .split(MARK_OPEN)
                .skip(1)
                .filter_map(|part| part.split(MARK_CLOSE).next())
                .map(str::to_lowercase)
                .collect();
            if words.is_empty() || (matched == Matched::Heading && !is_heading(at)) {
                continue;
            }
            if best.is_none_or(|(most, _)| words.len() > most) {
                best = Some((words.len(), at));
            }
        }
        let (_, at) = best?;
        let id = markdown::block_id_of(lines[at]);
        let line = match id {
            Some(id) => lines[at].trim_end().trim_end_matches(&format!("^{id}")),
            None => lines[at],
        };
        let section = rec
            .headings
            .iter()
            .rev()
            .find(|h| h.line < rec.body_line + at)
            .filter(|_| !is_heading(at))
            .map(|h| h.text.clone());
        // The id ends the paragraph, or stands on its own line after a table or a code block.
        let block = lines[at..].iter().find_map(|l| markdown::block_id_of(l));
        Some((cropped(line), section, block.map(str::to_string)))
    }

    fn search_in(&self, query: &str, limit: usize, library: bool) -> Vec<SearchHit> {
        let needle = query.trim().to_lowercase();
        let mut words = words_of(&needle);
        words.truncate(16);
        if words.is_empty() || limit == 0 {
            return Vec::new();
        }

        // Each word as an expression: in names any beginning of a word will do, in the text only
        // of the word still being typed.
        let (mut in_names, mut in_text) = (Vec::new(), Vec::new());
        let mut near = false;
        for (i, word) in words.iter().enumerate() {
            let open = i + 1 == words.len();
            let begins = format!("\"{word}\"*");
            let loose = open || word.chars().count() >= 3;
            let one = if loose {
                begins.clone()
            } else {
                format!("\"{word}\"")
            };
            if tolerance(word) > 0 && !self.written(&one, library) {
                let known = self.nearest(word, open, library);
                if !known.is_empty() {
                    near = true;
                    let any = format!("({})", fts_or(&known));
                    in_names.push(any.clone());
                    in_text.push(any);
                    continue;
                }
            }
            in_text.push(if open { begins } else { format!("\"{word}\"") });
            in_names.push(one);
        }

        struct Found {
            row: Option<i64>,
            matched: Matched,
            all_words: bool,
            near: bool,
        }
        let mut order: Vec<String> = Vec::new();
        let mut found: HashMap<String, Found> = HashMap::new();
        let mut add = |rows: Vec<(String, i64)>, matched, all_words| {
            for (path, row) in rows {
                match found.get_mut(&path) {
                    Some(known) => known.row = Some(row),
                    None => {
                        order.push(path.clone());
                        let near = near && all_words;
                        found.insert(
                            path,
                            Found {
                                row: Some(row),
                                matched,
                                all_words,
                                near,
                            },
                        );
                    }
                }
            }
        };
        let names = in_names.join(" AND ");
        for (column, matched) in [
            ("title", Matched::Title),
            ("aliases", Matched::Alias),
            ("headings", Matched::Heading),
        ] {
            let query = format!("{{{column}}} : ({names})");
            add(self.matches(&query, limit, library), matched, true);
        }
        let every = in_text.join(" AND ");
        add(self.matches(&every, limit, library), Matched::Text, true);
        let telling: Vec<&str> = words
            .iter()
            .zip(&in_text)
            .filter(|(w, _)| w.chars().count() >= 3 && !STOPWORDS.contains(&w.as_str()))
            .map(|(_, expression)| expression.as_str())
            .collect();
        if words.len() > 1 && !telling.is_empty() {
            let some = telling.join(" OR ");
            add(self.matches(&some, limit, library), Matched::Text, false);
        }
        // Inside a word of a name, which the full-text table does not find.
        for rec in self.notes.values().filter(|n| n.is_library() == library) {
            let matched = if rec.stem.to_lowercase().contains(&needle) {
                Matched::Title
            } else if rec
                .aliases
                .iter()
                .any(|a| a.to_lowercase().contains(&needle))
            {
                Matched::Alias
            } else {
                continue;
            };
            let known = found.entry(rec.path.clone()).or_insert_with(|| {
                order.push(rec.path.clone());
                Found {
                    row: None,
                    matched,
                    all_words: true,
                    near: false,
                }
            });
            known.matched = known.matched.min(matched);
            (known.all_words, known.near) = (true, false);
        }

        // Stable: within a place the order of the full-text table holds.
        let joined = words.join(" ");
        let rank = |path: &String| {
            let hit = &found[path];
            let rec = &self.notes[path];
            let names: Vec<String> = match hit.matched {
                _ if !hit.all_words => Vec::new(),
                Matched::Title => vec![rec.stem.to_lowercase()],
                Matched::Alias => rec.aliases.iter().map(|a| a.to_lowercase()).collect(),
                _ => Vec::new(),
            };
            let fit = |name: &String| match name {
                n if *n == needle || words_of(n).join(" ") == joined => 0,
                n if n.starts_with(&needle) => 1,
                n if n.contains(&needle) => 2,
                _ => 3,
            };
            (
                rec.replaced(),
                !hit.all_words,
                hit.near,
                hit.matched,
                names.iter().map(fit).min().unwrap_or(4),
                names.iter().map(String::len).min().unwrap_or(0),
            )
        };
        order.retain(|path| self.notes.contains_key(path));
        order.sort_by_cached_key(rank);
        order.truncate(limit);

        let marks = in_text.join(" OR ");
        order
            .iter()
            .filter_map(|path| {
                let known = &found[path];
                let rec = self.notes.get(path)?;
                let line = known
                    .row
                    .and_then(|row| self.found_line(rec, row, &marks, known.matched));
                let mut hit = self.hit(path, rec.excerpt.clone(), known.matched)?;
                if let Some((snippet, section, block)) = line {
                    hit.snippet = snippet;
                    hit.section = section;
                    hit.block = block.filter(|_| library);
                }
                hit.all_words = known.all_words;
                hit.near = known.near;
                Some(hit)
            })
            .collect()
    }

    /// The notes that hold a word in any of its forms; `None` when there are more than `most`.
    pub fn notes_with_word(&self, word: &str, most: usize) -> Option<Vec<String>> {
        let query = fts_or(&[word.to_string()]);
        let mut found = Vec::new();
        let mut stmt = self
            .conn
            .prepare_cached("SELECT path FROM fts WHERE fts MATCH ?1")
            .ok()?;
        for path in stmt
            .query_map(params![query], |r| r.get::<_, String>(0))
            .ok()?
            .flatten()
        {
            if self.notes.get(&path).is_some_and(NoteRec::is_item) {
                if found.len() == most {
                    return None;
                }
                found.push(path);
            }
        }
        Some(found)
    }

    /// Notes that contain any of the terms, best first. For retrieval, not for the search box.
    pub fn search_any(&self, terms: &[String], limit: usize) -> Vec<SearchHit> {
        if terms.is_empty() {
            return Vec::new();
        }
        self.fts_query(&fts_or(terms), limit, false)
            .into_iter()
            .filter_map(|(path, snippet)| self.hit(&path, snippet, Matched::Text))
            .collect()
    }

    fn link_ref(rec: &NoteRec, i: usize) -> LinkRef {
        LinkRef {
            path: rec.path.clone(),
            name: rec.stem.clone(),
            kind: rec.kind.clone(),
            line: rec.links[i].line,
            context: rec.link_context[i].clone(),
        }
    }

    pub fn backlinks(&self, rel: &str) -> Vec<LinkRef> {
        let mut out = Vec::new();
        for rec in self.notes.values().filter(|n| n.path != rel) {
            for (i, link) in rec.links.iter().enumerate() {
                if self.resolve(&link.target, &rec.path).as_deref() == Some(rel) {
                    out.push(Self::link_ref(rec, i));
                }
            }
        }
        out
    }

    fn outgoing(&self, rec: &NoteRec) -> Vec<Outgoing> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for link in rec.links.iter().filter(|l| !is_attachment(&l.target)) {
            let path = self.resolve(&link.target, &rec.path);
            let key = path.clone().unwrap_or_else(|| link.target.to_lowercase());
            if path.as_deref() == Some(rec.path.as_str()) || !seen.insert(key) {
                continue;
            }
            let target_rec = path.as_ref().and_then(|p| self.notes.get(p));
            out.push(Outgoing {
                target: link.target.clone(),
                name: target_rec
                    .map(|r| r.stem.clone())
                    .unwrap_or_else(|| link.target.clone()),
                kind: target_rec.map(|r| r.kind.clone()),
                path,
            });
        }
        out
    }

    fn mentions(&self, rec: &NoteRec, linked: &HashSet<String>) -> Vec<LinkRef> {
        let mut names: Vec<String> = vec![rec.stem.clone()];
        names.extend(rec.aliases.iter().cloned());
        names.retain(|n| n.chars().count() >= 4);
        let mut out = Vec::new();
        for name in names {
            let phrase = format!("body : \"{}\"", name.replace('"', ""));
            for (path, _) in self.fts_query(&phrase, 30, false) {
                if path == rec.path
                    || linked.contains(&path)
                    || out.iter().any(|m: &LinkRef| m.path == path)
                {
                    continue;
                }
                let Some(other) = self.notes.get(&path) else {
                    continue;
                };
                if !other.is_item() {
                    continue;
                }
                let needle = name.to_lowercase();
                let body = self.body_of(&path);
                let found = body
                    .lines()
                    .enumerate()
                    .find(|(_, l)| l.to_lowercase().contains(&needle));
                if let Some((i, line)) = found {
                    out.push(LinkRef {
                        path: other.path.clone(),
                        name: other.stem.clone(),
                        kind: other.kind.clone(),
                        line: i + 1,
                        context: line.trim().chars().take(240).collect(),
                    });
                }
            }
        }
        out.truncate(20);
        out
    }

    /// Related notes: similar wording (BM25 over the note's top terms), shared tags, shared link targets.
    pub fn related(&self, rel: &str, limit: usize) -> Vec<Related> {
        let Some(rec) = self.notes.get(rel) else {
            return Vec::new();
        };
        let resolve_all = |n: &NoteRec| -> HashSet<String> {
            n.links
                .iter()
                .filter_map(|l| self.resolve(&l.target, &n.path))
                .collect()
        };
        let my_targets = resolve_all(rec);
        let backlinkers: HashSet<String> = self.linking_sources(rel).into_iter().collect();
        let mut scores: HashMap<String, (f32, Vec<String>)> = HashMap::new();

        let mut terms = key_terms(&rec.stem);
        terms.extend(top_terms(&self.body_of(rel), 10));
        terms.dedup();
        let lexical = self.search_any(&terms, 24);
        let n = lexical.len().max(1) as f32;
        for (i, hit) in lexical.iter().enumerate() {
            let entry = scores.entry(hit.path.clone()).or_default();
            entry.0 += 1.0 - (i as f32 / n);
            entry.1.push("similar wording".to_string());
        }
        for other in self.notes.values() {
            let shared_tags: Vec<&String> = other
                .tags
                .iter()
                .filter(|t| rec.tags.contains(t) && t.as_str() != "source")
                .collect();
            let other_targets = resolve_all(other);
            let shared_links: Vec<&String> = other_targets
                .iter()
                .filter(|t| my_targets.contains(*t) && t.as_str() != rel)
                // Two ideas quoting one book share a source, which `Source` lines already say.
                .filter(|t| !self.notes.get(t.as_str()).is_some_and(NoteRec::is_library))
                .collect();
            if shared_tags.is_empty() && shared_links.is_empty() {
                continue;
            }
            let entry = scores.entry(other.path.clone()).or_default();
            entry.0 +=
                0.35 * shared_tags.len().min(3) as f32 + 0.5 * shared_links.len().min(3) as f32;
            for tag in shared_tags.iter().take(2) {
                entry.1.push(format!("#{tag}"));
            }
            for target in shared_links.iter().take(2) {
                entry
                    .1
                    .push(format!("both link {}", vault::stem_of(target)));
            }
        }
        let mut out: Vec<Related> = scores
            .into_iter()
            .filter(|(path, _)| path != rel)
            .filter_map(|(path, (score, reasons))| {
                let other = self.notes.get(&path)?;
                if !other.is_item() {
                    return None;
                }
                Some(Related {
                    linked: my_targets.contains(&path) || backlinkers.contains(&path),
                    path,
                    name: other.stem.clone(),
                    kind: other.kind.clone(),
                    score,
                    reasons,
                })
            })
            .collect();
        out.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.path.cmp(&b.path)));
        out.truncate(limit);
        out
    }

    pub fn connections(&self, rel: &str) -> Option<Connections> {
        let rec = self.notes.get(rel)?;
        let mut backlinks = self.backlinks(rel);
        // A note that links twice is told once. The ingest log and a source's text link what they
        // came with: neither is a connection of the item.
        let mut told = HashSet::new();
        backlinks.retain(|b| {
            self.notes.get(&b.path).is_some_and(NoteRec::is_item) && told.insert(b.path.clone())
        });
        let outgoing = self.outgoing(rec);
        Some(Connections {
            mentions: self.mentions(rec, &backlinks.iter().map(|b| b.path.clone()).collect()),
            related: self
                .related(rel, 10)
                .into_iter()
                .filter(|r| !r.linked)
                .take(8)
                .collect(),
            backlinks,
            outgoing,
            headings: rec.headings.clone(),
        })
    }

    pub fn graph(&self) -> Graph {
        let mut degree: HashMap<String, usize> = HashMap::new();
        let mut edges: Vec<GraphEdge> = Vec::new();
        let mut seen: HashSet<(String, String)> = HashSet::new();
        let mut missing: BTreeMap<String, String> = BTreeMap::new();
        // A source's text and the ingest log are not items, here as in counts and collections.
        for rec in self.notes.values().filter(|r| r.is_item()) {
            for link in rec.links.iter().filter(|l| !is_attachment(&l.target)) {
                let target = match self.resolve(&link.target, &rec.path) {
                    Some(path) if !self.notes.get(&path).is_none_or(NoteRec::is_item) => continue,
                    Some(path) => path,
                    None => {
                        let id = format!("missing:{}", link.target.to_lowercase());
                        missing
                            .entry(id.clone())
                            .or_insert_with(|| link.target.clone());
                        id
                    }
                };
                if target == rec.path || !seen.insert((rec.path.clone(), target.clone())) {
                    continue;
                }
                *degree.entry(rec.path.clone()).or_default() += 1;
                *degree.entry(target.clone()).or_default() += 1;
                let tie = self
                    .ties_out
                    .get(&rec.path)
                    .into_iter()
                    .flatten()
                    .filter(|(_, to)| *to == target)
                    .map(|(i, _)| &rec.ties[*i])
                    .min_by_key(|t| (t.strength.is_none(), t.strength, t.relation));
                edges.push(GraphEdge {
                    source: rec.path.clone(),
                    target,
                    strength: tie.and_then(|t| t.strength),
                    relation: tie.map(|t| t.relation),
                });
            }
        }
        let mut nodes: Vec<GraphNode> = self
            .notes
            .values()
            .filter(|rec| rec.is_item())
            .map(|rec| GraphNode {
                id: rec.path.clone(),
                name: rec.stem.clone(),
                kind: rec.kind.clone(),
                tags: rec.tags.clone(),
                degree: degree.get(&rec.path).copied().unwrap_or(0),
                missing: false,
            })
            .collect();
        nodes.extend(missing.into_iter().map(|(id, name)| GraphNode {
            degree: degree.get(&id).copied().unwrap_or(0),
            id,
            name,
            kind: "missing".to_string(),
            tags: Vec::new(),
            missing: true,
        }));
        Graph { nodes, edges }
    }

    pub fn tags(&self) -> Vec<TagCount> {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for rec in self.notes.values() {
            for tag in &rec.tags {
                *counts.entry(tag).or_default() += 1;
            }
        }
        let mut out: Vec<TagCount> = counts
            .into_iter()
            .map(|(tag, count)| TagCount {
                tag: tag.to_string(),
                count,
            })
            .collect();
        out.sort_by(|a, b| b.count.cmp(&a.count).then(a.tag.cmp(&b.tag)));
        out
    }

    pub fn health(&self) -> Health {
        let mut unresolved: BTreeMap<String, Unresolved> = BTreeMap::new();
        let mut has_in: HashSet<String> = HashSet::new();
        let mut has_out: HashSet<String> = HashSet::new();
        let mut link_count = 0;
        for rec in self.notes.values().filter(|r| r.is_item()) {
            for (i, link) in rec.links.iter().enumerate() {
                if is_attachment(&link.target) {
                    continue;
                }
                link_count += 1;
                match self.resolve(&link.target, &rec.path) {
                    Some(path) if path != rec.path => {
                        has_in.insert(path);
                        has_out.insert(rec.path.clone());
                    }
                    Some(_) => {}
                    None => unresolved
                        .entry(link.target.to_lowercase())
                        .or_insert_with(|| Unresolved {
                            target: link.target.clone(),
                            sources: Vec::new(),
                        })
                        .sources
                        .push(Self::link_ref(rec, i)),
                }
            }
        }
        let pick = |test: &dyn Fn(&NoteRec) -> bool| -> Vec<NoteMeta> {
            self.notes
                .values()
                .filter(|r| r.is_item() && test(r))
                .map(Self::meta_of)
                .collect()
        };
        Health {
            orphans: pick(&|r| {
                r.kind != "journal"
                    && r.words >= 3
                    && !has_in.contains(&r.path)
                    && !has_out.contains(&r.path)
            }),
            empty: pick(&|r| r.words < 3),
            untagged: pick(&|r| {
                r.tags.is_empty()
                    && r.words >= 3
                    && (r.of.like_idea() || matches!(r.kind.as_str(), "note" | "concept"))
            }),
            unresolved: unresolved.into_values().collect(),
            stats: Stats {
                notes: self.notes.values().filter(|r| r.is_item()).count(),
                links: link_count,
                words: self
                    .notes
                    .values()
                    .filter(|r| r.is_item())
                    .map(|r| r.words)
                    .sum(),
                tags: self.tags().len(),
            },
        }
    }

    /// Names of notes of one kind, for prompts.
    pub fn paths_of_kind(&self, kind: &str) -> Vec<String> {
        self.notes
            .iter()
            .filter(|(_, r)| r.kind == kind)
            .map(|(path, _)| path.clone())
            .collect()
    }

    pub fn names_of_kind(&self, kind: &str) -> Vec<String> {
        self.notes
            .values()
            .filter(|r| r.kind == kind)
            .map(|r| r.stem.clone())
            .collect()
    }
}

#[cfg(test)]
pub mod testing {
    use super::*;

    macro_rules! sample_file {
        ($path:literal) => {
            (
                $path,
                include_str!(concat!("../../scripts/sample-vault/", $path)),
            )
        };
    }

    /// The learned set of the sample folder, with its other typed notes and its board.
    pub const SAMPLE: &[(&str, &str)] = &[
        sample_file!("Sources/Desirable Difficulties.md"),
        sample_file!("Sources/Talk on Forgetting.md"),
        sample_file!("Sources/text/Desirable Difficulties (text).md"),
        sample_file!("Ideas/Cramming buys a day.md"),
        sample_file!("Ideas/Gaps should grow.md"),
        sample_file!("Ideas/Mixing kinds of problems.md"),
        sample_file!("Ideas/Rereading feels like knowing.md"),
        sample_file!("Ideas/Testing is a way of learning.md"),
        sample_file!("Concepts/Effort.md"),
        sample_file!("Concepts/Retrieval practice.md"),
        sample_file!("Concepts/Spaced repetition.md"),
        sample_file!("Questions/How long should the first gap be.md"),
        sample_file!("Questions/Why does testing help.md"),
        sample_file!("Journal/2026-10-01.md"),
        sample_file!("Journal/2026-10-03.md"),
        sample_file!("Journal/2026-10-14.md"),
        sample_file!("Notes/Reading habits.md"),
        sample_file!("Typed properties.md"),
        sample_file!("Map.canvas"),
        sample_file!("Books/A Quiet Harbour.md"),
        sample_file!("Books/Forgetting Curves.md"),
        sample_file!("Books/Practice Notes.md"),
        sample_file!("Books/The Glass Orchard.md"),
        sample_file!("Books/The Long Interval.md"),
        sample_file!("Projects/Garden plan.md"),
        sample_file!("Projects/Reading club.md"),
    ];

    /// A vault in a temp directory with the given notes, and its index.
    pub fn fixture(notes: &[(&str, &str)]) -> (tempfile::TempDir, Vault, Index) {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::open(dir.path()).unwrap();
        for (path, content) in notes {
            vault.create_new(path, content).unwrap();
        }
        let index = Index::build(&vault).unwrap();
        (dir, vault, index)
    }
}

#[cfg(test)]
mod tests {
    use super::testing::fixture;
    use super::*;

    #[test]
    fn resolve_by_name_case_path_and_alias() {
        let (_d, _v, index) = fixture(&[
            (
                "Ideas/Deep Work.md",
                "---\naliases: [DW, Focus Time]\n---\nx",
            ),
            ("Ideas/Flow.md", "x"),
            ("Archive/Old/Flow.md", "x"),
            ("Archive/Deep/Flow.md", "x"),
            ("Home.md", "x"),
        ]);
        assert_eq!(
            index.resolve("deep work", "Home.md").as_deref(),
            Some("Ideas/Deep Work.md")
        );
        assert_eq!(
            index.resolve("Deep Work.md", "Home.md").as_deref(),
            Some("Ideas/Deep Work.md")
        );
        assert_eq!(
            index.resolve("dw", "Home.md").as_deref(),
            Some("Ideas/Deep Work.md")
        );
        assert_eq!(
            index.resolve("focus time", "Home.md").as_deref(),
            Some("Ideas/Deep Work.md")
        );
        // Ambiguous name: the shallowest, then alphabetical; the linking note's own folder wins.
        assert_eq!(
            index.resolve("Flow", "Home.md").as_deref(),
            Some("Ideas/Flow.md")
        );
        assert_eq!(
            index.resolve("Flow", "Archive/Old/Other.md").as_deref(),
            Some("Archive/Old/Flow.md")
        );
        assert_eq!(
            index.resolve("Old/Flow", "Home.md").as_deref(),
            Some("Archive/Old/Flow.md")
        );
        assert_eq!(
            index.resolve("archive/deep/flow", "Home.md").as_deref(),
            Some("Archive/Deep/Flow.md")
        );
        assert_eq!(index.resolve("Missing", "Home.md"), None);
        assert_eq!(
            index.link_text_for("Archive/Old/Flow.md", "Home.md"),
            "Archive/Old/Flow"
        );
        assert_eq!(
            index.link_text_for("Ideas/Deep Work.md", "Home.md"),
            "Deep Work"
        );
    }

    #[test]
    fn search_ranks_names_then_text() {
        let (_d, _v, index) = fixture(&[
            ("Habits.md", "Small habits compound over time."),
            (
                "Compounding.md",
                "Interest compounds. A habit of saving matters.",
            ),
            ("Other.md", "Nothing relevant here."),
        ]);
        let hits = index.search("habit", 10);
        assert_eq!(hits[0].path, "Habits.md");
        assert_eq!(hits[1].path, "Compounding.md");
        assert!(hits[1].snippet.contains(MARK_OPEN));
        assert_eq!(hits.len(), 2);
        assert_eq!(index.search("saving hab", 10)[0].path, "Compounding.md");
        assert!(index.search("\"unbalanced (", 10).is_empty());
        assert!(index.search("  ", 10).is_empty());
    }

    fn paths(hits: &[SearchHit]) -> Vec<&str> {
        hits.iter().map(|h| h.path.as_str()).collect()
    }

    #[test]
    fn search_ranks_by_where_the_words_stand_and_puts_replaced_ideas_last() {
        let (_d, _v, index) = fixture(&[
            (
                "Text.md",
                "Some of it is about how sleep helps memory settle.",
            ),
            ("Heading.md", "# How memory needs sleep\n\nWords."),
            ("Alias.md", "---\naliases: [Memory in sleep]\n---\nWords."),
            ("Why memory wants sleep.md", "Words."),
            ("Sleep memory games.md", "Words."),
            ("Sleep memory.md", "Words."),
            ("Some.md", "Nothing but sleep."),
            (
                "Old sleep memory.md",
                "---\nsuperseded_by: \"[[Sleep memory]]\"\n---\nWords.",
            ),
        ]);
        let hits = index.search("sleep memory", 10);
        assert_eq!(
            paths(&hits),
            [
                "Sleep memory.md",
                "Sleep memory games.md",
                "Why memory wants sleep.md",
                "Alias.md",
                "Heading.md",
                "Text.md",
                "Some.md",
                "Old sleep memory.md",
            ]
        );
        assert!(hits[7].replaced && !hits[0].replaced);
        assert!(hits[5].all_words && !hits[6].all_words);
        assert_eq!(hits[3].matched, Matched::Alias);
        assert_eq!(
            hits[4].snippet,
            format!("# How {MARK_OPEN}memory{MARK_CLOSE} needs {MARK_OPEN}sleep{MARK_CLOSE}")
        );
    }

    #[test]
    fn search_reads_typing_errors_and_word_forms() {
        let (_d, _v, index) = fixture(&[
            ("Spacing effect.md", "Practice spread over days."),
            ("Memories.md", "Forgetting curves."),
            ("Rocket travel.md", "Far away."),
        ]);
        for typed in ["spacng", "spcaing", "sapcing effect", "spacing efect"] {
            let hits = index.search(typed, 10);
            assert_eq!(hits[0].path, "Spacing effect.md", "{typed}");
            assert!(hits[0].near, "{typed}");
        }
        assert_eq!(paths(&index.search("memory", 10)), ["Memories.md"]);
        assert!(!index.search("memory", 10)[0].near);
        assert_eq!(
            paths(&index.search("practicing", 10)),
            ["Spacing effect.md"]
        );
        assert_eq!(paths(&index.search("forgettin", 10)), ["Memories.md"]);
        // What is written as typed is not read as something else, nor are short words.
        assert_eq!(paths(&index.search("travel", 10)), ["Rocket travel.md"]);
        assert!(index.search("dyas", 10).iter().all(|h| h.near));
        assert!(index.search("dya", 10).is_empty());
    }

    #[test]
    fn search_shows_the_line_and_the_section_of_the_match() {
        let long = "word ".repeat(80);
        let body = format!(
            "Sleep comes up here.\n\n## Evidence\n\n{long}and sleep settles memory {long}\n"
        );
        let (_d, _v, index) = fixture(&[("Night.md", body.as_str())]);
        let hit = index.search("sleep memory", 5).remove(0);
        assert_eq!(hit.section.as_deref(), Some("Evidence"));
        assert!(hit.snippet.starts_with('…') && hit.snippet.ends_with('…'));
        assert!(
            hit.snippet
                .contains(&format!("{MARK_OPEN}memory{MARK_CLOSE}"))
        );
        assert!(hit.snippet.chars().count() < 200);
    }

    #[test]
    fn connections_backlinks_mentions_related() {
        let (_d, _v, index) = fixture(&[
            (
                "Deliberate Practice.md",
                "---\ntags: [learning]\n---\nPractice with feedback builds skill. See [[Feedback Loops]].",
            ),
            (
                "Feedback Loops.md",
                "---\ntags: [systems]\n---\nA loop feeds output back as input.",
            ),
            (
                "Skill.md",
                "---\ntags: [learning]\n---\nSkill grows through [[Deliberate Practice|practice]] and [[Feedback Loops]] and [[Unwritten]].",
            ),
            (
                "Mention.md",
                "People say deliberate practice takes ten thousand hours of practice with feedback.",
            ),
            ("Unrelated.md", "Bread needs flour, water, salt and yeast."),
        ]);
        let c = index.connections("Deliberate Practice.md").unwrap();
        assert_eq!(c.backlinks.len(), 1);
        assert_eq!(c.backlinks[0].path, "Skill.md");
        assert!(c.backlinks[0].context.contains("Skill grows"));
        assert_eq!(c.outgoing.len(), 1);
        assert_eq!(c.mentions.len(), 1);
        assert_eq!(c.mentions[0].path, "Mention.md");
        let related: Vec<&str> = c.related.iter().map(|r| r.path.as_str()).collect();
        assert!(related.contains(&"Mention.md"));
        assert!(!related.contains(&"Unrelated.md"));
        assert!(
            !related.contains(&"Skill.md"),
            "already linked notes are not suggested"
        );
        let all = index.related("Deliberate Practice.md", 10);
        let skill = all.iter().find(|r| r.path == "Skill.md").unwrap();
        assert!(skill.linked && skill.reasons.iter().any(|r| r == "#learning"));

        let out = index.connections("Skill.md").unwrap().outgoing;
        assert_eq!(out.len(), 3);
        assert!(
            out.iter()
                .any(|o| o.path.is_none() && o.target == "Unwritten")
        );
    }

    #[test]
    fn the_ingest_log_and_source_texts_are_not_in_the_graph() {
        let (_d, _v, index) = fixture(&[
            ("Idea.md", "See [[log]] and [[Full text]]."),
            ("log.md", "Added [[Idea]] and [[Nowhere]]."),
            ("Full text.md", "---\ntype: source-text\n---\nOn [[Idea]]."),
        ]);
        let graph = index.graph();
        let ids: Vec<&str> = graph.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["Idea.md"]);
        assert!(graph.edges.is_empty());
        let found = index.connections("Idea.md").unwrap();
        assert!(found.backlinks.is_empty(), "{:?}", found.backlinks);
    }

    #[test]
    fn graph_has_notes_missing_targets_and_unique_edges() {
        let (_d, _v, index) = fixture(&[
            ("A.md", "[[B]] [[B]] [[Ghost]] ![[pic.png]] [[A]]"),
            ("B.md", "[[A]]"),
            ("C.md", "alone"),
        ]);
        let g = index.graph();
        assert_eq!(g.nodes.len(), 4);
        assert_eq!(g.edges.len(), 3);
        assert!(g.nodes.iter().any(|n| n.missing && n.name == "Ghost"));
        assert_eq!(g.nodes.iter().find(|n| n.id == "A.md").unwrap().degree, 3);
    }

    #[test]
    fn library_text_is_outside_search_topics_counts_and_links_and_has_a_search_of_its_own() {
        let mut notes = vec![
            ("Idea.md".to_string(), "---\ntype: idea\ntags: [memory]\n---\nRetention grows.".to_string()),
            (
                "Library/Study (text).md".to_string(),
                "---\ntype: source-text\nsource: \"[[Study]]\"\n---\n# One\n\nRetention of #chapter words. ^p1\n\nSee [[Nowhere]] about forgetting. ^p2\n".to_string(),
            ),
        ];
        // More notes than the limit that match must not push the library out of its own search.
        for i in 0..5 {
            notes.push((format!("Note {i}.md"), "retention forgetting".to_string()));
        }
        let pairs: Vec<(&str, &str)> = notes
            .iter()
            .map(|(p, c)| (p.as_str(), c.as_str()))
            .collect();
        let (_dir, _, index) = testing::fixture(&pairs);
        assert!(
            index
                .search("forgetting", 3)
                .iter()
                .all(|h| !h.path.starts_with("Library/"))
        );
        assert!(index.search("study", 10).is_empty());
        assert!(index.search_any(&["chapter".into()], 10).is_empty());
        let found = index.search_library("forgetting", 3);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, "Library/Study (text).md");
        assert_eq!(found[0].block.as_deref(), Some("p2"));
        let tags: Vec<String> = index.tags().into_iter().map(|t| t.tag).collect();
        assert_eq!(tags, vec!["memory"]);
        assert!(index.notes_with_tag("chapter").is_empty());
        let health = index.health();
        assert!(health.unresolved.is_empty());
        assert_eq!(health.stats.notes, 6);
    }

    #[test]
    fn health_lists_broken_orphan_empty_untagged() {
        let (_d, _v, index) = fixture(&[
            (
                "A.md",
                "---\ntags: [x]\n---\nLinks to [[B]] and [[Nowhere]].",
            ),
            ("B.md", "Has words but no tags."),
            (
                "Lonely.md",
                "---\ntags: [x]\n---\nNobody links here at all.",
            ),
            ("Blank.md", ""),
            ("log.md", "Added [[Lonely]] and [[Forgotten]]."),
        ]);
        let h = index.health();
        assert_eq!(h.unresolved.len(), 1);
        assert_eq!(h.unresolved[0].target, "Nowhere");
        assert_eq!(h.unresolved[0].sources[0].path, "A.md");
        assert_eq!(
            h.orphans
                .iter()
                .map(|n| n.path.as_str())
                .collect::<Vec<_>>(),
            vec!["Lonely.md"]
        );
        assert_eq!(
            h.empty.iter().map(|n| n.path.as_str()).collect::<Vec<_>>(),
            vec!["Blank.md"]
        );
        assert_eq!(
            h.untagged
                .iter()
                .map(|n| n.path.as_str())
                .collect::<Vec<_>>(),
            vec!["B.md"]
        );
        assert_eq!((h.stats.notes, h.stats.links), (4, 2));
    }

    #[test]
    fn external_change_is_picked_up() {
        let (_d, vault, mut index) = fixture(&[("A.md", "one")]);
        assert_eq!(
            index.update_file(&vault, "A.md").unwrap(),
            Change::Unchanged
        );
        std::fs::write(vault.abs("A.md").unwrap(), "two [[B]]").unwrap();
        std::fs::write(vault.abs("B.md").unwrap(), "new").unwrap();
        assert_eq!(index.update_file(&vault, "A.md").unwrap(), Change::Updated);
        assert_eq!(index.update_file(&vault, "B.md").unwrap(), Change::Updated);
        assert_eq!(index.backlinks("B.md").len(), 1);
        assert_eq!(index.search("two", 5).len(), 1);
        std::fs::remove_file(vault.abs("B.md").unwrap()).unwrap();
        assert_eq!(index.update_file(&vault, "B.md").unwrap(), Change::Removed);
        assert!(index.search("new", 5).is_empty());
        assert_eq!(
            index.update_file(&vault, ".obsidian/x.md").unwrap(),
            Change::Unchanged
        );
    }

    #[test]
    #[ignore = "benchmark: cargo test bench_index -- --ignored --nocapture"]
    fn bench_index() {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::open(dir.path()).unwrap();
        let words = [
            "habit",
            "system",
            "feedback",
            "memory",
            "attention",
            "practice",
            "model",
            "energy",
            "signal",
            "pattern",
        ];
        for i in 0..2000 {
            let mut body = String::new();
            for j in 0..300 {
                body.push_str(words[(i * 7 + j * 3) % words.len()]);
                body.push(' ');
            }
            // Words of its own, 40,000 in all, for a typing error to be looked up in.
            for j in 0..20 {
                let word =
                    (0..4).map(|k| (b'a' + ((i * 20 + j) / 26usize.pow(k) % 26) as u8) as char);
                body.push_str(&format!("tel{} ", word.collect::<String>()));
            }
            body.push_str(&format!(
                "[[Note {}]] [[Note {}]] #tag{}",
                (i + 1) % 2000,
                (i * 13) % 2000,
                i % 20
            ));
            vault
                .create_new(&format!("Folder {}/Note {i}.md", i % 10), &body)
                .unwrap();
        }
        let start = std::time::Instant::now();
        let index = Index::build(&vault).unwrap();
        let built = start.elapsed();
        let start = std::time::Instant::now();
        let hits = index.search("feedback pattern", 20);
        let searched = start.elapsed();
        let start = std::time::Instant::now();
        let misspelled = index.search("feedbakc patern", 20);
        let corrected = start.elapsed();
        assert_eq!(misspelled.len(), 20);
        let start = std::time::Instant::now();
        let c = index.connections("Folder 1/Note 1.md").unwrap();
        let connected = start.elapsed();
        let start = std::time::Instant::now();
        let g = index.graph();
        let graphed = start.elapsed();
        println!(
            "build 2000 notes: {built:?}; search: {searched:?} ({} hits), misspelled: {corrected:?}; connections: {connected:?} ({} backlinks); graph: {graphed:?} ({} edges)",
            hits.len(),
            c.backlinks.len(),
            g.edges.len()
        );
        assert!(built.as_secs_f32() < 5.0);
        assert!(searched.as_millis() < 100);
        assert!(corrected.as_millis() < 100);
    }

    const SPACED: &str = include_str!("../../scripts/sample-vault/Concepts/Spaced repetition.md");
    const EFFORT: &str = include_str!("../../scripts/sample-vault/Concepts/Effort.md");

    #[test]
    fn anchor_resolves_to_the_note_and_the_line() {
        let (_d, _v, index) = fixture(&[
            ("Concepts/Spaced repetition.md", SPACED),
            ("Concepts/Effort.md", EFFORT),
        ]);
        let path = "Concepts/Spaced repetition.md";
        assert_eq!(
            index
                .resolve("Spaced repetition", "Concepts/Effort.md")
                .as_deref(),
            Some(path)
        );
        // `[[#Heading]]` is the note itself.
        assert_eq!(index.resolve("", path).as_deref(), Some(path));
        let line = |text: &str| SPACED.lines().position(|l| l.starts_with(text)).unwrap() + 1;
        let why = line("## Why it works");
        assert_eq!(index.anchor(path, "Why it works"), Some(why));
        assert_eq!(
            index.anchor(path, "why it works#effort"),
            Some(line("### Effort"))
        );
        assert_eq!(index.anchor(path, "A rule of thumb#Effort"), None);
        assert_eq!(
            index.anchor(path, "^interval-rule"),
            Some(line("Double the"))
        );

        let section = index.section(path, Some("Why it works"), 1000).unwrap();
        assert_eq!(section.line, Some(why));
        assert!(section.text.starts_with("## Why it works\n"));
        assert!(
            section.text.ends_with("the longer it lasts."),
            "{}",
            section.text
        );
        let block = index.section(path, Some("^interval-rule"), 1000).unwrap();
        assert_eq!(
            block.text,
            "Double the interval after each successful recall."
        );

        for missing in ["No such heading", "^nope"] {
            let found = index.section(path, Some(missing), 1000).unwrap();
            assert!(!found.found && found.line.is_none(), "{missing}");
        }
        assert_eq!(index.section(path, None, 3).unwrap().text, "# S");
        assert!(index.section("Missing.md", None, 10).is_none());
    }

    #[test]
    fn anchor_block_takes_the_whole_block() {
        let (_d, _v, index) = fixture(&[(
            "B.md",
            "intro\n\nfirst line\nsecond line ^para\n\n- item ^item\n  more\n- next\n\n| a |\n| - |\n\n^table\n",
        )]);
        let text = |id: &str| index.section("B.md", Some(id), 100).unwrap().text;
        assert_eq!(text("^para"), "first line\nsecond line");
        assert_eq!(index.anchor("B.md", "^para"), Some(3));
        assert_eq!(text("^item"), "- item\n  more");
        assert_eq!(text("^table"), "| a |\n| - |");
    }

    #[test]
    fn tags_tree_counts_a_tag_with_those_below_it() {
        let (_d, _v, index) = fixture(&[
            ("1.md", "#a and #a/b"),
            ("2.md", "---\ntags: [A/B]\n---\n"),
            ("3.md", "#ab `#a`\n```\n#a\n```\n"),
            ("4.md", "---\ntags:\n  - a\n---\n"),
        ]);
        let tree = index.tag_tree();
        assert_eq!(tree.len(), 2);
        let a = &tree[0];
        assert_eq!((a.tag.as_str(), a.own, a.count), ("a", 2, 3));
        let b = &a.children[0];
        assert_eq!(
            (b.tag.as_str(), b.name.as_str(), b.own, b.count),
            ("a/b", "b", 2, 2)
        );
        assert_eq!((tree[1].tag.as_str(), tree[1].count), ("ab", 1));
        assert_eq!(index.notes_with_tag("#A"), ["1.md", "2.md", "4.md"]);
    }

    #[test]
    fn props_are_kept_with_their_types_and_counted() {
        let (_d, _v, index) = fixture(&[
            ("A.md", "---\ndue: 2026-01-01\nrating: 3\n---\n"),
            ("B.md", "---\nDue: 2026-02-01\nrating:\n---\n"),
            ("C.md", "---\ndue: someday\n---\n"),
        ]);
        assert_eq!(index.get("A.md").unwrap().props.len(), 2);
        let got: Vec<(String, PropType, usize)> = index
            .props_catalogue()
            .into_iter()
            .map(|p| (p.key, p.kind, p.count))
            .collect();
        assert_eq!(
            got,
            [
                ("due".to_string(), PropType::Date, 3),
                ("rating".to_string(), PropType::Number, 2)
            ]
        );
    }
}
