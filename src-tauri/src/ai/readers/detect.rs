//! What a file is, told by its first bytes and then its name, and who reads it. A file is never
//! refused for its extension.

use super::pack::Pack;
use super::tables::Book;
use super::{
    Pictures, SourceDoc, data, from_sections, from_text, in_sections, office, pdf, re, tables,
    text, web, winrt,
};
use crate::error::{AppError, Result};
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

pub struct File<'a> {
    pub stem: &'a str,
    pub extension: &'a str,
    /// The file on disk; `None` inside an archive.
    pub path: Option<&'a Path>,
}

/// Read in an archive at most.
const ARCHIVE_FILES: usize = 2000;

/// Types whose lines and marks mean something: kept as they are, in a fenced block.
const VERBATIM: &[&str] = &[
    "rs",
    "py",
    "js",
    "mjs",
    "cjs",
    "ts",
    "tsx",
    "jsx",
    "java",
    "c",
    "h",
    "cpp",
    "hpp",
    "cc",
    "cs",
    "go",
    "rb",
    "php",
    "sh",
    "bash",
    "zsh",
    "ps1",
    "psm1",
    "bat",
    "cmd",
    "sql",
    "css",
    "scss",
    "less",
    "kt",
    "swift",
    "lua",
    "r",
    "pl",
    "scala",
    "dart",
    "vue",
    "svelte",
    "toml",
    "yaml",
    "yml",
    "ini",
    "cfg",
    "conf",
    "properties",
    "env",
    "log",
    "xml",
    "svg",
    "gradle",
    "cmake",
    "dockerfile",
    "makefile",
    "diff",
    "patch",
];

fn refused(what: &str) -> AppError {
    AppError::invalid(format!("This is {what}."))
}

/// What a file that holds no text is, so that the refusal can say so.
fn unreadable(bytes: &[u8]) -> &'static str {
    match bytes {
        [b'I', b'D', b'3', ..] | [0xff, 0xfb, ..] | [b'f', b'L', b'a', b'C', ..] => {
            "an audio recording. Engram cannot listen to it; add a transcript or subtitles instead"
        }
        [b'O', b'g', b'g', b'S', ..] => {
            "an audio or video recording. Add a transcript or subtitles instead"
        }
        [b'R', b'I', b'F', b'F', ..] | [_, _, _, _, b'f', b't', b'y', b'p', ..] => {
            "an audio or video file (or a picture type Windows alone shows). Add a transcript or subtitles instead"
        }
        [0x1a, 0x45, 0xdf, 0xa3, ..] => "a video. Add a transcript or subtitles instead",
        [b'M', b'Z', ..] | [0x7f, b'E', b'L', b'F', ..] => {
            "a program, which holds instructions for the computer and no readable text"
        }
        [b'7', b'z', 0xbc, 0xaf, ..] | [b'R', b'a', b'r', b'!', ..] | [0x1f, 0x8b, ..] => {
            "a kind of archive Engram cannot open. Unpack it and add the files, or use a zip file"
        }
        _ => "not a text file, and no format Engram knows. It may be encrypted or damaged",
    }
}

pub fn read(file: &File, bytes: Vec<u8>) -> Result<Vec<SourceDoc>> {
    let one = |doc: Result<SourceDoc>| doc.map(|d| vec![d]);
    // A PDF may have a few stray bytes before its mark; a text may mention the mark.
    let marked = |within: usize| {
        bytes[..bytes.len().min(within)]
            .windows(5)
            .any(|w| w == b"%PDF-")
    };
    if marked(5) || file.extension == "pdf" && marked(1024) {
        return one(pdf::read(bytes, file.stem));
    }
    match bytes.as_slice() {
        [b'P', b'K', 3, 4, ..] => return archive(file, bytes),
        [0xd0, 0xcf, 0x11, 0xe0, ..] => {
            return match file.extension {
                "xls" => one(tables::sheets(bytes, Book::Xls, file.stem)),
                _ => Err(refused(
                    "an old Office file (.doc, .ppt) or one locked with a password. Save it as .docx or .pptx without a password and add that",
                )),
            };
        }
        _ => {}
    }
    if bytes.starts_with(b"SQLite format 3\0") {
        return match file.path {
            Some(path) => one(tables::sqlite(path, file.stem)),
            None => Err(refused("a database inside an archive. Unpack it first")),
        };
    }
    if super::image_extension(&bytes).is_some_and(|e| e != "svg") {
        return one(picture(file.stem, bytes));
    }
    let Some(content) = text::decode(&bytes) else {
        return Err(refused(unreadable(&bytes)));
    };
    decoded(file, &content)
}

fn picture(stem: &str, bytes: Vec<u8>) -> Result<SourceDoc> {
    let words = winrt::ocr(&bytes).unwrap_or_default();
    let mut pictures = Pictures::default();
    let line = pictures.line(bytes, stem).unwrap_or_default();
    let text = format!("{line}\n\n{}", paragraphs(&words));
    Ok(SourceDoc {
        pictures: pictures.list,
        ..in_sections(stem, text.trim())
    })
}

/// Recognised lines with marks that would mean something to Markdown kept from doing so.
fn paragraphs(words: &str) -> String {
    words
        .lines()
        .map(|l| match l.starts_with(['#', '`']) {
            true => format!("\\{l}"),
            false => l.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn decoded(file: &File, content: &str) -> Result<Vec<SourceDoc>> {
    let one = |doc: SourceDoc| Ok(vec![doc]);
    let stem = file.stem;
    let head: String = content
        .trim_start()
        .chars()
        .take(200)
        .collect::<String>()
        .to_lowercase();
    let extension = file.extension;
    if content.starts_with("{\\rtf") {
        let mut pictures = Pictures::default();
        let words = text::rtf(content, &mut pictures);
        return one(SourceDoc {
            pictures: pictures.list,
            ..in_sections(stem, &words)
        });
    }
    let sniffed = !VERBATIM.contains(&extension)
        && !matches!(extension, "md" | "markdown" | "txt" | "csv" | "tsv");
    if matches!(extension, "json" | "jsonl" | "ndjson")
        || sniffed && (head.starts_with('{') || head.starts_with('['))
    {
        if let Some(docs) = data::json(content, stem) {
            return Ok(docs);
        }
        if matches!(extension, "json" | "jsonl" | "ndjson") {
            return one(in_sections(stem, &text::code("json", content)));
        }
    }
    if matches!(extension, "html" | "htm" | "xhtml")
        || sniffed && (head.starts_with("<!doctype html") || head.starts_with("<html"))
    {
        return one(web::html(content, file.path, stem)?);
    }
    if matches!(extension, "srt" | "vtt") || head.starts_with("webvtt") {
        let spoken = text::subtitles(content);
        return one(SourceDoc {
            kind: "transcript".into(),
            ..from_sections_whole(stem, spoken)
        });
    }
    if matches!(extension, "csv" | "tsv") {
        return one(in_sections(stem, &tables::csv(content, extension)));
    }
    if VERBATIM.contains(&extension) || head.starts_with("<?xml") || head.starts_with("#!") {
        return one(in_sections(stem, &text::code(extension, content)));
    }
    one(note(file, content))
}

/// One section, whatever its lines look like.
fn from_sections_whole(stem: &str, text: String) -> SourceDoc {
    let mut doc = from_sections(stem, "text", Vec::new());
    if !text.is_empty() {
        doc.sections = vec![super::Section {
            title: stem.to_string(),
            text: text.clone(),
        }];
    }
    doc.raw = text;
    doc
}

static EMBED: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r#"!\[\[([^\]|\n]+)(?:\|([^\]\n]*))?\]\]|!\[([^\]\n]*)\]\(<?([^)>\n]+?)>?(?:\s+"[^"\n]*")?\)"#,
    )
});

/// A text or Markdown note: its pictures taken along, its front matter kept at the end.
fn note(file: &File, content: &str) -> SourceDoc {
    let body = crate::markdown::body(content);
    let front = content[..content.len() - body.len()]
        .trim()
        .trim_matches('-')
        .trim();
    let mut pictures = Pictures::default();
    let mut code = false;
    let mut lines = Vec::new();
    for line in body.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
        }
        if code || !line.contains("![") {
            lines.push(line.to_string());
            continue;
        }
        let placed = EMBED.replace_all(line, |found: &regex::Captures| {
            let part = |i| found.get(i).map_or("", |m| m.as_str());
            let address = if part(1).is_empty() { part(4) } else { part(1) };
            let caption = if part(1).is_empty() { part(3) } else { part(2) };
            let md = format!("\u{1}{address}\u{2}{caption}\u{3}");
            let had = pictures.list.len();
            let shown = web::place(&md, &mut pictures, &mut |a| web::beside(file.path, a));
            // What cannot be had stays as it was written.
            if shown.starts_with("![[") || pictures.list.len() > had {
                format!("\n\n{shown}\n\n")
            } else {
                found[0].to_string()
            }
        });
        lines.push(placed.into_owned());
    }
    let mut body = lines.join("\n");
    if !front.is_empty() {
        body = format!("{body}\n\n## Front matter\n\n{}", text::code("yaml", front));
    }
    SourceDoc {
        pictures: pictures.list,
        ..from_text(file.stem, &body)
    }
}

/// A zip file: a document format, a chat export, or files to read one by one.
fn archive(file: &File, bytes: Vec<u8>) -> Result<Vec<SourceDoc>> {
    let mut pack = Pack::open(bytes.clone())?;
    let one = |doc: Result<SourceDoc>| doc.map(|d| vec![d]);
    if pack.has("META-INF/container.xml") {
        return one(web::epub(pack, file.stem));
    }
    if pack.has("word/document.xml") {
        return one(office::docx(pack, file.stem));
    }
    if pack.has("ppt/presentation.xml") {
        return one(office::pptx(pack, file.stem));
    }
    if pack.has("xl/workbook.xml") {
        return one(tables::sheets(bytes, Book::Xlsx, file.stem));
    }
    if pack.has("xl/workbook.bin") {
        return one(tables::sheets(bytes, Book::Xlsb, file.stem));
    }
    if let Some(kind) = pack.text("mimetype")
        && kind.starts_with("application/vnd.oasis.opendocument")
    {
        return match kind.contains("spreadsheet") {
            true => one(tables::sheets(bytes, Book::Ods, file.stem)),
            false => one(office::odf(pack, file.stem)),
        };
    }
    if file.path.is_none() {
        return Err(refused("an archive inside an archive. Unpack it first"));
    }
    // A chat export holds the same conversations several times over, with account details.
    if let Some(text) = pack.text("conversations.json")
        && let Some(chats) = data::json(&text, "conversations")
    {
        return Ok(chats);
    }
    let mut docs = Vec::new();
    let mut missed = Vec::new();
    for (i, name) in pack.names().into_iter().enumerate() {
        let path = Path::new(&name);
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned());
        let Some(stem) = stem.filter(|s| !s.starts_with('.') && !name.starts_with("__MACOSX"))
        else {
            continue;
        };
        if i >= ARCHIVE_FILES {
            missed.push(format!("- {name}: the archive holds too many files"));
            continue;
        }
        let extension = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let inner = File {
            stem: &stem,
            extension: &extension,
            path: None,
        };
        match pack.entry(&name).and_then(|bytes| read(&inner, bytes)) {
            Ok(found) => docs.extend(found),
            Err(error) => missed.push(format!("- {name}: {}", error.message)),
        }
    }
    if let Some(first) = docs.first_mut()
        && !missed.is_empty()
    {
        let list = format!("Not read from the archive:\n\n{}", missed.join("\n"));
        first.raw.push_str(&format!("\n\n{list}"));
        first.sections.push(super::Section {
            title: "Not read".into(),
            text: list,
        });
    }
    if docs.is_empty() {
        return Err(refused("an archive with no file Engram can read"));
    }
    Ok(docs)
}
