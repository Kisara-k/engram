//! Note and folder operations that touch both the files and the index. Callers hold the lock on
//! both. This is the only module that writes to an open vault: each write is recorded in the
//! `ChangeLog` before it happens, and noted so the UI can be told.

use crate::changes::{Change, ChangeCtx, ChangeLog};
use crate::error::{AppError, Result};
use crate::index::{Index, NoteMeta, content_hash};
use crate::markdown::{self, FmValue};
use crate::vault::{self, Vault};
use serde::Serialize;
use std::collections::BTreeSet;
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
}

#[derive(Debug, Serialize)]
pub struct NoteDoc {
    pub meta: NoteMeta,
    pub content: String,
    /// Hash of the content as read; sent back with a save to detect a change made elsewhere.
    pub hash: String,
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
            "{rel} is not a note in this vault."
        )));
    }
    Ok(rel)
}

pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub fn template(kind: &str, date: &str) -> String {
    match kind {
        "idea" => format!(
            "{}\n\n\n## Why it matters\n\n\n## Connections\n\n",
            markdown::frontmatter(&[
                ("type", FmValue::Scalar("idea".into())),
                ("created", FmValue::Scalar(date.into())),
                ("tags", FmValue::List(vec![]))
            ])
            .trim_end()
        ),
        "source" => format!(
            "{}\n\n## Summary\n\n\n## Ideas\n\n",
            markdown::frontmatter(&[
                ("type", FmValue::Scalar("source".into())),
                ("created", FmValue::Scalar(date.into())),
                ("tags", FmValue::List(vec!["source".into()]))
            ])
            .trim_end()
        ),
        "concept" => format!(
            "{}\n\n\n## Ideas\n\n",
            markdown::frontmatter(&[
                ("type", FmValue::Scalar("concept".into())),
                ("created", FmValue::Scalar(date.into()))
            ])
            .trim_end()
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
        })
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
            let _ = self.index.update_file(&self.vault, &write.path);
        }
    }

    pub fn read(&self, rel: &str) -> Result<NoteDoc> {
        let rel = note_path(rel)?;
        let content = self.vault.read(&rel)?;
        let meta = self
            .index
            .meta(&rel)
            .ok_or_else(|| AppError::not_found(format!("{rel} is not in the vault.")))?;
        Ok(NoteDoc {
            hash: content_hash(&content).to_string(),
            meta,
            content,
        })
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
            let on_disk = self.vault.read(&rel)?;
            if content_hash(&on_disk).to_string() != base {
                return Err(AppError::conflict(format!(
                    "{rel} was changed outside the editor since it was opened."
                )));
            }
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

    /// Renames or moves a note and rewrites every link that pointed to it, keeping headings and
    /// aliases. Links are decided before the move, while they still resolve.
    pub fn rename(&mut self, ctx: &ChangeCtx, from: &str, to: &str) -> Result<RenameReport> {
        let from = note_path(from)?;
        let to_folder = vault::folder_of(&vault::normalize_rel(to)?).to_string();
        let to_stem =
            vault::sanitize_name(vault::stem_of(to.rsplit(['/', '\\']).next().unwrap_or(to)));
        let to = note_path(&if to_folder.is_empty() {
            format!("{to_stem}.md")
        } else {
            format!("{to_folder}/{to_stem}.md")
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
        let sources = self.index.linking_sources(&from);
        let record = self.log.record_move(ctx, "note", &from, &to)?;
        self.commit(record, self.vault.rename(&from, &to))?;
        self.changed.paths.extend([from.clone(), to.clone()]);
        self.index.remove(&from)?;
        self.index.update_file(&self.vault, &to)?;

        // With the note at its new place, a bare name is used when it reaches the note, a path otherwise.
        let mut updated = Vec::new();
        let old_stem = vault::stem_of(&from).to_lowercase();
        let old_path = from[..from.len() - 3].to_lowercase();
        // The renamed note's links to itself are rewritten too, but not reported.
        for source in sources.into_iter().chain([to.clone()]) {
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
        Ok(RenameReport { path: to, updated })
    }

    pub fn delete(&mut self, ctx: &ChangeCtx, rel: &str) -> Result<String> {
        let rel = note_path(rel)?;
        let before = self.current(&rel)?;
        let record = self.record(ctx, "note", &rel, before.as_deref(), None)?;
        let trashed = self.commit(record, self.vault.trash(&rel))?;
        self.changed.paths.insert(rel.clone());
        self.index.remove(&rel)?;
        Ok(trashed)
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

    /// Moves a folder. Links by note name keep resolving; the index is rebuilt.
    pub fn rename_folder(&mut self, ctx: &ChangeCtx, from: &str, to: &str) -> Result<()> {
        let from = vault::normalize_rel(from)?;
        let to = vault::normalize_rel(to)?;
        let record = self.log.record_move(ctx, "folder", &from, &to)?;
        self.commit(record, self.vault.rename(&from, &to))?;
        self.changed.full = true;
        self.index = Index::build(&self.vault)?;
        Ok(())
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
            _ => self.current(&note_path(rel)?),
        }
    }

    /// Puts a note or folder into an earlier state; `None` removes it (a note goes to the trash).
    /// Not recorded: the journal records undo itself.
    pub fn put_back(&mut self, kind: &str, rel: &str, content: Option<&str>) -> Result<()> {
        if kind == "folder" {
            match content {
                Some(_) => self.vault.create_dir(rel)?,
                None => self.vault.remove_empty_dir(rel)?,
            }
            self.changed.full = true;
            return Ok(());
        }
        let rel = note_path(rel)?;
        match content {
            Some(content) => self.vault.write(&rel, content)?,
            None => {
                self.vault.trash(&rel)?;
            }
        }
        self.changed.paths.insert(rel.clone());
        self.index.update_file(&self.vault, &rel)?;
        Ok(())
    }

    /// Takes a rename back. Not recorded, as `put_back`.
    pub fn move_back(&mut self, kind: &str, from: &str, to: &str) -> Result<()> {
        self.vault.rename(from, to)?;
        if kind == "folder" {
            self.changed.full = true;
            self.index = Index::build(&self.vault)?;
        } else {
            self.changed
                .paths
                .extend([from.to_string(), to.to_string()]);
            self.index.remove(from)?;
            self.index.update_file(&self.vault, to)?;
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
}
