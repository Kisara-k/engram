//! The entries of a zip file (EPUB, Office, OpenDocument, exports), read with bounds. Entries are
//! only ever looked up by name in memory; nothing is written to disk.

use crate::error::{AppError, Result};
use std::io::{Cursor, Read};
use zip::ZipArchive;

const ENTRY_BYTES: u64 = 256 * 1024 * 1024;
const TOTAL_BYTES: u64 = 768 * 1024 * 1024;

pub struct Pack {
    zip: ZipArchive<Cursor<Vec<u8>>>,
    taken: u64,
}

impl Pack {
    pub fn open(bytes: Vec<u8>) -> Result<Pack> {
        let zip = ZipArchive::new(Cursor::new(bytes))
            .map_err(|_| AppError::invalid("This file is a damaged archive."))?;
        Ok(Pack { zip, taken: 0 })
    }

    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.zip.file_names().map(String::from).collect();
        names.retain(|n| !n.ends_with('/'));
        names.sort_by_key(|n| (n.len(), n.clone()));
        names
    }

    pub fn has(&self, name: &str) -> bool {
        self.zip.index_for_name(name).is_some()
    }

    /// An entry, or an error that says why it is not given: missing, locked or too large.
    pub fn entry(&mut self, name: &str) -> Result<Vec<u8>> {
        let locked = |e: zip::result::ZipError| {
            AppError::invalid(format!("{name} in the archive cannot be read: {e}"))
        };
        let limit = ENTRY_BYTES.min(TOTAL_BYTES - self.taken);
        let file = self.zip.by_name(name).map_err(locked)?;
        let mut bytes = Vec::new();
        file.take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| AppError::invalid(format!("{name} in the archive is damaged: {e}")))?;
        if bytes.len() as u64 > limit {
            return Err(AppError::invalid(
                "The archive unpacks to more than can be read.",
            ));
        }
        self.taken += bytes.len() as u64;
        Ok(bytes)
    }

    pub fn bytes(&mut self, name: &str) -> Option<Vec<u8>> {
        self.entry(name).ok()
    }

    pub fn text(&mut self, name: &str) -> Option<String> {
        super::text::decode(&self.bytes(name)?)
    }
}

/// `href` as written in the file at `from`, as the name of an entry.
pub fn resolve(from: &str, href: &str) -> String {
    let href = href.split(['#', '?']).next().unwrap_or_default();
    let href = percent(href);
    let mut parts: Vec<&str> = match href.starts_with('/') {
        true => Vec::new(),
        false => from.split('/').collect(),
    };
    parts.pop();
    for part in href.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// Percent escapes of a link, undone.
pub fn percent(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(a), Some(b)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push((a * 16 + b) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
