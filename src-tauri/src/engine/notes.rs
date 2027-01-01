//! Notes and folders.

use super::Engine;
use crate::changes::{ChangeCtx, Origin};
use crate::error::Result;
use crate::index::{ItemMeta, NoteMeta, TagCount};
use crate::notes::{self, NoteDoc, RenameReport};
use crate::vault::{folder_of, stem_of};
use serde::Serialize;

#[derive(Serialize)]
pub struct Listing {
    notes: Vec<NoteMeta>,
    folders: Vec<String>,
    tags: Vec<TagCount>,
    /// Canvases; notes are in `notes`.
    files: Vec<ItemMeta>,
}

impl Engine {
    pub fn notes_list(&self) -> Result<Listing> {
        self.with_ws(|ws| {
            Ok(Listing {
                notes: ws.index.list(),
                folders: ws.vault.list_dirs()?,
                tags: ws.index.tags(),
                files: ws.index.items(),
            })
        })
    }

    pub fn note_read(&self, path: &str) -> Result<NoteDoc> {
        self.with_ws(|ws| ws.read(path))
    }

    pub fn note_save(
        &self,
        ctx: &ChangeCtx,
        path: &str,
        content: &str,
        base_hash: Option<&str>,
    ) -> Result<NoteDoc> {
        let by_hand = ctx.origin == Origin::User;
        self.write_reporting(
            |ws| ws.save(ctx, path, content, base_hash),
            |changed| {
                // The user's own save comes from the editor that holds this text. Naming the note
                // would make the editor reload it, or report a conflict with what was typed since.
                if by_hand {
                    changed.paths.clear();
                }
            },
        )
    }

    /// Creates a note from `content`, or from the named template when there is none.
    pub fn note_create(
        &self,
        ctx: &ChangeCtx,
        folder: &str,
        name: &str,
        template: Option<&str>,
        content: Option<String>,
    ) -> Result<String> {
        let content = content
            .unwrap_or_else(|| notes::template(template.unwrap_or_default(), &notes::today()));
        self.write(|ws| ws.create(ctx, folder, name, &content))
    }

    pub fn note_rename(&self, ctx: &ChangeCtx, from: &str, to: &str) -> Result<RenameReport> {
        let (old, new) = (stem_of(from), stem_of(to));
        let text = if folder_of(from) == folder_of(to) {
            format!("Renamed {old} to {new}")
        } else {
            format!("Moved {old} to {}", to.trim_end_matches(".md"))
        };
        let report = self.grouped(ctx, &text, |ctx| self.write(|ws| ws.rename(ctx, from, to)))?;
        self.declined_moved(from, &report.path);
        Ok(report)
    }

    /// Replaces a note's text as one request of its own, which the editor's next save does not extend,
    /// and gives its number. `text` names the change in the history.
    pub fn note_change(
        &self,
        ctx: &ChangeCtx,
        path: &str,
        content: &str,
        base_hash: &str,
        text: &str,
    ) -> Result<Option<i64>> {
        self.grouped(ctx, text, |ctx| {
            self.write(|ws| ws.save(ctx, path, content, Some(base_hash)))?;
            Ok(ctx.request)
        })
    }

    /// Moves a note to the trash folder, and gives the number of the request it is in the history.
    pub fn note_delete(&self, ctx: &ChangeCtx, path: &str) -> Result<Option<i64>> {
        let text = format!("Moved {} to the trash", stem_of(path));
        self.grouped(ctx, &text, |ctx| {
            self.write(|ws| ws.delete(ctx, path))?;
            Ok(ctx.request)
        })
    }

    pub fn note_append(&self, ctx: &ChangeCtx, path: &str, text: &str) -> Result<()> {
        self.write(|ws| ws.append(ctx, path, text).map(|_| ()))
    }

    pub fn folder_create(&self, ctx: &ChangeCtx, path: &str) -> Result<()> {
        self.write(|ws| ws.create_folder(ctx, path))
    }

    pub fn folder_rename(&self, ctx: &ChangeCtx, from: &str, to: &str) -> Result<()> {
        self.grouped(ctx, &format!("Renamed folder {from} to {to}"), |ctx| {
            self.write(|ws| ws.rename_folder(ctx, from, to))
        })
    }

    pub fn folder_delete(&self, ctx: &ChangeCtx, path: &str) -> Result<()> {
        self.grouped(ctx, &format!("Removed folder {path}"), |ctx| {
            self.write(|ws| ws.delete_folder(ctx, path))
        })
    }

    /// Today's journal note, created when missing.
    pub fn daily_note(&self, ctx: &ChangeCtx) -> Result<String> {
        self.write(|ws| ws.daily(ctx, &notes::today()))
    }
}
