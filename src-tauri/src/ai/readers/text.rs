//! Plain text in any encoding, subtitles and RTF.

use super::{Pictures, fenced, image_extension, join, re};
use encoding_rs::{Encoding, UTF_16BE, UTF_16LE, WINDOWS_1252};
use regex::Regex;
use std::sync::LazyLock;

/// The text of a file, or `None` for one that is not text.
pub fn decode(bytes: &[u8]) -> Option<String> {
    if let Some((encoding, _)) = Encoding::for_bom(bytes) {
        return Some(encoding.decode(bytes).0.into_owned());
    }
    // UTF-16 without a mark: text in the Latin range has a zero in every other byte.
    let head = &bytes[..bytes.len().min(4096)];
    let zeros = |odd: usize| {
        head.iter()
            .skip(odd)
            .step_by(2)
            .filter(|b| **b == 0)
            .count()
    };
    let half = head.len() / 2;
    if half > 1 && zeros(1) > half * 7 / 10 && zeros(0) < half / 10 {
        return Some(UTF_16LE.decode(bytes).0.into_owned());
    }
    if half > 1 && zeros(0) > half * 7 / 10 && zeros(1) < half / 10 {
        return Some(UTF_16BE.decode(bytes).0.into_owned());
    }
    if head.contains(&0) {
        return None;
    }
    let odd = head
        .iter()
        .filter(|b| **b < 0x20 && !matches!(**b, b'\t' | b'\n' | b'\r' | 0x0c | 0x1b))
        .count();
    if odd * 20 > head.len() {
        return None;
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Some(text.to_string());
    }
    let mut detector = chardetng::EncodingDetector::new(chardetng::Iso2022JpDetection::Deny);
    detector.feed(bytes, true);
    let encoding = detector.guess(None, chardetng::Utf8Detection::Deny);
    // Too little to tell: what Windows programs write.
    let encoding = if bytes.len() < 64 {
        WINDOWS_1252
    } else {
        encoding
    };
    Some(encoding.decode(bytes).0.into_owned())
}

static TAG: LazyLock<Regex> = LazyLock::new(|| re(r"</?[a-zA-Z0-9][^>\n]*>|\{\\[^}\n]*\}"));
static START: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*(?:(\d+):)?(\d\d?):(\d\d)[.,]\d+\s*-->"));

/// A time mark is written at a paragraph's start when this much has passed since the last one.
const MARK_SECONDS: u64 = 120;

/// Subtitle files to prose: cue numbers, timings and markup removed, repeated lines merged. A
/// `[m:ss]` mark about every two minutes says where in the video a passage is.
pub fn subtitles(raw: &str) -> String {
    let mut lines: Vec<(Option<u64>, String)> = Vec::new();
    let mut time = None;
    let mut note = false;
    let mut source = raw.lines().peekable();
    while let Some(line) = source.next() {
        let line = line.trim();
        if let Some(found) = START.captures(line) {
            let n = |i| found.get(i).map_or(0, |m| m.as_str().parse().unwrap_or(0));
            time = Some(n(1) * 3600 + n(2) * 60 + n(3));
            continue;
        }
        // The number of a cue stands right before its timing.
        let numbers_a_cue = !line.is_empty()
            && line.chars().all(|c| c.is_ascii_digit())
            && source.peek().is_some_and(|next| next.contains("-->"));
        if line.is_empty() {
            note = false;
            continue;
        }
        note |= line.starts_with("NOTE ") || line == "NOTE";
        let header = time.is_none()
            && (line.starts_with("WEBVTT")
                || line.starts_with("Kind:")
                || line.starts_with("Language:"));
        if note || header || numbers_a_cue {
            continue;
        }
        let spoken = TAG.replace_all(line, "").trim().to_string();
        if !spoken.is_empty() && lines.last().is_none_or(|(_, last)| *last != spoken) {
            lines.push((time, spoken));
        }
    }
    // Paragraph breaks about every 700 characters, at a sentence end when there is one.
    let mut out = String::new();
    let mut run = 0;
    let mut marked: Option<u64> = None;
    for (time, line) in &lines {
        for word in unescape(line).split_whitespace() {
            if run == 0
                && let Some(t) = *time
                && marked.is_none_or(|m| t >= m + MARK_SECONDS)
            {
                marked = Some(t);
                let (h, m, s) = (t / 3600, t / 60 % 60, t % 60);
                out.push_str(&match h {
                    0 => format!("[{m}:{s:02}] "),
                    _ => format!("[{h}:{m:02}:{s:02}] "),
                });
            }
            out.push_str(word);
            run += word.len() + 1;
            if run > 700 && word.ends_with(['.', '?', '!']) || run > 1100 {
                out.push_str("\n\n");
                run = 0;
            } else {
                out.push(' ');
            }
        }
    }
    out.trim().to_string()
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

/// Code, configuration and logs: every line as it is.
pub fn code(extension: &str, text: &str) -> String {
    fenced(extension, text)
}

/// Groups of RTF that hold no words of the document.
const SKIPPED: &[&str] = &[
    "fonttbl",
    "colortbl",
    "stylesheet",
    "listtable",
    "listoverridetable",
    "rsidtbl",
    "themedata",
    "colorschememapping",
    "latentstyles",
    "datastore",
    "info",
    "nonshppict",
];

pub fn rtf(source: &str, pictures: &mut Pictures) -> String {
    #[derive(Clone, Default)]
    struct State {
        skip: bool,
        picture: bool,
        unicode: usize,
    }
    let mut state = State {
        unicode: 1,
        ..State::default()
    };
    let mut stack: Vec<State> = Vec::new();
    let mut out = String::new();
    let mut hex = String::new();
    let mut pending = 0; // characters that only stand in for a \u
    let mut chars = source.chars().peekable();
    let put = |out: &mut String, state: &State, pending: &mut usize, c: char| {
        if *pending > 0 {
            *pending -= 1;
        } else if !state.skip && !state.picture {
            out.push(c);
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '{' => stack.push(state.clone()),
            '}' => {
                let outer = stack.pop().unwrap_or_default();
                if state.picture && !outer.picture {
                    let digits: Vec<u8> = hex.bytes().filter(u8::is_ascii_hexdigit).collect();
                    let bytes: Vec<u8> = digits
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .filter_map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok())
                        .collect();
                    if image_extension(&bytes).is_some()
                        && let Some(line) = pictures.line(bytes, "")
                    {
                        out.push_str(&format!("\n\n{line}\n\n"));
                    }
                    hex.clear();
                }
                state = outer;
            }
            '\r' | '\n' => {}
            '\\' => {
                let Some(&next) = chars.peek() else { break };
                if !next.is_ascii_alphabetic() {
                    chars.next();
                    match next {
                        '\'' => {
                            let pair: String = chars.by_ref().take(2).collect();
                            if let Ok(byte) = u8::from_str_radix(&pair, 16) {
                                let c = WINDOWS_1252.decode(&[byte]).0.chars().next();
                                put(&mut out, &state, &mut pending, c.unwrap_or('?'));
                            }
                        }
                        '*' => state.skip = true,
                        '~' => put(&mut out, &state, &mut pending, ' '),
                        '\r' | '\n' => put(&mut out, &state, &mut pending, '\n'),
                        c @ ('\\' | '{' | '}') => put(&mut out, &state, &mut pending, c),
                        _ => {}
                    }
                    continue;
                }
                let mut word = String::new();
                while let Some(c) = chars.next_if(char::is_ascii_alphabetic) {
                    word.push(c);
                }
                let mut number = String::new();
                while let Some(c) = chars.next_if(|c| c.is_ascii_digit() || *c == '-') {
                    number.push(c);
                }
                chars.next_if_eq(&' ');
                let number: Option<i32> = number.parse().ok();
                let text = match word.as_str() {
                    "par" | "sect" | "page" => "\n\n",
                    "line" | "row" => "\n",
                    "tab" => "\t",
                    "cell" => " | ",
                    "emdash" => "\u{2014}",
                    "endash" => "\u{2013}",
                    "bullet" => "\u{2022}",
                    "lquote" => "\u{2018}",
                    "rquote" => "\u{2019}",
                    "ldblquote" => "\u{201c}",
                    "rdblquote" => "\u{201d}",
                    _ => "",
                };
                text.chars()
                    .for_each(|c| put(&mut out, &state, &mut pending, c));
                match (word.as_str(), number) {
                    ("u", Some(n)) => {
                        let code = if n < 0 { n + 65_536 } else { n };
                        if let Some(c) = char::from_u32(code as u32) {
                            put(&mut out, &state, &mut pending, c);
                        }
                        pending = state.unicode;
                    }
                    ("uc", Some(n)) => state.unicode = n.max(0) as usize,
                    ("bin", Some(n)) => {
                        chars.by_ref().take(n.max(0) as usize).for_each(drop);
                    }
                    ("pict", _) => {
                        state.picture = true;
                        state.skip = false;
                    }
                    (word, _) if SKIPPED.contains(&word) => state.skip = true,
                    _ => {}
                }
            }
            c if state.picture => hex.push(c),
            c => put(&mut out, &state, &mut pending, c),
        }
    }
    let lines: Vec<String> = out.split("\n\n").map(|p| p.trim().to_string()).collect();
    join(&lines)
}
