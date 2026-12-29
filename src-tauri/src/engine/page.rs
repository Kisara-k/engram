//! A web page the owner wants to add: opened once, and kept beside the pasted texts until its
//! source is saved. Called by the window's commands only; nothing an agent can call leads here.

use super::{Engine, SourceFile};
use crate::ai::readers::address::{self, Page};
use crate::error::{AppError, Result};
use crate::vault;
use std::path::{Component, Path};

/// The ending of a kept page.
const ENDING: &str = "page";

impl Engine {
    /// Opens the page at an address and answers with what it holds, as the preview of a file.
    pub async fn page_fetch(&self, address: &str) -> Result<SourceFile> {
        let page = address::fetch(address).await?;
        let engine = self.clone();
        tokio::task::spawn_blocking(move || engine.page_keep(&page))
            .await
            .map_err(|e| AppError::new("io", format!("The page could not be read: {e}")))?
    }

    pub(super) fn page_keep(&self, page: &Page) -> Result<SourceFile> {
        // A page that cannot be read leaves nothing behind.
        let title = page.read()?.title;
        let title: String = title.chars().take(80).collect();
        let folder = self.inner.config_dir.join("attachments").join(format!(
            "{}-{}",
            chrono::Utc::now().timestamp_millis(),
            self.next_id("page")
        ));
        std::fs::create_dir_all(&folder)?;
        let file = folder.join(format!("{}.{ENDING}", vault::sanitize_name(&title)));
        std::fs::write(&file, page.kept())?;
        self.source_preview(&[file.display().to_string()], None, "")?
            .pop()
            .ok_or_else(|| AppError::invalid("The page could not be read."))
    }

    /// Removes a kept page that is not added after all.
    pub fn page_discard(&self, file: &str) -> Result<()> {
        let path = Path::new(file);
        let straight = path
            .components()
            .all(|c| !matches!(c, Component::ParentDir | Component::CurDir));
        let ours = straight
            && self.is_pasted(file)
            && path.extension().is_some_and(|e| e == ENDING)
            && path.is_file();
        if let Some(folder) = path.parent().filter(|_| ours) {
            std::fs::remove_dir_all(folder)?;
        }
        Ok(())
    }
}
