//! Note and folder operations that touch both the files and the index. Callers hold the lock on
//! both. This is the only module that writes to an open vault: each write is recorded in the
//! `ChangeLog` before it happens, and noted so the UI can be told.

use crate::changes::{Change, ChangeCtx, ChangeLog};
use crate::error::{AppError, Result};
use crate::index::{Index, NoteMeta, content_hash};
use crate::markdown::{self, FmValue, Property};
use crate::vault::{self, ItemKind, Vault};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

pub struct Workspace {
    pub vault: Vault,
    pub index: Index,
    log: Arc<dyn ChangeLog>,
    changed: Changed,
}

/// What has been written since it was last taken.
#[derive(Debug, Default, PartialEq)]
pub struct Changed {
    pub paths: BTreeSet<String>,
    /// True when folders changed, so note paths may have changed wholesale.
    pub full: bool,
}

/// One successful file write, enough to take it back.
pub struct Written {
    path: String,
    record: i64,
    before: Option<String>,
    /// A picture rather than a note.
    picture: bool,
}

#[derive(Debug, Serialize)]
pub struct NoteDoc {
    pub meta: NoteMeta,
    pub content: String,
    /// Hash of the content as read; sent back with a save to detect a change made elsewhere.
    pub hash: String,
    pub properties: Vec<Property>,
    /// The frontmatter is not valid YAML: it is shown as written and never rewritten.
    pub frontmatter_broken: bool,
}

/// A note or canvas file as text.
#[derive(Debug, Serialize)]
#[allow(dead_code)] // `item_read` and `item_save` (M3) return it.
pub struct ItemDoc {
    pub path: String,
    pub kind: ItemKind,
    pub content: String,
    pub hash: String,
    pub mtime: i64,
}

#[derive(Debug, Serialize)]
pub struct RenameReport {
    pub path: String,
    /// Notes whose links were rewritten.
    pub updated: Vec<String>,
}

fn note_path(rel: &str) -> Result<String> {
    let rel = vault::normalize_rel(rel)?;
    if !vault::is_note_path(&rel) {
        return Err(AppError::invalid(format!(
            "{rel} is not a note in your second brain."
        )));
    }
    Ok(rel)
}

/// A note or canvas inside the vault.
fn item_path(rel: &str) -> Result<(String, ItemKind)> {
    let rel = vault::normalize_rel(rel)?;
    match vault::item_kind(&rel) {
        Some(kind) if vault::is_item_path(&rel) => Ok((rel, kind)),
        _ => Err(AppError::invalid(format!(
            "{rel} is not a note or a board."
        ))),
    }
}

/// What a JSON Canvas 1.0 card or connection must have. Anything more is kept as it is.
fn canvas_problem(content: &str) -> Option<String> {
    let canvas: Value = match serde_json::from_str(content) {
        Ok(canvas) => canvas,
        Err(e) => return Some(format!("it is not JSON ({e})")),
    };
    let text = |item: &Value, key: &str| item[key].is_string();
    let (Some(nodes), Some(edges)) = (canvas["nodes"].as_array(), canvas["edges"].as_array())
    else {
        return Some("it needs the lists \"nodes\" and \"edges\"".into());
    };
    for node in nodes {
        let placed = ["x", "y", "width", "height"]
            .iter()
            .all(|key| node[*key].is_number());
        let filled = match node["type"].as_str() {
            Some("text") => text(node, "text"),
            Some("file") => text(node, "file"),
            Some("link") => text(node, "url"),
            Some(_) => true,
            None => false,
        };
        if !(text(node, "id") && placed && filled) {
            return Some(format!("the card {} is incomplete", node["id"]));
        }
    }
    edges
        .iter()
        .find(|edge| {
            !["id", "fromNode", "toNode"]
                .iter()
                .all(|key| text(edge, key))
        })
        .map(|edge| format!("the connection {} is incomplete", edge["id"]))
}

/// Refuses text that would not open again as what the file's extension says.
fn validate(rel: &str, kind: ItemKind, content: &str) -> Result<()> {
    let problem = match kind {
        ItemKind::Note => None,
        ItemKind::Canvas => canvas_problem(content),
    };
    match problem {
        Some(problem) => Err(AppError::invalid(format!(
            "{rel} was not saved: {problem}."
        ))),
        None => Ok(()),
    }
}

/// Byte ranges of the JSON strings that are the `file` of a card (`nodes[].file`), with their
/// values. `json` must be valid JSON.
fn card_files(json: &str) -> Vec<(usize, usize, String)> {
    // One entry per open object or list: the key whose value is being read, or nothing in a list.
    let mut open: Vec<Option<String>> = Vec::new();
    let mut out = Vec::new();
    let mut chars = json.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        match c {
            '{' | '[' => open.push(None),
            '}' | ']' => {
                open.pop();
            }
            '"' => {
                let mut end = start + 1;
                while let Some((at, c)) = chars.next() {
                    if c == '\\' {
                        chars.next();
                    } else if c == '"' {
                        end = at + 1;
                        break;
                    }
                }
                let Ok(value) = serde_json::from_str::<String>(&json[start..end]) else {
                    continue;
                };
                if json[end..].trim_start().starts_with(':') {
                    if let Some(key) = open.last_mut() {
                        *key = Some(value);
                    }
                } else if let [Some(top), None, Some(key)] = open.as_slice()
                    && top == "nodes"
                    && key == "file"
                {
                    out.push((start, end, value));
                }
            }
            _ => {}
        }
    }
    out
}

/// Points cards at moved files. Only the changed strings are rewritten, so the rest of the canvas,
/// unknown fields included, stays byte for byte. `None` when nothing changed or it is not JSON.
fn rewrite_card_files(json: &str, new_path: impl Fn(&str) -> Option<String>) -> Option<String> {
    serde_json::from_str::<Value>(json).ok()?;
    let mut out = String::with_capacity(json.len());
    let mut last = 0;
    for (start, end, file) in card_files(json) {
        if let Some(new) = new_path(&file) {
            out.push_str(&json[last..start]);
            out.push_str(&Value::String(new).to_string());
            last = end;
        }
    }
    (last > 0).then(|| {
        out.push_str(&json[last..]);
        out
    })
}

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// What a new note of a kind starts with: the properties and headings adding a source writes, the
/// values the owner has still to give left empty.
pub fn template(kind: &str, date: &str) -> String {
    match kind {
        "idea" => format!(
            "---\ntype: idea\nsource:\nimportance:\ncreated: {date}\ntags: []\n---\n\n\n\
             ## Examples\n\n\n## Action steps\n\n\n## Connections\n\n"
        ),
        "source" => format!(
            "---\ntype: source\nkind:\nauthor:\ncreated: {date}\ntags: [source]\n---\n\n\
             ## Summary\n\n\n## Ideas\n\n"
        ),
        "concept" => {
            format!("---\ntype: concept\ncreated: {date}\ntags: []\n---\n\n\n## Ideas\n\n")
        }
        "question" => format!(
            "---\ntype: question\nanswered: false\ncreated: {date}\ntags: []\n---\n\
             ## Answer\n\n\n## Notes used\n\n"
        ),
        "journal" => format!(
            "{}\n\n## Notes\n\n\n## Read and watched\n\n",
            markdown::frontmatter(&[
                ("type", FmValue::Scalar("journal".into())),
                ("created", FmValue::Scalar(date.into()))
            ])
            .trim_end()
        ),
        _ => String::new(),
    }
}

impl Workspace {
    pub fn open(vault: Vault, log: Arc<dyn ChangeLog>) -> Result<Workspace> {
        let index = Index::build(&vault)?;
        Ok(Workspace::with_index(vault, index, log))
    }

    fn with_index(vault: Vault, index: Index, log: Arc<dyn ChangeLog>) -> Workspace {
        Workspace {
            vault,
            index,
            log,
            changed: Changed::default(),
        }
    }

    pub fn take_changed(&mut self) -> Option<Changed> {
        let changed = std::mem::take(&mut self.changed);
        (changed != Changed::default()).then_some(changed)
    }

    /// Takes the record back when the write it announced failed.
    fn commit<T>(&self, record: i64, outcome: Result<T>) -> Result<T> {
        outcome.inspect_err(|_| self.log.retract(record))
    }

    fn record(
        &self,
        ctx: &ChangeCtx,
        kind: &str,
        id: &str,
        before: Option<&str>,
        after: Option<&str>,
    ) -> Result<i64> {
        self.log.record(
            ctx,
            &Change {
                kind: kind.into(),
                id: id.into(),
                before: before.map(str::to_string),
                after: after.map(str::to_string),
            },
        )
    }

    fn current(&self, rel: &str) -> Result<Option<String>> {
        self.vault
            .exists(rel)
            .then(|| self.vault.read(rel))
            .transpose()
    }

    /// Writes a file that must not exist yet. The index is left to the caller.
    pub fn new_file(&mut self, ctx: &ChangeCtx, rel: &str, content: &str) -> Result<Written> {
        // A file already there makes the write fail; the record still says what was found.
        let found = self.current(rel).ok().flatten();
        let record = self.record(ctx, "note", rel, found.as_deref(), Some(content))?;
        self.commit(record, self.vault.create_new(rel, content))?;
        self.changed.paths.insert(rel.to_string());
        Ok(Written {
            path: rel.to_string(),
            record,
            before: None,
            picture: false,
        })
    }

    /// Keeps a picture: copied byte for byte to a free place in the library. The journal records
    /// its path and hash, not its bytes.
    pub fn keep_file(&mut self, ctx: &ChangeCtx, from: &Path, rel: &str) -> Result<Written> {
        let hash = vault::hash_of(from)?;
        let record = self.record(ctx, "file", rel, None, Some(&hash))?;
        self.commit(record, self.vault.copy_in(from, rel))?;
        self.changed.paths.insert(rel.to_string());
        Ok(Written {
            path: rel.to_string(),
            record,
            before: None,
            picture: true,
        })
    }

    /// Replaces a file's content, creating it when missing. The index is left to the caller.
    pub fn replace_file(&mut self, ctx: &ChangeCtx, rel: &str, content: &str) -> Result<Written> {
        let before = self.current(rel)?;
        let record = self.record(ctx, "note", rel, before.as_deref(), Some(content))?;
        self.commit(record, self.vault.write(rel, content))?;
        self.changed.paths.insert(rel.to_string());
        Ok(Written {
            path: rel.to_string(),
            record,
            before,
            picture: false,
        })
    }

    /// Writes the new texts of several files, all or none, and brings them into the index once.
    pub fn replace_files(&mut self, ctx: &ChangeCtx, planned: &[(String, String)]) -> Result<()> {
        let mut written = Vec::new();
        let outcome = planned
            .iter()
            .try_for_each(|(path, content)| {
                written.push(self.replace_file(ctx, path, content)?);
                Ok(())
            })
            .and_then(|()| {
                let paths = planned.iter().map(|(path, _)| path.as_str());
                self.index.update_files(&self.vault, paths)
            });
        if outcome.is_err() {
            self.revert(written);
        }
        outcome
    }

    /// Takes back writes of an operation that failed partway, newest first: created files go to
    /// the trash, changed files get their previous text. A record stays when its file could not be
    /// put back.
    pub fn revert(&mut self, written: Vec<Written>) {
        for write in written.into_iter().rev() {
            let restored = match &write.before {
                Some(before) => self.vault.write(&write.path, before),
                None => self.vault.trash(&write.path).map(|_| ()),
            };
            if restored.is_ok() {
                self.log.retract(write.record);
            }
            if !write.picture {
                let _ = self.index.update_file(&self.vault, &write.path);
            }
        }
    }

    pub fn read(&self, rel: &str) -> Result<NoteDoc> {
        let rel = note_path(rel)?;
        let content = self.vault.read(&rel)?;
        let meta = self
            .index
            .meta(&rel)
            .ok_or_else(|| AppError::not_found(format!("{rel} is not in your second brain.")))?;
        let parsed = markdown::parse(&content);
        Ok(NoteDoc {
            hash: content_hash(&content).to_string(),
            meta,
            content,
            properties: parsed.props,
            frontmatter_broken: parsed.broken,
        })
    }

    /// Reads a note or canvas as text.
    #[allow(dead_code)] // `item_read` (M3) calls it.
    pub fn read_item(&self, rel: &str) -> Result<ItemDoc> {
        let (rel, kind) = item_path(rel)?;
        let content = self.vault.read(&rel)?;
        let mtime = std::fs::metadata(self.vault.abs(&rel)?)
            .map(|m| vault::mtime_of(&m))
            .unwrap_or_default();
        Ok(ItemDoc {
            hash: content_hash(&content).to_string(),
            path: rel,
            kind,
            content,
            mtime,
        })
    }

    /// Replaces a note or canvas. Refused when the text is not one, or when the file changed
    /// on disk since `base_hash` was read; without a hash it overwrites.
    #[allow(dead_code)] // `item_save` (M3) calls it.
    pub fn save_item(
        &mut self,
        ctx: &ChangeCtx,
        rel: &str,
        content: &str,
        base_hash: Option<&str>,
    ) -> Result<ItemDoc> {
        let (rel, kind) = item_path(rel)?;
        validate(&rel, kind, content)?;
        if let Some(base) = base_hash {
            self.unchanged_since(&rel, base)?;
        }
        self.replace_file(ctx, &rel, content)?;
        self.index.update_file(&self.vault, &rel)?;
        self.read_item(&rel)
    }

    /// Creates a note or canvas that must not exist; without `content`, an empty one.
    #[allow(dead_code)] // `item_create` (M3) calls it.
    pub fn create_item(
        &mut self,
        ctx: &ChangeCtx,
        folder: &str,
        name: &str,
        kind: ItemKind,
        content: Option<&str>,
    ) -> Result<String> {
        let content = content.unwrap_or(match kind {
            ItemKind::Note => "",
            ItemKind::Canvas => "{\n\t\"nodes\":[],\n\t\"edges\":[]\n}\n",
        });
        let stem = vault::sanitize_name(name);
        let file = format!("{stem}.{}", kind.ext());
        let rel = if folder.trim().is_empty() {
            file
        } else {
            format!("{}/{file}", vault::normalize_rel(folder)?)
        };
        let (rel, kind) = item_path(&rel)?;
        validate(&rel, kind, content)?;
        if self.index.contains_path_ci(&rel) {
            return Err(AppError::exists(format!("{rel} already exists.")));
        }
        self.new_file(ctx, &rel, content)?;
        self.index.update_file(&self.vault, &rel)?;
        Ok(rel)
    }

    fn unchanged_since(&self, rel: &str, base_hash: &str) -> Result<()> {
        let on_disk = self.vault.read(rel)?;
        if content_hash(&on_disk).to_string() != base_hash {
            return Err(AppError::conflict(format!(
                "{rel} was changed outside the editor since it was opened."
            )));
        }
        Ok(())
    }

    /// Points the cards of these canvases at the new paths, in the same request as the move.
    fn rewrite_cards(
        &mut self,
        ctx: &ChangeCtx,
        canvases: Vec<String>,
        new_path: impl Fn(&str) -> Option<String>,
    ) -> Result<()> {
        for canvas in canvases {
            let content = self.vault.read(&canvas)?;
            if let Some(text) = rewrite_card_files(&content, &new_path) {
                self.replace_file(ctx, &canvas, &text)?;
                self.index.update_file(&self.vault, &canvas)?;
            }
        }
        Ok(())
    }

    /// Creates a note that must not exist. `folder` may be empty for the vault root.
    pub fn create(
        &mut self,
        ctx: &ChangeCtx,
        folder: &str,
        name: &str,
        content: &str,
    ) -> Result<String> {
        let stem = vault::sanitize_name(name);
        let rel = if folder.trim().is_empty() {
            format!("{stem}.md")
        } else {
            format!("{}/{stem}.md", vault::normalize_rel(folder)?)
        };
        let rel = note_path(&rel)?;
        if self.index.contains_path_ci(&rel) {
            return Err(AppError::exists(format!("{rel} already exists.")));
        }
        self.new_file(ctx, &rel, content)?;
        self.index.update_file(&self.vault, &rel)?;
        Ok(rel)
    }

    /// Saves the editor's text. Refused when the file changed on disk since `base_hash` was read.
    pub fn save(
        &mut self,
        ctx: &ChangeCtx,
        rel: &str,
        content: &str,
        base_hash: Option<&str>,
    ) -> Result<NoteDoc> {
        let rel = note_path(rel)?;
        if let Some(base) = base_hash {
            self.unchanged_since(&rel, base)?;
        }
        self.replace_file(ctx, &rel, content)?;
        self.index.update_file(&self.vault, &rel)?;
        self.read(&rel)
    }

    /// Appends text to a note, creating it when missing.
    pub fn append(&mut self, ctx: &ChangeCtx, rel: &str, text: &str) -> Result<Written> {
        let rel = note_path(rel)?;
        let written = match self.current(&rel)? {
            Some(mut content) => {
                if !content.ends_with('\n') {
                    content.push('\n');
                }
                content.push_str(text);
                self.replace_file(ctx, &rel, &content)?
            }
            None => self.new_file(ctx, &rel, text)?,
        };
        self.index.update_file(&self.vault, &rel)?;
        Ok(written)
    }

    /// Renames or moves a note or canvas; its extension stays. Every canvas card showing it
    /// follows, and for a note every link that pointed to it, keeping headings and aliases. Links
    /// are decided before the move, while they still resolve.
    pub fn rename(&mut self, ctx: &ChangeCtx, from: &str, to: &str) -> Result<RenameReport> {
        let (from, kind) = item_path(from)?;
        let to_folder = vault::folder_of(&vault::normalize_rel(to)?).to_string();
        let to_file = to.rsplit(['/', '\\']).next().unwrap_or(to);
        let ext = kind.ext();
        let to_stem = vault::sanitize_name(
            to_file
                .rsplit_once('.')
                .filter(|(_, e)| e.eq_ignore_ascii_case(ext))
                .map_or(to_file, |(stem, _)| stem),
        );
        let (to, _) = item_path(&if to_folder.is_empty() {
            format!("{to_stem}.{ext}")
        } else {
            format!("{to_folder}/{to_stem}.{ext}")
        })?;
        if from == to {
            return Ok(RenameReport {
                path: to,
                updated: Vec::new(),
            });
        }
        let case_only = from.to_lowercase() == to.to_lowercase();
        if !case_only && (self.vault.exists(&to) || self.index.contains_path_ci(&to)) {
            return Err(AppError::exists(format!("{to} already exists.")));
        }
        // A source's reading copy is written once: its text is never rewritten.
        let mut sources = self.index.linking_sources(&from);
        sources.retain(|path| !self.index.get(path).is_some_and(|r| r.is_library()));
        let record = self.log.record_move(ctx, "note", &from, &to)?;
        self.commit(record, self.vault.rename(&from, &to))?;
        self.changed.paths.extend([from.clone(), to.clone()]);
        self.index.remove(&from)?;
        self.index.update_file(&self.vault, &to)?;

        // With the note at its new place, a bare name is used when it reaches the note, a path otherwise.
        let mut updated = Vec::new();
        let old_stem = vault::stem_of(&from).to_lowercase();
        let old_path = from.strip_suffix(".md").unwrap_or(&from).to_lowercase();
        // The renamed note's links to itself are rewritten too, but not reported.
        let note = (kind == ItemKind::Note).then(|| to.clone());
        for source in sources.into_iter().chain(note) {
            let content = self.vault.read(&source)?;
            let new_text = self.index.link_text_for(&to, &source);
            let rewritten = markdown::rewrite_links(&content, |link| {
                let target = link.target.replace('\\', "/").to_lowercase();
                let target = target
                    .strip_suffix(".md")
                    .unwrap_or(&target)
                    .trim_start_matches("./")
                    .to_string();
                // Only links written as the note's old name or path are rewritten; alias links keep working
                // because the alias moves with the file.
                let by_name = target == old_stem;
                let by_path = target.contains('/')
                    && (old_path == target || old_path.ends_with(&format!("/{target}")));
                (by_name || by_path).then(|| new_text.clone())
            });
            if let Some(text) = rewritten {
                self.replace_file(ctx, &source, &text)?;
                self.index.update_file(&self.vault, &source)?;
                if source != to {
                    updated.push(source);
                }
            }
        }
        let old = from.to_lowercase();
        let shows = |file: &str| file.to_lowercase() == old;
        let canvases = self.index.canvases_showing(shows);
        self.rewrite_cards(ctx, canvases, |file| shows(file).then(|| to.clone()))?;
        Ok(RenameReport { path: to, updated })
    }

    pub fn delete(&mut self, ctx: &ChangeCtx, rel: &str) -> Result<String> {
        let (rel, _) = item_path(rel)?;
        let before = self.current(&rel)?;
        let record = self.record(ctx, "note", &rel, before.as_deref(), None)?;
        let trashed = self.commit(record, self.vault.trash(&rel))?;
        self.changed.paths.insert(rel.clone());
        self.index.remove(&rel)?;
        Ok(trashed)
    }

    /// Moves several files to the trash, and says how many went there before one could not.
    pub fn delete_all(&mut self, ctx: &ChangeCtx, rels: &[String]) -> (usize, Result<()>) {
        let mut gone = Vec::new();
        let outcome = rels.iter().try_for_each(|rel| {
            let (rel, _) = item_path(rel)?;
            let before = self.current(&rel)?;
            let record = self.record(ctx, "note", &rel, before.as_deref(), None)?;
            self.commit(record, self.vault.trash(&rel))?;
            self.changed.paths.insert(rel.clone());
            gone.push(rel);
            Ok(())
        });
        let paths = gone.iter().map(String::as_str);
        let indexed = self.index.update_files(&self.vault, paths);
        (gone.len(), outcome.and(indexed))
    }

    /// Creates a folder; nothing happens when it exists.
    pub fn create_folder(&mut self, ctx: &ChangeCtx, rel: &str) -> Result<()> {
        let rel = vault::normalize_rel(rel)?;
        if self.vault.abs(&rel)?.is_dir() {
            return Ok(());
        }
        let record = self.record(ctx, "folder", &rel, None, Some(""))?;
        self.commit(record, self.vault.create_dir(&rel))?;
        self.changed.full = true;
        Ok(())
    }

    /// Moves a folder. Links by note name keep resolving; canvas cards of files under it follow;
    /// the index is rebuilt.
    pub fn rename_folder(&mut self, ctx: &ChangeCtx, from: &str, to: &str) -> Result<()> {
        let from = vault::normalize_rel(from)?;
        let to = vault::normalize_rel(to)?;
        let record = self.log.record_move(ctx, "folder", &from, &to)?;
        self.commit(record, self.vault.rename(&from, &to))?;
        self.changed.full = true;
        self.index = self.index.rebuilt(&self.vault)?;
        let prefix = format!("{}/", from.to_lowercase());
        let moved = |file: &str| {
            let under = file.to_lowercase().starts_with(&prefix);
            // Lower case can change the length of a path, so cut at its slashes, not by bytes.
            under.then(|| {
                let rest: Vec<&str> = file.split('/').skip(from.split('/').count()).collect();
                format!("{to}/{}", rest.join("/"))
            })
        };
        let canvases = self.index.canvases_showing(|file| moved(file).is_some());
        self.rewrite_cards(ctx, canvases, moved)
    }

    /// Removes an empty folder.
    pub fn delete_folder(&mut self, ctx: &ChangeCtx, rel: &str) -> Result<()> {
        let rel = vault::normalize_rel(rel)?;
        let before = self.vault.abs(&rel)?.is_dir().then_some("");
        let record = self.record(ctx, "folder", &rel, before, None)?;
        self.commit(record, self.vault.remove_empty_dir(&rel))?;
        self.changed.full = true;
        Ok(())
    }

    /// What a note or folder holds now, in the form `Change` uses. For undo.
    pub fn content_of(&self, kind: &str, rel: &str) -> Result<Option<String>> {
        match kind {
            "folder" => Ok(self.vault.abs(rel)?.is_dir().then(String::new)),
            "file" => self.vault.file_hash(rel),
            _ => self.current(&item_path(rel)?.0),
        }
    }

    /// Puts a note or folder into an earlier state; `None` removes it (a note goes to the trash).
    /// Not recorded: the journal records undo itself. The caller ends with
    /// `index.resolve_names`, once for all it put back.
    pub fn put_back(&mut self, kind: &str, rel: &str, content: Option<&str>) -> Result<()> {
        if kind == "folder" {
            match content {
                Some(_) => self.vault.create_dir(rel)?,
                None => self.vault.remove_empty_dir(rel)?,
            }
            self.changed.full = true;
            return Ok(());
        }
        if kind == "file" {
            match content {
                Some(hash) => {
                    if self.vault.file_hash(rel)?.as_deref() != Some(hash) {
                        self.vault.restore_file(rel, hash)?;
                    }
                }
                None => {
                    if self.vault.exists(rel) {
                        self.vault.trash(rel)?;
                    }
                }
            }
            self.changed.paths.insert(rel.to_string());
            return Ok(());
        }
        let (rel, _) = item_path(rel)?;
        match content {
            Some(content) => self.vault.write(&rel, content)?,
            None => {
                self.vault.trash(&rel)?;
            }
        }
        self.changed.paths.insert(rel.clone());
        self.index.take_in(&self.vault, &rel)?;
        Ok(())
    }

    /// Takes a rename back. Not recorded, as `put_back`.
    pub fn move_back(&mut self, kind: &str, from: &str, to: &str) -> Result<()> {
        self.vault.rename(from, to)?;
        if kind == "folder" {
            self.changed.full = true;
            self.index = self.index.rebuilt(&self.vault)?;
        } else {
            let (from, to) = (item_path(from)?.0, item_path(to)?.0);
            self.changed.paths.extend([from.clone(), to.clone()]);
            self.index.remove(&from)?;
            self.index.update_file(&self.vault, &to)?;
        }
        Ok(())
    }

    pub fn daily(&mut self, ctx: &ChangeCtx, date: &str) -> Result<String> {
        let rel = format!("Journal/{date}.md");
        if !self.vault.exists(&rel) {
            self.new_file(ctx, &rel, &template("journal", date))?;
            self.index.update_file(&self.vault, &rel)?;
        }
        Ok(rel)
    }
}

#[cfg(test)]
pub mod testing {
    use super::*;

    pub fn workspace(notes: &[(&str, &str)]) -> (tempfile::TempDir, Workspace) {
        let (dir, vault, index) = crate::index::testing::fixture(notes);
        let log = Arc::new(crate::changes::NoLog::default());
        (dir, Workspace::with_index(vault, index, log))
    }
}

#[cfg(test)]
mod tests {
    use super::testing::workspace;
    use super::*;

    fn ctx() -> ChangeCtx {
        ChangeCtx::user("test")
    }

    #[test]
    fn rename_rewrites_links() {
        let (_d, mut ws) = workspace(&[
            (
                "A.md",
                "See [[B]], [[b|x]], [[B#Part]], [[Sub/B]] and `[[B]]` and [[bee]].\n",
            ),
            ("Sub/B.md", "---\naliases: [bee]\n---\nself [[B]]"),
            ("Other.md", "[[Unrelated]]"),
        ]);
        let report = ws.rename(&ctx(), "Sub/B.md", "Sub/C.md").unwrap();
        assert_eq!(report.path, "Sub/C.md");
        assert_eq!(report.updated, vec!["A.md"]);
        assert_eq!(
            ws.vault.read("A.md").unwrap(),
            "See [[C]], [[C|x]], [[C#Part]], [[C]] and `[[B]]` and [[bee]].\n"
        );
        assert_eq!(ws.index.backlinks("Sub/C.md").len(), 5);
        assert!(ws.index.get("Sub/B.md").is_none());
        assert_eq!(ws.vault.read("Other.md").unwrap(), "[[Unrelated]]");
    }

    #[test]
    fn rename_never_rewrites_a_reading_copy() {
        let copy = "---\ntype: source-text\nsource: \"[[Study]]\"\n---\nOn [[Study]]. ^p1\n";
        let (_d, mut ws) = workspace(&[
            ("Sources/Study.md", "Full text: [[Study (text)]]"),
            ("Library/Study (text).md", copy),
        ]);
        let report = ws
            .rename(&ctx(), "Sources/Study.md", "Sources/Paper.md")
            .unwrap();
        assert!(report.updated.is_empty());
        assert_eq!(ws.vault.read("Library/Study (text).md").unwrap(), copy);
    }

    #[test]
    fn rename_refuses_to_clobber_and_qualifies_ambiguous_names() {
        let (_d, mut ws) = workspace(&[
            ("A.md", "[[Old]]"),
            ("Old.md", "x"),
            ("Taken.md", "keep"),
            ("Deep/Dir/Twin.md", "t"),
        ]);
        assert_eq!(
            ws.rename(&ctx(), "Old.md", "Taken.md").unwrap_err().kind,
            "exists"
        );
        assert_eq!(ws.vault.read("Taken.md").unwrap(), "keep");
        // Moving next to nothing but sharing a name with a shallower note: the link gets a path.
        ws.create(&ctx(), "", "Twin", "root twin").unwrap();
        ws.vault.write("A.md", "[[Deep/Dir/Twin]]").unwrap();
        ws.index.update_file(&ws.vault, "A.md").unwrap();
        let report = ws
            .rename(&ctx(), "Deep/Dir/Twin.md", "Deep/Twin.md")
            .unwrap();
        assert_eq!(report.updated, vec!["A.md"]);
        assert_eq!(ws.vault.read("A.md").unwrap(), "[[Deep/Twin]]");
        // Case-only rename.
        assert_eq!(
            ws.rename(&ctx(), "Old.md", "old.md").unwrap().path,
            "old.md"
        );
        assert_eq!(ws.index.resolve("Old", "A.md").as_deref(), Some("old.md"));
    }

    #[test]
    fn save_detects_outside_change() {
        let (_d, mut ws) = workspace(&[("A.md", "one")]);
        let doc = ws.read("A.md").unwrap();
        let saved = ws.save(&ctx(), "A.md", "two", Some(&doc.hash)).unwrap();
        std::fs::write(ws.vault.abs("A.md").unwrap(), "changed by Obsidian").unwrap();
        let err = ws
            .save(&ctx(), "A.md", "three", Some(&saved.hash))
            .unwrap_err();
        assert_eq!(err.kind, "conflict");
        assert_eq!(ws.vault.read("A.md").unwrap(), "changed by Obsidian");
        ws.save(&ctx(), "A.md", "three", None).unwrap();
        assert_eq!(ws.vault.read("A.md").unwrap(), "three");
    }

    #[test]
    fn create_delete_daily() {
        let (_d, mut ws) = workspace(&[]);
        let path = ws
            .create(
                &ctx(),
                "Ideas",
                "What is: flow?",
                &template("idea", "2026-12-08"),
            )
            .unwrap();
        assert_eq!(path, "Ideas/What is flow.md");
        assert_eq!(ws.index.meta(&path).unwrap().kind, "idea");
        assert_eq!(
            ws.create(&ctx(), "ideas", "what is flow", "")
                .unwrap_err()
                .kind,
            "exists"
        );
        assert!(ws.create(&ctx(), "../out", "x", "").is_err());
        assert_eq!(ws.delete(&ctx(), &path).unwrap(), ".trash/What is flow.md");
        assert!(ws.index.meta(&path).is_none());
        assert_eq!(
            ws.daily(&ctx(), "2026-12-08").unwrap(),
            "Journal/2026-12-08.md"
        );
        assert_eq!(
            ws.daily(&ctx(), "2026-12-08").unwrap(),
            "Journal/2026-12-08.md"
        );
        assert_eq!(
            ws.index.meta("Journal/2026-12-08.md").unwrap().kind,
            "journal"
        );
        assert!(ws.read(".trash/What is flow.md").is_err());
    }

    const MAP: &str = include_str!("../../scripts/sample-vault/Map.canvas");

    /// A canvas with one card for `file`, and fields this app does not know.
    fn card(file: &str) -> String {
        format!(
            "{{\"nodes\":[{{\"id\":\"n\",\"type\":\"file\",\"file\":\"{file}\",\"subpath\":\"#H\",\"x\":0,\"y\":0,\"width\":1,\"height\":1,\"mine\":{{\"file\":\"{file}\"}}}},\n  {{\"id\":\"u\",\"type\":\"widget\",\"x\":0,\"y\":0,\"width\":1,\"height\":1}}],\n \"edges\":[], \"extra\": \"{file}\"}}"
        )
    }

    #[test]
    fn items_are_listed_saved_and_guarded() {
        let (_d, mut ws) = workspace(&[("Map.canvas", MAP)]);
        let listed: Vec<(String, ItemKind)> = ws
            .index
            .items()
            .into_iter()
            .map(|i| (i.name, i.kind))
            .collect();
        assert_eq!(listed, [("Map".to_string(), ItemKind::Canvas)]);
        assert_eq!(ws.index.len(), 0);

        let doc = ws.read_item("Map.canvas").unwrap();
        assert_eq!((doc.kind, doc.content.as_str()), (ItemKind::Canvas, MAP));
        for bad in [
            "not json",
            "{}",
            "{\"nodes\":[],\"edges\":[{\"id\":\"e\"}]}",
            "{\"nodes\":[{\"id\":\"n\",\"type\":\"text\",\"x\":0,\"y\":0,\"width\":1,\"height\":1}],\"edges\":[]}",
        ] {
            let err = ws.save_item(&ctx(), "Map.canvas", bad, None).unwrap_err();
            assert_eq!(err.kind, "invalid", "{bad}");
        }
        assert_eq!(ws.vault.read("Map.canvas").unwrap(), MAP);

        // Unknown fields and card types survive; the app's own write is not news.
        let next = card("x.md");
        let saved = ws
            .save_item(&ctx(), "Map.canvas", &next, Some(&doc.hash))
            .unwrap();
        assert_eq!(saved.content, next);
        assert_eq!(
            ws.index.update_file(&ws.vault, "Map.canvas").unwrap(),
            crate::index::Change::Unchanged
        );
        std::fs::write(ws.vault.abs("Map.canvas").unwrap(), MAP).unwrap();
        let err = ws
            .save_item(&ctx(), "Map.canvas", &next, Some(&saved.hash))
            .unwrap_err();
        assert_eq!(err.kind, "conflict");
        assert_eq!(
            ws.index.update_file(&ws.vault, "Map.canvas").unwrap(),
            crate::index::Change::Updated
        );
    }

    #[test]
    fn items_a_base_file_is_left_alone_and_not_listed() {
        let base = "views:\n  - type: table\n";
        let (_d, mut ws) = workspace(&[("All.base", base), ("N.md", "n")]);
        assert!(ws.index.items().is_empty());
        assert_eq!(ws.index.len(), 1);
        assert_eq!(ws.read_item("All.base").unwrap_err().kind, "invalid");
        let save = ws.save_item(&ctx(), "All.base", "x", None);
        assert_eq!(save.unwrap_err().kind, "invalid");
        ws.index.update_file(&ws.vault, "All.base").unwrap();
        assert!(ws.index.items().is_empty());
        assert_eq!(ws.vault.read("All.base").unwrap(), base);
    }

    #[test]
    fn items_are_created_moved_and_trashed() {
        let (_d, mut ws) = workspace(&[]);
        let canvas = ws
            .create_item(&ctx(), "Boards", "Plan", ItemKind::Canvas, None)
            .unwrap();
        assert_eq!(canvas, "Boards/Plan.canvas");
        assert_eq!(
            ws.create_item(&ctx(), "boards", "plan", ItemKind::Canvas, None)
                .unwrap_err()
                .kind,
            "exists"
        );
        let moved = ws.rename(&ctx(), &canvas, "Boards/Next.canvas").unwrap();
        assert_eq!(moved.path, "Boards/Next.canvas");
        let paths: Vec<String> = ws.index.items().into_iter().map(|i| i.path).collect();
        assert_eq!(paths, ["Boards/Next.canvas"]);

        // What undo uses.
        let content = ws.content_of("note", &moved.path).unwrap().unwrap();
        ws.move_back("note", &moved.path, &canvas).unwrap();
        ws.put_back("note", &canvas, None).unwrap();
        assert!(ws.index.items().is_empty());
        ws.put_back("note", &canvas, Some(&content)).unwrap();
        assert_eq!(ws.index.items()[0].path, canvas);
        assert!(ws.content_of("note", "x.png").is_err());
    }

    #[test]
    fn items_canvas_cards_follow_a_renamed_note_and_folder() {
        let (_d, mut ws) = workspace(&[
            ("Box/N.md", "n"),
            ("Box/Map.canvas", &card("Box/N.md")),
            ("Other.canvas", &card("Elsewhere.md")),
        ]);
        ws.rename(&ctx(), "Box/N.md", "Box/M.md").unwrap();
        let expect = |file: &str| {
            // Only the card's own `file` changes; the same text elsewhere stays.
            card("Box/N.md").replacen("\"Box/N.md\"", &format!("\"{file}\""), 1)
        };
        assert_eq!(ws.vault.read("Box/Map.canvas").unwrap(), expect("Box/M.md"));
        ws.rename_folder(&ctx(), "Box", "Crate").unwrap();
        assert_eq!(
            ws.vault.read("Crate/Map.canvas").unwrap(),
            expect("Crate/M.md")
        );
        assert_eq!(ws.vault.read("Other.canvas").unwrap(), card("Elsewhere.md"));
        assert_eq!(
            ws.index.canvases_showing(|f| f == "Crate/M.md"),
            ["Crate/Map.canvas"]
        );
    }
}
