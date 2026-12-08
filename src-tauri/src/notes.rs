//! Note operations that touch both the files and the index. Callers hold the lock on both.

use crate::error::{AppError, Result};
use crate::index::{Index, NoteMeta, content_hash};
use crate::markdown::{self, FmValue};
use crate::vault::{self, Vault};
use serde::Serialize;

pub struct Workspace {
    pub vault: Vault,
    pub index: Index,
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
    pub fn open(vault: Vault) -> Result<Workspace> {
        let index = Index::build(&vault)?;
        Ok(Workspace { vault, index })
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
    pub fn create(&mut self, folder: &str, name: &str, content: &str) -> Result<String> {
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
        self.vault.create_new(&rel, content)?;
        self.index.update_file(&self.vault, &rel)?;
        Ok(rel)
    }

    /// Saves the editor's text. Refused when the file changed on disk since `base_hash` was read.
    pub fn save(&mut self, rel: &str, content: &str, base_hash: Option<&str>) -> Result<NoteDoc> {
        let rel = note_path(rel)?;
        if let Some(base) = base_hash {
            let on_disk = self.vault.read(&rel)?;
            if content_hash(&on_disk).to_string() != base {
                return Err(AppError::conflict(format!(
                    "{rel} was changed outside the editor since it was opened."
                )));
            }
        }
        self.vault.write(&rel, content)?;
        self.index.update_file(&self.vault, &rel)?;
        self.read(&rel)
    }

    /// Appends text to a note, creating it when missing.
    pub fn append(&mut self, rel: &str, text: &str) -> Result<()> {
        let rel = note_path(rel)?;
        if self.vault.exists(&rel) {
            let mut content = self.vault.read(&rel)?;
            if !content.ends_with('\n') {
                content.push('\n');
            }
            content.push_str(text);
            self.vault.write(&rel, &content)?;
        } else {
            self.vault.create_new(&rel, text)?;
        }
        self.index.update_file(&self.vault, &rel)?;
        Ok(())
    }

    /// Renames or moves a note and rewrites every link that pointed to it, keeping headings and
    /// aliases. Links are decided before the move, while they still resolve.
    pub fn rename(&mut self, from: &str, to: &str) -> Result<RenameReport> {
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
        self.vault.rename(&from, &to)?;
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
                self.vault.write(&source, &text)?;
                self.index.update_file(&self.vault, &source)?;
                if source != to {
                    updated.push(source);
                }
            }
        }
        Ok(RenameReport { path: to, updated })
    }

    pub fn delete(&mut self, rel: &str) -> Result<String> {
        let rel = note_path(rel)?;
        let trashed = self.vault.trash(&rel)?;
        self.index.remove(&rel)?;
        Ok(trashed)
    }

    /// Moves a folder. Links by note name keep resolving; the index is rebuilt.
    pub fn rename_folder(&mut self, from: &str, to: &str) -> Result<()> {
        self.vault.rename(from, to)?;
        self.index = Index::build(&self.vault)?;
        Ok(())
    }

    pub fn daily(&mut self, date: &str) -> Result<String> {
        let rel = format!("Journal/{date}.md");
        if !self.vault.exists(&rel) {
            self.vault.create_new(&rel, &template("journal", date))?;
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
        (dir, Workspace { vault, index })
    }
}

#[cfg(test)]
mod tests {
    use super::testing::workspace;
    use super::*;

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
        let report = ws.rename("Sub/B.md", "Sub/C.md").unwrap();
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
        assert_eq!(ws.rename("Old.md", "Taken.md").unwrap_err().kind, "exists");
        assert_eq!(ws.vault.read("Taken.md").unwrap(), "keep");
        // Moving next to nothing but sharing a name with a shallower note: the link gets a path.
        ws.create("", "Twin", "root twin").unwrap();
        ws.vault.write("A.md", "[[Deep/Dir/Twin]]").unwrap();
        ws.index.update_file(&ws.vault, "A.md").unwrap();
        let report = ws.rename("Deep/Dir/Twin.md", "Deep/Twin.md").unwrap();
        assert_eq!(report.updated, vec!["A.md"]);
        assert_eq!(ws.vault.read("A.md").unwrap(), "[[Deep/Twin]]");
        // Case-only rename.
        assert_eq!(ws.rename("Old.md", "old.md").unwrap().path, "old.md");
        assert_eq!(ws.index.resolve("Old", "A.md").as_deref(), Some("old.md"));
    }

    #[test]
    fn save_detects_outside_change() {
        let (_d, mut ws) = workspace(&[("A.md", "one")]);
        let doc = ws.read("A.md").unwrap();
        let saved = ws.save("A.md", "two", Some(&doc.hash)).unwrap();
        std::fs::write(ws.vault.abs("A.md").unwrap(), "changed by Obsidian").unwrap();
        let err = ws.save("A.md", "three", Some(&saved.hash)).unwrap_err();
        assert_eq!(err.kind, "conflict");
        assert_eq!(ws.vault.read("A.md").unwrap(), "changed by Obsidian");
        ws.save("A.md", "three", None).unwrap();
        assert_eq!(ws.vault.read("A.md").unwrap(), "three");
    }

    #[test]
    fn create_delete_daily() {
        let (_d, mut ws) = workspace(&[]);
        let path = ws
            .create("Ideas", "What is: flow?", &template("idea", "2026-12-08"))
            .unwrap();
        assert_eq!(path, "Ideas/What is flow.md");
        assert_eq!(ws.index.meta(&path).unwrap().kind, "idea");
        assert_eq!(
            ws.create("ideas", "what is flow", "").unwrap_err().kind,
            "exists"
        );
        assert!(ws.create("../out", "x", "").is_err());
        assert_eq!(ws.delete(&path).unwrap(), ".trash/What is flow.md");
        assert!(ws.index.meta(&path).is_none());
        assert_eq!(ws.daily("2026-12-08").unwrap(), "Journal/2026-12-08.md");
        assert_eq!(ws.daily("2026-12-08").unwrap(), "Journal/2026-12-08.md");
        assert_eq!(
            ws.index.meta("Journal/2026-12-08.md").unwrap().kind,
            "journal"
        );
        assert!(ws.read(".trash/What is flow.md").is_err());
    }
}
