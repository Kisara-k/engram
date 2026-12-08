//! The in-memory picture of the vault: every note's links, tags and names in Rust structures, plus
//! an in-memory SQLite FTS5 table for full-text search. Rebuilt when a vault opens; never persisted.
//!
//! `resolve` is the one place that decides what a link points to. Backlinks, the graph, health
//! checks and rename all go through it.

use crate::error::Result;
use crate::markdown::{self, Heading, Link};
use crate::vault::{self, Vault};
use rusqlite::{Connection, params};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};

pub const MARK_OPEN: &str = "\u{e000}";
pub const MARK_CLOSE: &str = "\u{e001}";

#[derive(Debug, Clone)]
pub struct NoteRec {
    pub path: String,
    pub stem: String,
    pub kind: String,
    pub mtime: i64,
    pub hash: u64,
    pub words: usize,
    pub tags: Vec<String>,
    pub aliases: Vec<String>,
    pub links: Vec<Link>,
    pub link_context: Vec<String>,
    pub headings: Vec<Heading>,
    pub excerpt: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct NoteMeta {
    pub path: String,
    pub name: String,
    pub folder: String,
    pub kind: String,
    pub mtime: i64,
    pub words: usize,
    pub tags: Vec<String>,
    pub excerpt: String,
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

#[derive(Debug, Clone, Serialize)]
pub struct Graph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<(String, String)>,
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
    notes: BTreeMap<String, NoteRec>,
    names: Names,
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

fn fts_or(terms: &[String]) -> String {
    terms
        .iter()
        .map(|t| format!("\"{}\"", t.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" OR ")
}

impl Index {
    pub fn new() -> Result<Index> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(
            "CREATE VIRTUAL TABLE fts USING fts5(path UNINDEXED, title, body, tokenize='porter unicode61');",
        )?;
        Ok(Index {
            notes: BTreeMap::new(),
            names: Names::default(),
            conn,
        })
    }

    pub fn build(vault: &Vault) -> Result<Index> {
        let mut index = Index::new()?;
        let entries = vault.list_notes()?;
        index.conn.execute_batch("BEGIN")?;
        for entry in entries {
            if let Ok(content) = vault.read(&entry.path) {
                index.put(&entry.path, &content, entry.mtime)?;
            }
        }
        index.conn.execute_batch("COMMIT")?;
        index.rebuild_names();
        Ok(index)
    }

    fn put(&mut self, path: &str, content: &str, mtime: i64) -> Result<()> {
        let parsed = markdown::parse(content);
        let lines: Vec<&str> = content.lines().collect();
        let stem = vault::stem_of(path).to_string();
        let folder = vault::folder_of(path);
        let kind = match parsed.scalar("type") {
            Some(t) => t.to_lowercase(),
            None if folder.eq_ignore_ascii_case("Journal") => "journal".to_string(),
            None => "note".to_string(),
        };
        let link_context = parsed
            .links
            .iter()
            .map(|l| {
                let line = lines.get(l.line - 1).map(|s| s.trim()).unwrap_or("");
                line.chars().take(240).collect()
            })
            .collect();
        let rec = NoteRec {
            path: path.to_string(),
            kind,
            mtime,
            hash: content_hash(content),
            words: markdown::word_count(content),
            aliases: parsed
                .list("aliases")
                .into_iter()
                .chain(parsed.list("alias"))
                .collect(),
            excerpt: markdown::excerpt(content, 180),
            tags: parsed.tags,
            links: parsed.links,
            link_context,
            headings: parsed.headings,
            stem: stem.clone(),
        };
        self.conn
            .execute("DELETE FROM fts WHERE path = ?1", params![path])?;
        self.conn.execute(
            "INSERT INTO fts(path, title, body) VALUES (?1, ?2, ?3)",
            params![path, stem, markdown::body(content)],
        )?;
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
    }

    /// Reads one file from disk into the index, or drops it when the file is gone.
    pub fn update_file(&mut self, vault: &Vault, rel: &str) -> Result<Change> {
        if !vault::is_note_path(rel) {
            return Ok(Change::Unchanged);
        }
        let abs = vault.abs(rel)?;
        let Ok(meta) = std::fs::metadata(&abs) else {
            return Ok(if self.remove(rel)? {
                Change::Removed
            } else {
                Change::Unchanged
            });
        };
        let content = vault.read(rel)?;
        if let Some(rec) = self.notes.get(rel)
            && rec.hash == content_hash(&content)
        {
            return Ok(Change::Unchanged);
        }
        // A file renamed by letter case only keeps one entry.
        let stale: Vec<String> = self
            .notes
            .keys()
            .filter(|k| k.as_str() != rel && k.to_lowercase() == rel.to_lowercase())
            .cloned()
            .collect();
        for key in stale {
            self.remove(&key)?;
        }
        self.put(rel, &content, vault::mtime_of(&meta))?;
        self.rebuild_names();
        Ok(Change::Updated)
    }

    pub fn remove(&mut self, rel: &str) -> Result<bool> {
        let existed = self.notes.remove(rel).is_some();
        if existed {
            self.conn
                .execute("DELETE FROM fts WHERE path = ?1", params![rel])?;
            self.rebuild_names();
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
        let rel = rel.to_lowercase();
        rel.len() > 3 && self.names.by_path.contains_key(&rel[..rel.len() - 3])
    }

    fn meta_of(rec: &NoteRec) -> NoteMeta {
        NoteMeta {
            path: rec.path.clone(),
            name: rec.stem.clone(),
            folder: vault::folder_of(&rec.path).to_string(),
            kind: rec.kind.clone(),
            mtime: rec.mtime,
            words: rec.words,
            tags: rec.tags.clone(),
            excerpt: rec.excerpt.clone(),
        }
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

    fn body_of(&self, rel: &str) -> String {
        self.conn
            .query_row("SELECT body FROM fts WHERE path = ?1", params![rel], |r| {
                r.get(0)
            })
            .unwrap_or_default()
    }

    fn fts_query(&self, query: &str, limit: usize) -> Vec<(String, String)> {
        let sql = format!(
            "SELECT path, snippet(fts, 2, '{MARK_OPEN}', '{MARK_CLOSE}', '…', 18) FROM fts WHERE fts MATCH ?1 ORDER BY bm25(fts, 0.0, 6.0, 1.0) LIMIT ?2"
        );
        let Ok(mut stmt) = self.conn.prepare(&sql) else {
            return Vec::new();
        };
        stmt.query_map(params![query, limit as i64], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
    }

    fn hit(&self, path: &str, snippet: String) -> Option<SearchHit> {
        let rec = self.notes.get(path)?;
        Some(SearchHit {
            path: rec.path.clone(),
            name: rec.stem.clone(),
            kind: rec.kind.clone(),
            snippet,
        })
    }

    /// Search as the user types: names containing the query first, then notes containing every word.
    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchHit> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return Vec::new();
        }
        let mut hits: Vec<SearchHit> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut by_name: Vec<&NoteRec> = self
            .notes
            .values()
            .filter(|n| {
                n.stem.to_lowercase().contains(&needle)
                    || n.aliases.iter().any(|a| a.to_lowercase().contains(&needle))
            })
            .collect();
        by_name.sort_by_key(|n| (!n.stem.to_lowercase().starts_with(&needle), n.stem.len()));
        for rec in by_name.into_iter().take(limit) {
            seen.insert(rec.path.clone());
            hits.push(SearchHit {
                path: rec.path.clone(),
                name: rec.stem.clone(),
                kind: rec.kind.clone(),
                snippet: rec.excerpt.clone(),
            });
        }
        let words: Vec<String> = needle
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect();
        if !words.is_empty() {
            let mut parts: Vec<String> = words.iter().map(|w| format!("\"{w}\"")).collect();
            if let Some(last) = parts.last_mut() {
                last.push('*');
            }
            for (path, snippet) in self.fts_query(&parts.join(" "), limit) {
                if seen.insert(path.clone())
                    && let Some(hit) = self.hit(&path, snippet)
                {
                    hits.push(hit);
                }
            }
        }
        hits.truncate(limit);
        hits
    }

    /// Notes that contain any of the terms, best first. For retrieval, not for the search box.
    pub fn search_any(&self, terms: &[String], limit: usize) -> Vec<SearchHit> {
        if terms.is_empty() {
            return Vec::new();
        }
        self.fts_query(&fts_or(terms), limit)
            .into_iter()
            .filter_map(|(path, snippet)| self.hit(&path, snippet))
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
            for (path, _) in self.fts_query(&phrase, 30) {
                if path == rec.path
                    || linked.contains(&path)
                    || out.iter().any(|m: &LinkRef| m.path == path)
                {
                    continue;
                }
                let Some(other) = self.notes.get(&path) else {
                    continue;
                };
                if other.kind == "source-text" {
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
                if other.kind == "source-text" || other.path == "log.md" {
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
        let backlinks = self.backlinks(rel);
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
        let mut edges: Vec<(String, String)> = Vec::new();
        let mut seen: HashSet<(String, String)> = HashSet::new();
        let mut missing: BTreeMap<String, String> = BTreeMap::new();
        for rec in self.notes.values() {
            for link in rec.links.iter().filter(|l| !is_attachment(&l.target)) {
                let target = match self.resolve(&link.target, &rec.path) {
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
                edges.push((rec.path.clone(), target));
            }
        }
        let mut nodes: Vec<GraphNode> = self
            .notes
            .values()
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
        for rec in self.notes.values() {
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
        let housekeeping = |rec: &NoteRec| rec.kind == "source-text" || rec.path == "log.md";
        let pick = |test: &dyn Fn(&NoteRec) -> bool| -> Vec<NoteMeta> {
            self.notes
                .values()
                .filter(|r| !housekeeping(r) && test(r))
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
                    && matches!(r.kind.as_str(), "note" | "idea" | "concept")
            }),
            unresolved: unresolved.into_values().collect(),
            stats: Stats {
                notes: self.notes.len(),
                links: link_count,
                words: self.notes.values().map(|r| r.words).sum(),
                tags: self.tags().len(),
            },
        }
    }

    /// Names of notes of one kind, for prompts.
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
            ("log.md", "# Log"),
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
        assert_eq!(h.stats.notes, 5);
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
        let c = index.connections("Folder 1/Note 1.md").unwrap();
        let connected = start.elapsed();
        let start = std::time::Instant::now();
        let g = index.graph();
        let graphed = start.elapsed();
        println!(
            "build 2000 notes: {built:?}; search: {searched:?} ({} hits); connections: {connected:?} ({} backlinks); graph: {graphed:?} ({} edges)",
            hits.len(),
            c.backlinks.len(),
            g.edges.len()
        );
        assert!(built.as_secs_f32() < 5.0);
        assert!(searched.as_millis() < 100);
    }
}
