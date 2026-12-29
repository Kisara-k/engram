//! Source files to Markdown that holds all their data, and sections. No model involved.

mod data;
mod detect;
mod office;
mod pack;
mod pdf;
mod tables;
mod text;
mod web;
mod winrt;

use crate::ai::plain;
use crate::error::{AppError, Result};
use regex::Regex;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

#[derive(Debug, Clone, Serialize)]
pub struct Section {
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SourceDoc {
    pub title: String,
    pub author: Option<String>,
    /// book, article, transcript or text.
    pub kind: String,
    pub sections: Vec<Section>,
    /// The text before it was cut into sections.
    #[serde(skip)]
    pub raw: String,
    /// The pictures its text shows. One stands in the text as a line of its own,
    /// `![[<name>]]` or `![[<name>|<caption>]]`.
    #[serde(skip)]
    #[allow(dead_code)]
    pub pictures: Vec<Picture>,
}

/// A picture of a source, as an image file the window can show.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Picture {
    /// Unique in its source, with the extension of its type: `1.png`.
    pub name: String,
    pub bytes: Vec<u8>,
}

const MAX_BYTES: u64 = 256 * 1024 * 1024;

/// The usual types, for a file dialog's hint. No file is refused for its extension. Programs and
/// scripts are left out: this list also says which kept originals the system may open.
pub const SUPPORTED: &[&str] = &[
    "txt", "md", "markdown", "srt", "vtt", "html", "htm", "epub", "pdf", "docx", "pptx", "xlsx",
    "xls", "ods", "odt", "odp", "rtf", "csv", "tsv", "json", "jsonl", "xml", "yaml", "yml", "toml",
    "ini", "log", "zip", "png", "jpg", "jpeg", "webp", "bmp", "gif",
];

/// The pictures of one source as they are collected; the same picture is kept once.
#[derive(Default)]
struct Pictures {
    list: Vec<Picture>,
    seen: HashMap<[u8; 32], String>,
}

impl Pictures {
    fn add(&mut self, bytes: Vec<u8>, extension: &str) -> String {
        let hash: [u8; 32] = Sha256::digest(&bytes).into();
        if let Some(name) = self.seen.get(&hash) {
            return name.clone();
        }
        let name = format!("{}.{extension}", self.list.len() + 1);
        self.seen.insert(hash, name.clone());
        self.list.push(Picture {
            name: name.clone(),
            bytes,
        });
        name
    }

    /// Keeps a picture of a type the window can show and gives the line that shows it.
    fn line(&mut self, bytes: Vec<u8>, caption: &str) -> Option<String> {
        let extension = image_extension(&bytes)?;
        let name = self.add(bytes, extension);
        Some(embed(&name, caption))
    }
}

fn embed(name: &str, caption: &str) -> String {
    let caption: String = caption
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !matches!(c, '[' | ']' | '|'))
        .take(200)
        .collect();
    match caption.is_empty() {
        true => format!("![[{name}]]"),
        false => format!("![[{name}|{caption}]]"),
    }
}

/// The extension of a picture, told by its first bytes.
fn image_extension(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xff, 0xd8, 0xff, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("webp"),
        [b'B', b'M', _, _, _, _, 0, 0, 0, 0, ..] => Some("bmp"),
        _ => {
            let head = String::from_utf8_lossy(&bytes[..bytes.len().min(600)]).to_lowercase();
            let head = head.trim_start_matches('\u{feff}').trim_start();
            (head.starts_with("<svg") || head.starts_with("<?xml") && head.contains("<svg"))
                .then_some("svg")
        }
    }
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("valid pattern")
}

fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

/// A fenced block that nothing inside it can close.
fn fenced(language: &str, text: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    for c in text.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}{language}\n{}\n{fence}", text.trim_end())
}

/// A Markdown table; the first row is the head. Short rows are filled up.
fn table(rows: &[Vec<String>]) -> String {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    if columns == 0 {
        return String::new();
    }
    let mut out = String::new();
    for (i, row) in rows.iter().enumerate() {
        out.push('|');
        for column in 0..columns {
            let cell = row.get(column).map_or("", String::as_str).trim();
            out.push(' ');
            out.push_str(
                &cell
                    .replace('|', "\\|")
                    .replace("\r\n", "\n")
                    .replace('\n', " "),
            );
            out.push_str(" |");
        }
        out.push('\n');
        if i == 0 {
            out.push('|');
            out.push_str(&" --- |".repeat(columns));
            out.push('\n');
        }
    }
    out.trim_end().to_string()
}

/// Blocks with a blank line between them.
fn join(blocks: &[String]) -> String {
    blocks
        .iter()
        .map(|b| b.trim_matches('\n'))
        .filter(|b| !b.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// A section under this many words is read with a neighbour: it is not worth a request of its own.
const SHORT: usize = 20;

static CHAPTER: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^(chapter|part|book|section|lecture|episode)\s+([0-9]+|[ivxlc]+|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)\b.{0,70}$",
    )
});

/// Sections as they come in. No text is left out: a short one joins the one before it under its
/// heading, and a short opening the one after it.
#[derive(Default)]
struct Sections {
    done: Vec<Section>,
    /// Short sections before the first long one, and the heading of the first of them.
    opening: String,
    opening_title: String,
}

impl Sections {
    fn push(&mut self, title: &str, body: &str) {
        let body = body.trim();
        if body.is_empty() {
            return;
        }
        let short = word_count(body) < SHORT;
        let headed = match title {
            "" => body.to_string(),
            title => format!("## {title}\n\n{body}"),
        };
        if let Some(last) = self.done.last_mut()
            && short
        {
            last.text.push_str(&format!("\n\n{headed}"));
        } else if short {
            if self.opening.is_empty() {
                self.opening_title = title.to_string();
                self.opening = body.to_string();
            } else {
                self.opening.push_str(&format!("\n\n{headed}"));
            }
        } else {
            let text = match std::mem::take(&mut self.opening) {
                opening if opening.is_empty() => body.to_string(),
                opening => match std::mem::take(&mut self.opening_title) {
                    first if first.is_empty() => format!("{opening}\n\n{body}"),
                    first => format!("## {first}\n\n{opening}\n\n{body}"),
                },
            };
            self.done.push(Section {
                title: if title.is_empty() { "Opening" } else { title }.to_string(),
                text,
            });
        }
    }

    fn finish(mut self) -> Vec<Section> {
        if !self.opening.is_empty() {
            let title = match self.opening_title.as_str() {
                "" => "Opening".to_string(),
                title => title.to_string(),
            };
            self.done.push(Section {
                title,
                text: self.opening,
            });
        }
        self.done
    }
}

/// How long the run of backticks is that opens or closes a fence here; 0 when none does.
fn fence_of(line: &str) -> usize {
    let ticks = line.trim_start().bytes().take_while(|b| *b == b'`').count();
    if ticks >= 3 { ticks } else { 0 }
}

/// Splits text at Markdown headings (levels 1 and 2) and "Chapter N" lines.
/// Text before the first heading becomes its own section.
pub fn split_sections(text: &str, fallback_title: &str) -> Vec<Section> {
    let mut sections = Sections::default();
    let mut title = String::new();
    let mut body = String::new();
    let mut fence = 0;
    for line in text.lines() {
        let t = line.trim();
        let ticks = fence_of(t);
        let inside = fence > 0;
        if ticks > 0 {
            if fence == 0 {
                fence = ticks;
            } else if ticks >= fence {
                fence = 0;
            }
        }
        let heading = if inside || ticks > 0 {
            None
        } else if let Some(h) = t.strip_prefix("# ").or_else(|| t.strip_prefix("## ")) {
            Some(h.trim().trim_end_matches('#').trim().to_string())
        } else if CHAPTER.is_match(t) {
            Some(t.to_string())
        } else {
            None
        };
        match heading {
            Some(h) if !h.is_empty() => {
                sections.push(&title, &body);
                title = h;
                body.clear();
            }
            _ => {
                body.push_str(line);
                body.push('\n');
            }
        }
    }
    sections.push(&title, &body);
    let mut sections = sections.finish();
    if sections.len() == 1 && sections[0].title == "Opening" {
        sections[0].title = fallback_title.to_string();
    }
    if sections.is_empty() && word_count(text) > 0 {
        sections.push(Section {
            title: fallback_title.to_string(),
            text: text.trim().to_string(),
        });
    }
    sections
}

/// Text as it was pasted or written: a chat answer copied without its marks gets them back.
pub fn from_text(title: &str, text: &str) -> SourceDoc {
    in_sections(title, &plain::to_markdown(text))
}

/// Text a reader has given its form already.
fn in_sections(title: &str, text: &str) -> SourceDoc {
    let title = match title.trim() {
        "" => "Untitled source",
        title => title,
    };
    SourceDoc {
        title: title.to_string(),
        author: None,
        kind: "text".into(),
        sections: split_sections(text, title),
        raw: text.to_string(),
        pictures: Vec::new(),
    }
}

/// A source whose sections the file itself tells.
fn from_sections(title: &str, kind: &str, parts: Vec<(String, String)>) -> SourceDoc {
    let raw = parts
        .iter()
        .map(|(title, text)| format!("# {title}\n\n{text}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    let mut sections = Sections::default();
    for (title, text) in &parts {
        sections.push(title, text);
    }
    SourceDoc {
        title: title.to_string(),
        author: None,
        kind: kind.into(),
        sections: sections.finish(),
        raw,
        pictures: Vec::new(),
    }
}

/// Every source a file holds: one, or the conversations of a chat export. Never empty.
pub fn read_file(path: &Path) -> Result<Vec<SourceDoc>> {
    let size = std::fs::metadata(path)?.len();
    if size > MAX_BYTES {
        return Err(AppError::invalid("This file is larger than 256 MB."));
    }
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().trim_end_matches(['.', ' ']).to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Source".into());
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let file = detect::File {
        stem: &stem,
        extension: &extension,
        path: Some(path),
    };
    let mut docs = detect::read(&file, std::fs::read(path)?)?;
    docs.retain(|d| d.sections.iter().any(|s| !s.text.trim().is_empty()));
    if docs.is_empty() {
        return Err(AppError::invalid("No text was found in this file."));
    }
    Ok(docs)
}

#[cfg(test)]
mod tests;
