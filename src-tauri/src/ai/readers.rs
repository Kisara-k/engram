//! Source files to plain text and sections. No model involved.

use crate::ai::plain;
use crate::error::{AppError, Result};
use crate::library::page_mark;
use regex::Regex;
use serde::Serialize;
use std::io::Read;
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
    pub pictures: Vec<Picture>,
}

/// A picture of a source, as an image file the window can show.
#[derive(Debug, Clone)]
pub struct Picture {
    /// Unique in its source, with the extension of its type: `1.png`.
    pub name: String,
    pub bytes: Vec<u8>,
}

const MAX_BYTES: u64 = 80 * 1024 * 1024;
pub const SUPPORTED: &[&str] = &[
    "txt", "md", "markdown", "srt", "vtt", "html", "htm", "epub", "pdf",
];

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("valid pattern")
}

static TAG: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)<[^>]*>"));
static DROP: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?is)<(script|style|head|nav|svg)\b.*?</(script|style|head|nav|svg)>|<!--.*?-->")
});
static HEADING_OPEN: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<h([1-3])\b[^>]*>"));
static BLOCK_END: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)</(p|div|h[1-6]|li|tr|blockquote|section|article|title)>|<br\s*/?>"));
static ENTITY: LazyLock<Regex> = LazyLock::new(|| re(r"&(#x?[0-9a-fA-F]+|[a-zA-Z]+);"));
static CHAPTER: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^(chapter|part|book|section|lecture|episode)\s+([0-9]+|[ivxlc]+|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)\b.{0,70}$",
    )
});
static ATTR: LazyLock<Regex> = LazyLock::new(|| re(r#"([\w:-]+)\s*=\s*["']([^"']*)["']"#));

fn decode_entities(text: &str) -> String {
    ENTITY
        .replace_all(text, |caps: &regex::Captures| {
            let name = &caps[1];
            let decoded = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                "mdash" => Some('\u{2014}'),
                "ndash" => Some('\u{2013}'),
                "hellip" => Some('\u{2026}'),
                "rsquo" => Some('\u{2019}'),
                "lsquo" => Some('\u{2018}'),
                "ldquo" => Some('\u{201c}'),
                "rdquo" => Some('\u{201d}'),
                n if n.starts_with("#x") || n.starts_with("#X") => u32::from_str_radix(&n[2..], 16)
                    .ok()
                    .and_then(char::from_u32),
                n if n.starts_with('#') => n[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            decoded
                .map(String::from)
                .unwrap_or_else(|| caps[0].to_string())
        })
        .into_owned()
}

/// Collapses runs of spaces and blank lines.
fn tidy(text: &str) -> String {
    let mut out = String::new();
    let mut blank = 0;
    for line in text.lines() {
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            blank += 1;
            continue;
        }
        if !out.is_empty() {
            out.push_str(if blank > 0 { "\n\n" } else { "\n" });
        }
        blank = 0;
        out.push_str(&line);
    }
    out
}

/// HTML to readable text; h1 to h3 become Markdown headings so sections can be found.
pub fn html_to_text(html: &str) -> String {
    let text = DROP.replace_all(html, " ");
    let text = HEADING_OPEN.replace_all(&text, |caps: &regex::Captures| {
        format!("\n\n{} ", "#".repeat(caps[1].parse::<usize>().unwrap_or(1)))
    });
    let text = BLOCK_END.replace_all(&text, "\n\n");
    let text = TAG.replace_all(&text, "");
    // A heading whose text wrapped onto the next line keeps one line.
    tidy(&decode_entities(&text))
}

fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

/// A section under this many words is read with a neighbour: it is not worth a request of its own.
const SHORT: usize = 20;

/// Splits text at Markdown headings (levels 1 and 2) and "Chapter N" lines.
/// Text before the first heading becomes its own section. No text is left out: a short section
/// joins the one before it under its heading, and a short opening the one after it.
pub fn split_sections(text: &str, fallback_title: &str) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    let mut title = String::new();
    let mut body = String::new();
    // A short opening waits for the section after it.
    let mut opening = String::new();
    let mut flush = |title: &str, body: &str, sections: &mut Vec<Section>| {
        let body = body.trim();
        if body.is_empty() {
            return;
        }
        let short = word_count(body) < SHORT;
        if let Some(last) = sections.last_mut()
            && short
        {
            last.text.push_str(&format!("\n\n## {title}\n\n{body}"));
        } else if short && title.is_empty() {
            opening = body.to_string();
        } else {
            let text = if opening.is_empty() {
                body.to_string()
            } else {
                format!("{}\n\n{body}", std::mem::take(&mut opening))
            };
            sections.push(Section {
                title: if title.is_empty() {
                    "Opening".to_string()
                } else {
                    title.to_string()
                },
                text,
            });
        }
    };
    let mut in_fence = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            in_fence = !in_fence;
        }
        let heading = if in_fence {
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
                flush(&title, &body, &mut sections);
                title = h;
                body.clear();
            }
            _ => {
                body.push_str(line);
                body.push('\n');
            }
        }
    }
    flush(&title, &body, &mut sections);
    drop(flush);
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

/// Subtitle files to prose: cue numbers, timings and markup removed, repeated lines merged.
pub fn subtitles_to_text(raw: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in raw.lines() {
        let t = TAG.replace_all(line.trim(), "").trim().to_string();
        if t.is_empty()
            || t.contains("-->")
            || t.chars().all(|c| c.is_ascii_digit())
            || t.starts_with("WEBVTT")
            || t.starts_with("NOTE")
            || t.starts_with("Kind:")
            || t.starts_with("Language:")
        {
            continue;
        }
        if lines.last() != Some(&t) {
            lines.push(t);
        }
    }
    let joined = decode_entities(&lines.join(" "));
    // Paragraph breaks about every 700 characters, at a sentence end when there is one.
    let mut out = String::new();
    let mut run = 0;
    for word in joined.split_whitespace() {
        out.push_str(word);
        run += word.len() + 1;
        if run > 700 && word.ends_with(['.', '?', '!']) || run > 1100 {
            out.push_str("\n\n");
            run = 0;
        } else {
            out.push(' ');
        }
    }
    out.trim().to_string()
}

fn attrs(tag: &str) -> Vec<(String, String)> {
    ATTR.captures_iter(tag)
        .map(|c| (c[1].to_lowercase(), c[2].to_string()))
        .collect()
}

fn attr(tag: &str, name: &str) -> Option<String> {
    attrs(tag)
        .into_iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v)
}

fn tag_text(xml: &str, tag: &str) -> Option<String> {
    let pattern = re(&format!(r"(?is)<{tag}\b[^>]*>(.*?)</{tag}>"));
    pattern
        .captures(xml)
        .map(|c| tidy(&decode_entities(&TAG.replace_all(&c[1], ""))))
        .filter(|s| !s.is_empty())
}

fn read_epub(path: &Path) -> Result<SourceDoc> {
    let bad = |what: &str| AppError::invalid(format!("This EPUB could not be read: {what}."));
    let file = std::fs::File::open(path)?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| bad("it is not a valid archive"))?;
    let mut entry = |name: &str| -> Option<String> {
        let mut file = zip.by_name(name).ok()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    };
    let container = entry("META-INF/container.xml").ok_or_else(|| bad("no container"))?;
    let rootfile = re(r"(?i)<rootfile\b[^>]*>")
        .find(&container)
        .and_then(|m| attr(m.as_str(), "full-path"))
        .ok_or_else(|| bad("no package file"))?;
    let opf = entry(&rootfile).ok_or_else(|| bad("the package file is missing"))?;
    let base = rootfile.rfind('/').map(|i| &rootfile[..=i]).unwrap_or("");

    let mut manifest: Vec<(String, String)> = Vec::new();
    for item in re(r"(?is)<item\b[^>]*>").find_iter(&opf) {
        if let (Some(id), Some(href)) = (attr(item.as_str(), "id"), attr(item.as_str(), "href")) {
            manifest.push((id, href));
        }
    }
    let mut sections = Vec::new();
    for itemref in re(r"(?is)<itemref\b[^>]*>").find_iter(&opf) {
        let Some(idref) = attr(itemref.as_str(), "idref") else {
            continue;
        };
        let Some((_, href)) = manifest.iter().find(|(id, _)| *id == idref) else {
            continue;
        };
        let href = href.split('#').next().unwrap_or(href).replace("%20", " ");
        let Some(html) = entry(&format!("{base}{href}")) else {
            continue;
        };
        let text = html_to_text(&html);
        if word_count(&text) < 60 {
            continue;
        }
        let heading = text
            .lines()
            .find_map(|l| {
                l.trim()
                    .strip_prefix('#')
                    .map(|h| h.trim_start_matches('#').trim().to_string())
            })
            .filter(|h| !h.is_empty());
        let title = heading
            .or_else(|| tag_text(&html, "title"))
            .unwrap_or_else(|| format!("Section {}", sections.len() + 1));
        let body: String = text
            .lines()
            .filter(|l| !l.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        sections.push(Section {
            title: title.chars().take(100).collect(),
            text: tidy(&body),
        });
    }
    if sections.is_empty() {
        return Err(bad("it contains no readable text"));
    }
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    Ok(SourceDoc {
        title: tag_text(&opf, "dc:title").unwrap_or(stem),
        author: tag_text(&opf, "dc:creator"),
        kind: "book".into(),
        raw: sections
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join("\n\n"),
        sections,
        pictures: Vec::new(),
    })
}

fn read_pdf(path: &Path) -> Result<String> {
    let path = path.to_path_buf();
    let pages = std::panic::catch_unwind(move || pdf_extract::extract_text_by_pages(&path))
        .map_err(|_| AppError::invalid("This PDF could not be read."))?
        .map_err(|e| AppError::invalid(format!("This PDF could not be read: {e}")))?;
    if pages.iter().map(|page| word_count(page)).sum::<usize>() < 20 {
        return Err(AppError::invalid(
            "This PDF has no text layer (it may be scanned). Convert it to text first.",
        ));
    }
    Ok(pages_to_text(&pages))
}

/// The pages of a PDF as paragraphs, each page after its mark. Lines broken by the page layout
/// are joined; a blank line keeps a paragraph break.
fn pages_to_text(pages: &[String]) -> String {
    let mut out = String::new();
    for (i, page) in pages.iter().enumerate() {
        if page.trim().is_empty() {
            continue;
        }
        out.push_str(&page_mark(u32::try_from(i + 1).unwrap_or(u32::MAX)));
        out.push_str("\n\n");
        for para in page.replace('\u{c}', "\n\n").split("\n\n") {
            let lines: Vec<&str> = para
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            if lines.is_empty() {
                continue;
            }
            out.push_str(&lines.join(" "));
            out.push_str("\n\n");
        }
    }
    out
}

/// Text as it was pasted or written: a chat answer copied without its marks gets them back.
pub fn from_text(title: &str, text: &str) -> SourceDoc {
    in_sections(title, &plain::to_markdown(text))
}

/// Text a reader has given its form already.
fn in_sections(title: &str, text: &str) -> SourceDoc {
    let title = if title.trim().is_empty() {
        "Untitled source"
    } else {
        title.trim()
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

/// Every source a file holds: one, or the conversations of a chat export. Never empty.
pub fn read_file(path: &Path) -> Result<Vec<SourceDoc>> {
    Ok(vec![read_one(path)?])
}

fn read_one(path: &Path) -> Result<SourceDoc> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !SUPPORTED.contains(&ext.as_str()) {
        return Err(AppError::invalid(format!(
            "Files of type .{ext} are not supported. Supported: {}.",
            SUPPORTED.join(", ")
        )));
    }
    let size = std::fs::metadata(path)?.len();
    if size > MAX_BYTES {
        return Err(AppError::invalid("This file is larger than 80 MB."));
    }
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().trim_end_matches(['.', ' ']).to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Source".into());
    let read_text =
        || -> Result<String> { Ok(String::from_utf8_lossy(&std::fs::read(path)?).into_owned()) };
    let doc = match ext.as_str() {
        "epub" => read_epub(path)?,
        "pdf" => SourceDoc {
            kind: "book".into(),
            ..in_sections(&stem, &read_pdf(path)?)
        },
        "srt" | "vtt" => {
            let spoken = subtitles_to_text(&read_text()?);
            SourceDoc {
                title: stem.clone(),
                author: None,
                kind: "transcript".into(),
                sections: vec![Section {
                    title: stem.clone(),
                    text: spoken.clone(),
                }],
                raw: spoken,
                pictures: Vec::new(),
            }
        }
        "html" | "htm" => {
            let html = read_text()?;
            let title = tag_text(&html, "title").unwrap_or_else(|| stem.clone());
            SourceDoc {
                kind: "article".into(),
                ..in_sections(&title, &html_to_text(&html))
            }
        }
        _ => {
            let raw = read_text()?;
            from_text(&stem, crate::markdown::body(&raw))
        }
    };
    if doc.sections.iter().all(|s| s.text.trim().is_empty()) {
        return Err(AppError::invalid("No text was found in this file."));
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const PARA: &str = "Attention is a finite resource and every switch between tasks leaves a residue that lowers the quality of the next stretch of work for some minutes afterwards.";

    #[test]
    fn reader_text_splits_on_headings_and_chapters() {
        let text = format!(
            "Intro words only.\n\n# One\n{PARA}\n\n```\n# not a heading\n```\n\nChapter 2: The Second\n{PARA}\n\n## Tiny\nshort\n"
        );
        let doc = from_text("Book", &text);
        let titles: Vec<&str> = doc.sections.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, vec!["One", "Chapter 2: The Second"]);
        assert!(doc.sections[0].text.starts_with("Intro words only.\n\n"));
        assert!(doc.sections[1].text.ends_with("## Tiny\n\nshort"));
        assert!(doc.sections[0].text.contains("# not a heading"));
        let single = from_text("Plain", PARA);
        assert_eq!(single.sections.len(), 1);
        assert_eq!(single.sections[0].title, "Plain");
        assert_eq!(from_text("", "tiny").sections[0].title, "Untitled source");
    }

    #[test]
    fn reader_pdf_pages_are_marked_and_their_lines_joined() {
        let pages = [
            "A line\nbroken in two.\n\nChapter 1".to_string(),
            " ".to_string(),
            "Next.".to_string(),
        ];
        assert_eq!(
            pages_to_text(&pages),
            "%%p. 1%%\n\nA line broken in two.\n\nChapter 1\n\n%%p. 3%%\n\nNext.\n\n"
        );
    }

    #[test]
    fn reader_subtitles_drop_timing_and_repeats() {
        let srt = "1\n00:00:01,000 --> 00:00:03,000\n<i>Hello there</i>\n\n2\n00:00:03,000 --> 00:00:05,000\nHello there\n\n3\n00:00:05,000 --> 00:00:07,000\ngeneral &amp; friends.\n";
        assert_eq!(subtitles_to_text(srt), "Hello there general & friends.");
        let vtt = "WEBVTT\nKind: captions\nLanguage: en\n\n00:01.000 --> 00:02.000 align:start\nFirst <c>line</c>\n";
        assert_eq!(subtitles_to_text(vtt), "First line");
    }

    #[test]
    fn reader_html_keeps_text_and_headings() {
        let html = "<html><head><title>T</title><style>p{}</style></head><body><script>x()</script><h1 class=\"a\">Big &amp; Bold</h1><p>First&nbsp;para<br>line two</p><ul><li>item</li></ul><!-- c --></body></html>";
        assert_eq!(
            html_to_text(html),
            "# Big & Bold\n\nFirst para\n\nline two\n\nitem"
        );
    }

    #[test]
    fn reader_epub_follows_the_spine() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("book.epub");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        let chapter = |title: &str| {
            format!(
                "<html><head><title>x</title></head><body><h1>{title}</h1><p>{}</p></body></html>",
                [PARA; 4].join(" ")
            )
        };
        let files = [
            ("META-INF/container.xml", "<container><rootfiles><rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>".to_string()),
            ("OEBPS/content.opf", "<package><metadata><dc:title>The Test Book</dc:title><dc:creator opf:role=\"aut\">A. Writer</dc:creator></metadata><manifest><item href=\"ch2.xhtml\" id=\"c2\"/><item id=\"c1\" href=\"ch1.xhtml\"/><item id=\"cover\" href=\"cover.xhtml\"/></manifest><spine><itemref idref=\"cover\"/><itemref idref=\"c1\"/><itemref idref=\"c2\"/></spine></package>".to_string()),
            ("OEBPS/cover.xhtml", "<html><body><p>Cover</p></body></html>".to_string()),
            ("OEBPS/ch1.xhtml", chapter("First Things")),
            ("OEBPS/ch2.xhtml", chapter("Second Things")),
        ];
        for (name, content) in files {
            zip.start_file(name, opts).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let doc = read_one(&path).unwrap();
        assert_eq!(doc.title, "The Test Book");
        assert_eq!(doc.author.as_deref(), Some("A. Writer"));
        assert_eq!(
            doc.sections
                .iter()
                .map(|s| s.title.as_str())
                .collect::<Vec<_>>(),
            vec!["First Things", "Second Things"]
        );
        assert!(doc.sections[0].text.starts_with("Attention is"));
    }

    #[test]
    fn reader_rejects_unknown_types() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.docx");
        std::fs::write(&path, "x").unwrap();
        assert_eq!(read_file(&path).unwrap_err().kind, "invalid");
        let md = dir.path().join("n.md");
        std::fs::write(&md, format!("---\ntitle: x\n---\n{PARA}")).unwrap();
        let doc = read_one(&md).unwrap();
        assert!(doc.sections[0].text.starts_with("Attention"));
    }
}
