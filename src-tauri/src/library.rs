//! A source's text as the library keeps it: numbered paragraphs, the reading copy written from them
//! and the one function that finds a quote among them. Pure; no I/O.
//!
//! The numbers a model sees are the block ids of the reading copy (`^p12`), so a quote it names by
//! number and words is found the same way while reviewing and while saving.

use crate::index::NoteRec;
use crate::markdown::PropValue;
use regex::Regex;
use sha2::{Digest, Sha256};
use std::sync::{LazyLock, OnceLock};
use unicode_normalization::UnicodeNormalization;

/// Where the reading copies are.
pub const FOLDER: &str = "Library";
/// Where the pictures of the reading copies are. Nothing in it is a note.
pub const PICTURES: &str = "Library/pictures";

/// Which section of a long source a reading copy holds, from 1; `None` for the whole source.
pub fn part_of(copy: &NoteRec) -> Option<usize> {
    match copy.prop("part")? {
        PropValue::Number(n) => Some(*n as usize),
        PropValue::Text(n) => n.parse().ok(),
        _ => None,
    }
}

/// A paragraph longer than this is cut at sentence ends, so that a passage stays readable.
const BLOCK_CHARS: usize = 1_200;
/// A quote shorter than this says too little to be found.
const QUOTE_CHARS: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// The `12` of `^p12`, from 1 through the whole source.
    pub n: u32,
    /// The source's section the block is in, from 0.
    pub section: usize,
    pub text: String,
    /// A list, table, quote or code block: its id stands on a line of its own after it.
    pub own_line: bool,
    /// The page of a PDF the block starts on.
    pub page: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Heading(String),
    Page(u32),
    Block(Block),
}

/// A source's text cut into headings and numbered blocks.
#[derive(Debug, Clone, Default)]
pub struct Layout {
    parts: Vec<Part>,
    /// Number, section and normalised words of every block, made for the first quote looked up.
    plain: OnceLock<Vec<(u32, usize, String)>>,
}

/// The page mark a PDF reader writes before the text of a page.
pub fn page_mark(page: u32) -> String {
    format!("%%p. {page}%%")
}

pub(crate) fn page_of(line: &str) -> Option<u32> {
    line.trim()
        .strip_prefix("%%p. ")?
        .strip_suffix("%%")?
        .parse()
        .ok()
}

fn is_list_line(t: &str) -> bool {
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    t.starts_with("- ")
        || t.starts_with("* ")
        || t.starts_with("+ ")
        || (digits > 0 && (t[digits..].starts_with(". ") || t[digits..].starts_with(") ")))
}

/// Which kind of block a line belongs to: lines of one kind stay together.
fn group_of(line: &str) -> u8 {
    let t = line.trim_start();
    if t.starts_with("![[") {
        4
    } else if t.starts_with('|') {
        1
    } else if t.starts_with('>') {
        2
    } else if is_list_line(t) {
        3
    } else {
        0
    }
}

/// A line without a block id of its own, which would answer to the same links as ours.
fn without_block_id(line: &str) -> &str {
    let line = line.trim_end();
    match line.rfind('^') {
        Some(at)
            if (at == 0 || line[..at].ends_with(char::is_whitespace))
                && at + 1 < line.len()
                && line[at + 1..]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-') =>
        {
            line[..at].trim_end()
        }
        _ => line,
    }
}

fn pieces(text: &str) -> Vec<String> {
    if text.len() <= BLOCK_CHARS {
        return vec![text.to_string()];
    }
    let mut out = Vec::new();
    let mut current = String::new();
    for sentence in text.split_inclusive(". ") {
        if !current.is_empty() && current.len() + sentence.len() > BLOCK_CHARS {
            out.push(current.trim().to_string());
            current.clear();
        }
        current.push_str(sentence);
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out
}

struct Builder {
    parts: Vec<Part>,
    lines: Vec<String>,
    group: u8,
    n: u32,
    section: usize,
    page: Option<u32>,
}

impl Builder {
    fn push(&mut self, text: String, own_line: bool) {
        self.n += 1;
        self.parts.push(Part::Block(Block {
            n: self.n,
            section: self.section,
            text,
            own_line,
            page: self.page,
        }));
    }

    fn flush(&mut self) {
        let text = self.lines.join("\n");
        self.lines.clear();
        if text.trim().is_empty() {
            return;
        }
        if self.group == 0 {
            for piece in pieces(text.trim()) {
                self.push(piece, false);
            }
        } else {
            self.push(text, true);
        }
    }
}

impl Layout {
    /// Lays out a source given as `(section title, text)`.
    pub fn new(sections: &[(String, String)]) -> Layout {
        let mut b = Builder {
            parts: Vec::new(),
            lines: Vec::new(),
            group: 0,
            n: 0,
            section: 0,
            page: None,
        };
        for (i, (title, text)) in sections.iter().enumerate() {
            b.section = i;
            b.parts.push(Part::Heading(format!(
                "## {}",
                title.split_whitespace().collect::<Vec<_>>().join(" ")
            )));
            let mut lines = text.lines();
            while let Some(line) = lines.next() {
                let t = line.trim_start();
                if let Some(page) = page_of(line) {
                    b.flush();
                    b.page = Some(page);
                    b.parts.push(Part::Page(page));
                } else if t.is_empty() {
                    b.flush();
                } else if t.starts_with("```") || t.starts_with("~~~") {
                    b.flush();
                    let fence = &t[..3];
                    let mut code = vec![line.to_string()];
                    let mut closed = false;
                    for inner in lines.by_ref() {
                        code.push(inner.to_string());
                        if inner.trim_start().starts_with(fence) {
                            closed = true;
                            break;
                        }
                    }
                    if !closed {
                        code.push(fence.to_string());
                    }
                    b.push(code.join("\n"), true);
                } else if t.starts_with('#') && t.trim_start_matches('#').starts_with(' ') {
                    b.flush();
                    let words = t.trim_start_matches('#').trim();
                    let level = (t.len() - t.trim_start_matches('#').len()).clamp(3, 6);
                    b.parts
                        .push(Part::Heading(format!("{} {words}", "#".repeat(level))));
                } else {
                    let line = without_block_id(line);
                    if line.trim().is_empty() {
                        continue;
                    }
                    // An indented line carries a list item on.
                    let group = if b.group == 3 && !b.lines.is_empty() && line.starts_with(' ') {
                        3
                    } else {
                        group_of(line)
                    };
                    if group != b.group {
                        b.flush();
                        b.group = group;
                    }
                    b.lines.push(line.to_string());
                }
            }
            b.flush();
            b.group = 0;
        }
        Layout {
            parts: b.parts,
            plain: OnceLock::new(),
        }
    }

    /// Reads the body of a reading copy back: its sections as `(title, text)`, the text with its
    /// block ids, and the layout with the numbers those ids give.
    pub fn of_copy(body: &str) -> (Vec<(String, String)>, Layout) {
        let mut sections: Vec<(String, String)> = Vec::new();
        let mut parts = Vec::new();
        let mut lines: Vec<&str> = Vec::new();
        let mut page = None;
        for line in body.lines() {
            // Between blocks: every block ends in its id, so nothing inside one is read as a mark.
            let between = lines.iter().all(|l| l.trim().is_empty());
            if between && let Some(title) = line.strip_prefix("## ") {
                sections.push((title.trim().to_string(), String::new()));
                parts.push(Part::Heading(line.to_string()));
                lines.clear();
                continue;
            }
            let Some((_, text)) = sections.last_mut() else {
                continue;
            };
            text.push_str(line);
            text.push('\n');
            if between && let Some(at) = page_of(line) {
                page = Some(at);
                parts.push(Part::Page(at));
                continue;
            }
            if between && line.starts_with("###") {
                parts.push(Part::Heading(line.to_string()));
                continue;
            }
            let id = line.rsplit_once("^p").and_then(|(before, n)| {
                let own_line = before.is_empty();
                (own_line || before.ends_with(' ')).then_some(())?;
                Some((before, n.trim_end().parse::<u32>().ok()?, own_line))
            });
            let Some((before, n, own_line)) = id else {
                lines.push(line);
                continue;
            };
            lines.push(before);
            let text = lines.join("\n").trim_matches('\n').trim_end().to_string();
            lines.clear();
            parts.push(Part::Block(Block {
                n,
                section: sections.len() - 1,
                text,
                own_line,
                page,
            }));
        }
        let plain = OnceLock::new();
        (sections, Layout { parts, plain })
    }

    fn plain(&self) -> &[(u32, usize, String)] {
        self.plain.get_or_init(|| {
            self.blocks()
                .map(|b| (b.n, b.section, normalise(&b.text)))
                .collect()
        })
    }

    /// Whether these words stand anywhere in the source, be it in several places.
    pub fn says(&self, quote: &str) -> bool {
        let Some(wanted) = Wanted::of(quote) else {
            return false;
        };
        let plain = self.plain();
        plain.iter().any(|(_, _, text)| wanted.is_in(text))
            || plain
                .windows(2)
                .any(|pair| wanted.is_in(&format!("{} {}", pair[0].2, pair[1].2)))
    }

    /// Whether these words stand in a section, be it in several places.
    pub fn says_in(&self, section: usize, quote: &str) -> bool {
        Wanted::of(quote).is_some_and(|wanted| {
            let plain = self.plain();
            let inside = |of: usize| of == section;
            plain
                .iter()
                .any(|(_, of, text)| inside(*of) && wanted.is_in(text))
        })
    }

    /// The blocks that hold these words set in quotation marks or in a quoted block.
    pub fn quotes(&self, words: &str) -> bool {
        let Some(wanted) = Wanted::of(words) else {
            return false;
        };
        let start: String = wanted.0[0].chars().take(QUOTE_CHARS).collect();
        self.blocks()
            .zip(self.plain())
            .any(|(block, (_, _, text))| {
                wanted.is_in(text)
                    && (text.contains('"')
                        || text.contains(&format!("'{start}"))
                        || block.text.trim_start().starts_with('>'))
            })
    }

    pub fn blocks(&self) -> impl Iterator<Item = &Block> {
        self.parts.iter().filter_map(|p| match p {
            Part::Block(block) => Some(block),
            _ => None,
        })
    }

    pub fn block(&self, n: u32) -> Option<&Block> {
        self.blocks().find(|b| b.n == n)
    }

    /// A section as the model reads it: every paragraph with its number.
    pub fn numbered(&self, section: usize) -> String {
        let mut inside = None;
        let mut out: Vec<String> = Vec::new();
        let mut headings = 0;
        for part in &self.parts {
            match part {
                Part::Heading(text) if text.starts_with("## ") => {
                    inside = Some(headings);
                    headings += 1;
                }
                Part::Heading(text) if inside == Some(section) => out.push(text.clone()),
                Part::Block(b) if b.section == section => out.push(format!("[{}] {}", b.n, b.text)),
                _ => {}
            }
        }
        out.join("\n\n")
    }

    /// The body of a reading copy of these sections: headings as the source has them, one block
    /// each. A block has the same number whatever else is in the copy.
    pub fn body(&self, holds: impl Fn(usize) -> bool) -> String {
        let mut out: Vec<String> = Vec::new();
        let mut section = None;
        for part in &self.parts {
            if matches!(part, Part::Heading(text) if text.starts_with("## ")) {
                section = Some(section.map_or(0, |s: usize| s + 1));
            }
            if !section.is_some_and(&holds) {
                continue;
            }
            out.push(match part {
                Part::Heading(text) => text.clone(),
                Part::Page(page) => page_mark(*page),
                Part::Block(b) if b.own_line => format!("{}\n\n^p{}", b.text, b.n),
                Part::Block(b) => format!("{} ^p{}", b.text, b.n),
            });
        }
        let mut text = out.join("\n\n");
        text.push('\n');
        text
    }

    /// The block of a section that holds these words: the claimed one, or else the only one. A
    /// quote may run on into the next block and then names the first. `None` when the words are
    /// nowhere, or in several places and not in the claimed one: a passage is never guessed.
    pub fn find_quote(&self, section: usize, claimed: Option<u32>, quote: &str) -> Option<u32> {
        let wanted = Wanted::of(quote)?;
        let blocks: Vec<(u32, &str)> = self
            .plain()
            .iter()
            .filter(|(_, of, _)| *of == section)
            .map(|(n, _, text)| (*n, text.as_str()))
            .collect();
        let pick = |found: Vec<u32>| -> Option<Option<u32>> {
            match found.as_slice() {
                [] => None,
                _ if claimed.is_some_and(|c| found.contains(&c)) => Some(claimed),
                [one] => Some(Some(*one)),
                _ => Some(None),
            }
        };
        let within = blocks
            .iter()
            .filter(|(_, text)| wanted.is_in(text))
            .map(|(n, _)| *n)
            .collect();
        if let Some(found) = pick(within) {
            return found;
        }
        let spanning = blocks
            .windows(2)
            .filter(|pair| wanted.is_in(&format!("{} {}", pair[0].1, pair[1].1)))
            .map(|pair| pair[0].0)
            .collect();
        pick(spanning).flatten()
    }
}

/// The words of a quote as they are looked for: the pieces between its ellipses, in their order.
struct Wanted(Vec<String>);

impl Wanted {
    fn of(quote: &str) -> Option<Wanted> {
        let quote = normalise(quote).replace("[...]", "...");
        let pieces: Vec<String> = quote
            .split("...")
            .map(|piece| {
                piece
                    .trim_matches(['"', '\'', ' '])
                    .trim_end_matches(['.', ',', ';', ':', ' '])
                    .to_string()
            })
            .filter(|piece| !piece.is_empty())
            .collect();
        let short = |piece: &String| piece.chars().count() < QUOTE_CHARS;
        (!pieces.is_empty() && !pieces.iter().any(short)).then_some(Wanted(pieces))
    }

    fn is_in(&self, text: &str) -> bool {
        let mut rest = text;
        self.0.iter().all(|piece| match rest.find(piece) {
            Some(at) => {
                rest = &rest[at + piece.len()..];
                true
            }
            None => false,
        })
    }
}

static LINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]|\[([^\]]*)\]\([^)]*\)").expect("valid pattern")
});
/// A word cut at a line's end, also when the lines were joined with a space since.
static HYPHEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\p{Alphabetic})[-\u{ad}]\s+(\p{Lowercase})").expect("valid pattern")
});

/// What two writings of the same words share: one Unicode form, plain quotes and dashes, no
/// Markdown marks, single spaces.
pub fn normalise(text: &str) -> String {
    let text: String = text
        .nfkc()
        .filter(|c| *c != '\u{ad}')
        .map(|c| match c {
            '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{2032}' => '\'',
            '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{ab}' | '\u{bb}' => '"',
            '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
            c => c,
        })
        .collect();
    let text = LINK.replace_all(&text, "$1$2");
    let lines: Vec<&str> = text
        .lines()
        .map(|l| {
            let l = l.trim_start().trim_start_matches(['>', '#']).trim_start();
            ["- ", "* ", "+ "]
                .iter()
                .find_map(|marker| l.strip_prefix(marker))
                .unwrap_or(l)
        })
        .collect();
    let text = lines.join("\n").replace(['*', '_', '`', '~', '='], "");
    let text = HYPHEN.replace_all(&text, "$1$2");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The fingerprint a reading copy carries of its own body.
pub fn hash(body: &str) -> String {
    hex(&Sha256::digest(body.replace("\r\n", "\n").as_bytes()))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sections(texts: &[&str]) -> Vec<(String, String)> {
        texts
            .iter()
            .enumerate()
            .map(|(i, t)| (format!("Part {}", i + 1), t.to_string()))
            .collect()
    }

    #[test]
    fn library_blocks_end_in_ids_by_their_type() {
        let layout = Layout::new(&sections(&[
            "First line\nsame paragraph. ^old\n\n- one\n- two\n  more\nAfter the list.\n\n```\ncode\n\nmore code\n```\n\n| a |\n| - |",
            "%%p. 4%%\n\n### Inner\n\nLast.",
        ]));
        assert_eq!(
            layout.body(|_| true),
            "## Part 1\n\nFirst line\nsame paragraph. ^p1\n\n- one\n- two\n  more\n\n^p2\n\n\
             After the list. ^p3\n\n```\ncode\n\nmore code\n```\n\n^p4\n\n| a |\n| - |\n\n^p5\n\n\
             ## Part 2\n\n%%p. 4%%\n\n### Inner\n\nLast. ^p6\n"
        );
        assert_eq!(layout.numbered(1), "### Inner\n\n[6] Last.");
        assert_eq!(layout.block(6).unwrap().page, Some(4));
        assert_eq!(layout.block(3).unwrap().page, None);
        assert_eq!(layout.blocks().count(), 6);
    }

    #[test]
    fn library_a_quote_is_found_exactly_or_normalised_and_never_guessed() {
        let layout = Layout::new(&sections(&[
            "Testing yourself beats rereading \u{2013} by a wide margin.\n\n\
             Sleep *keeps* what was \u{201c}studied\u{201d} and the exam-\nple holds.\n\n\
             It is said twice in this text.\n\nIt is said twice in this text.\n\n\
             The sentence starts here and",
            "Testing yourself beats rereading again.",
        ]));
        let find = |claimed, quote| layout.find_quote(0, claimed, quote);
        assert_eq!(
            find(None, "Testing yourself beats rereading - by a wide margin."),
            Some(1)
        );
        assert_eq!(
            find(Some(1), "\"testing yourself beats rereading\""),
            None,
            "case counts"
        );
        assert_eq!(
            find(
                Some(9),
                "Sleep keeps what was \"studied\" and the example holds"
            ),
            Some(2)
        );
        assert_eq!(find(None, "It is said twice in this text."), None);
        assert_eq!(find(Some(4), "It is said twice in this text."), Some(4));
        assert_eq!(
            find(Some(1), "Practice spread over days is remembered."),
            None
        );
        assert_eq!(find(None, "too short"), None);
        // Another section's text is not looked at.
        assert_eq!(find(None, "beats rereading again"), None);
        // Running on into the next block names the first.
        assert_eq!(
            Layout::new(&sections(&[
                "One sentence that runs\n\nover into the next block."
            ]))
            .find_quote(0, None, "sentence that runs over into the next"),
            Some(1)
        );
    }

    #[test]
    fn library_a_shortened_quote_is_found_and_a_copy_is_read_back_as_it_was_numbered() {
        let given = sections(&[
            "Sleep keeps what was studied, as many trials show, for weeks.\n\n\
             He called it \u{201c}the friend of memory\u{201d} once.",
            "%%p. 4%%\n\n### Inner\n\n- one\n- two\n\n```\n## not a heading\n\ncode\n```\n\nSleep keeps what was studied.",
        ]);
        let layout = Layout::new(&given);
        let short = "Sleep keeps what was studied, \u{2026} trials show, for weeks.";
        assert_eq!(layout.find_quote(0, Some(2), short), Some(1));
        assert_eq!(
            layout.find_quote(0, None, "trials show, for weeks ... Sleep keeps what"),
            None,
            "the order counts"
        );
        assert!(layout.says("Sleep keeps what was studied"));
        assert!(!layout.says("Sleep loses what was studied"));
        assert!(layout.quotes("the friend of memory"));
        assert!(!layout.quotes("as many trials show"));

        let (read, copy) = Layout::of_copy(&layout.body(|_| true));
        assert_eq!(copy.parts, layout.parts);
        assert_eq!(read[1].0, "Part 2");
        // One section kept alone keeps its numbers.
        let (read, copy) = Layout::of_copy(&layout.body(|s| s == 1));
        assert_eq!(read.len(), 1);
        assert_eq!(copy.numbered(0), layout.numbered(1));
    }

    #[test]
    fn library_a_long_paragraph_is_cut_at_sentences_and_the_hash_ignores_line_endings() {
        let long = "A sentence of some length here. ".repeat(300);
        let layout = Layout::new(&sections(&[&long]));
        assert!(layout.blocks().count() > 1);
        assert!(layout.blocks().all(|b| b.text.len() <= BLOCK_CHARS + 40));
        assert_eq!(hash("a\nb"), hash("a\r\nb"));
        assert_eq!(hash("a").len(), 64);
    }
}
