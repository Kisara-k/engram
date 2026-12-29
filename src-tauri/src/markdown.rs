//! Pure Markdown reading: frontmatter, wikilinks, tags, headings. No I/O.
//!
//! One scanner (`scan_links`) finds links for both indexing and rewriting, so the two can never
//! disagree about what counts as a link. Links inside fenced code and inline code are not links.

use serde::{Deserialize, Serialize};
use serde_norway::Value as Yaml;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Link {
    /// Target note as written, without heading or alias.
    pub target: String,
    /// The heading path after `#` as written, `A#B` for a heading below a heading.
    pub heading: Option<String>,
    /// The block id of `#^id`, without the `^`.
    pub block: Option<String>,
    pub alias: Option<String>,
    pub embed: bool,
    /// 1-based line in the whole file.
    pub line: usize,
    /// Byte range of the target text inside the source, for rewriting.
    #[serde(skip)]
    pub span: (usize, usize),
    /// True for `[text](Note.md)`, false for `[[Note]]`.
    #[serde(skip)]
    pub markdown: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Heading {
    pub level: u8,
    pub text: String,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FmValue {
    Scalar(String),
    List(Vec<String>),
}

/// The type of a property, inferred from its YAML value and never stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PropType {
    Text,
    Number,
    Checkbox,
    Date,
    DateTime,
    List,
    Tags,
}

/// A frontmatter value as read. `FmValue` stays the form new notes are written from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "lowercase")]
pub enum PropValue {
    Text(String),
    Number(f64),
    Checkbox(bool),
    /// `YYYY-MM-DD`.
    Date(String),
    /// `YYYY-MM-DDTHH:MM[:SS]`.
    DateTime(String),
    List(Vec<String>),
    Tags(Vec<String>),
}

impl PropValue {
    pub fn kind(&self) -> PropType {
        match self {
            PropValue::Text(_) => PropType::Text,
            PropValue::Number(_) => PropType::Number,
            PropValue::Checkbox(_) => PropType::Checkbox,
            PropValue::Date(_) => PropType::Date,
            PropValue::DateTime(_) => PropType::DateTime,
            PropValue::List(_) => PropType::List,
            PropValue::Tags(_) => PropType::Tags,
        }
    }

    /// True for an empty value: `key:`, `""` or an empty list.
    pub fn is_empty(&self) -> bool {
        match self {
            PropValue::Text(s) => s.is_empty(),
            PropValue::List(items) | PropValue::Tags(items) => items.is_empty(),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Property {
    pub key: String,
    pub value: PropValue,
    /// False for what an input cannot hold without loss: nested values, YAML tags and text over
    /// several lines. Their value is the text of the source.
    pub editable: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Parsed {
    pub links: Vec<Link>,
    pub tags: Vec<String>,
    pub headings: Vec<Heading>,
    /// Byte offset where the body starts (after the frontmatter block).
    pub body_start: usize,
    /// Typed frontmatter, in the order written. When the block is not valid YAML this holds only
    /// `type`, `tags` and `aliases` as the line reader finds them, none editable.
    pub props: Vec<Property>,
    /// The frontmatter block is not a YAML mapping.
    pub broken: bool,
    /// Block ids (`^id` at a line's end) with the line they are written on.
    pub blocks: Vec<(String, usize)>,
}

impl Parsed {
    /// The type named by the `type` property.
    pub fn note_type(&self) -> Option<String> {
        self.props.iter().find_map(|p| match &p.value {
            PropValue::Text(s) if p.editable && p.key.eq_ignore_ascii_case("type") => {
                (!s.is_empty()).then(|| s.clone())
            }
            _ => None,
        })
    }

    /// The items of a list property, or of text written as `a, b`.
    fn items(&self, key: &str, split: &[char]) -> Vec<String> {
        self.props
            .iter()
            .filter(|p| p.key.eq_ignore_ascii_case(key))
            .flat_map(|p| match &p.value {
                PropValue::List(items) | PropValue::Tags(items) => items.clone(),
                PropValue::Text(s) if p.editable => s.split(split).map(str::to_string).collect(),
                _ => Vec::new(),
            })
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }

    pub fn aliases(&self) -> Vec<String> {
        let mut out = self.items("aliases", &[',']);
        out.extend(self.items("alias", &[',']));
        out
    }
}

/// Splits off a leading `---` frontmatter block. Returns (frontmatter text, body offset).
pub fn split_frontmatter(src: &str) -> (Option<&str>, usize) {
    let start = src.strip_prefix('\u{feff}').map(|_| 3).unwrap_or(0);
    let rest = &src[start..];
    let first_end = match rest.find('\n') {
        Some(i) => i,
        None => return (None, 0),
    };
    if rest[..first_end].trim_end() != "---" {
        return (None, 0);
    }
    let mut offset = first_end + 1;
    for line in rest[offset..].split_inclusive('\n') {
        let trimmed = line.trim_end();
        if trimmed == "---" || trimmed == "..." {
            let fm = &rest[first_end + 1..offset];
            return (Some(fm), start + offset + line.len());
        }
        offset += line.len();
    }
    (None, 0)
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
    {
        s[1..s.len() - 1].replace("\\\"", "\"")
    } else {
        s.to_string()
    }
}

/// Reads the subset of YAML that note frontmatter uses: scalars, flow lists and block lists.
pub fn parse_frontmatter(fm: &str) -> Vec<(String, FmValue)> {
    let mut fields: Vec<(String, FmValue)> = Vec::new();
    for line in fm.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indented = line.starts_with(' ') || line.starts_with('\t');
        if let Some(item) =
            trimmed
                .strip_prefix("- ")
                .or(if trimmed == "-" { Some("") } else { None })
        {
            if let Some((_, value)) = fields.last_mut() {
                match value {
                    FmValue::List(items) => items.push(unquote(item)),
                    FmValue::Scalar(s) if s.is_empty() => {
                        *value = FmValue::List(vec![unquote(item)])
                    }
                    _ => {}
                }
            }
            continue;
        }
        if indented {
            continue;
        }
        let Some((key, value)) = trimmed.split_once(':') else {
            continue;
        };
        let value = value.trim();
        let parsed = if value.starts_with('[') && value.ends_with(']') {
            FmValue::List(
                split_flow(&value[1..value.len() - 1])
                    .into_iter()
                    .map(|s| unquote(&s))
                    .filter(|s| !s.is_empty())
                    .collect(),
            )
        } else {
            FmValue::Scalar(unquote(value))
        };
        fields.push((key.trim().to_string(), parsed));
    }
    fields
}

fn split_flow(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for c in s.chars() {
        match (c, quote) {
            ('"' | '\'', None) => {
                quote = Some(c);
                current.push(c);
            }
            (c, Some(q)) if c == q => {
                quote = None;
                current.push(c);
            }
            (',', None) => out.push(std::mem::take(&mut current)),
            (c, _) => current.push(c),
        }
    }
    out.push(current);
    out
}

/// Quotes a YAML scalar when it needs it.
pub fn yaml_scalar(s: &str) -> String {
    let plain = !s.is_empty()
        && s.chars()
            .all(|c| c.is_alphanumeric() || " _-./()'".contains(c))
        && !s.starts_with(['-', ' ', '\''])
        && !s.ends_with(' ')
        && !matches!(
            s.to_lowercase().as_str(),
            "true" | "false" | "null" | "yes" | "no" | "~"
        )
        && s.parse::<f64>().is_err();
    if plain {
        s.to_string()
    } else {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    }
}

/// Renders a frontmatter block for a new note. Existing notes are never re-rendered.
pub fn frontmatter(fields: &[(&str, FmValue)]) -> String {
    let mut out = String::from("---\n");
    for (key, value) in fields {
        match value {
            FmValue::Scalar(s) if s.is_empty() => {}
            FmValue::Scalar(s) => out.push_str(&format!("{key}: {}\n", yaml_scalar(s))),
            FmValue::List(items) if items.is_empty() => {}
            FmValue::List(items) => {
                let rendered: Vec<String> = items.iter().map(|i| yaml_scalar(i)).collect();
                out.push_str(&format!("{key}: [{}]\n", rendered.join(", ")));
            }
        }
    }
    out.push_str("---\n");
    out
}

fn is_date(s: &str) -> bool {
    s.len() == 10 && chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

fn is_date_time(s: &str) -> bool {
    let format = match s.len() {
        16 => "%Y-%m-%dT%H:%M",
        19 => "%Y-%m-%dT%H:%M:%S",
        _ => return false,
    };
    chrono::NaiveDateTime::parse_from_str(s, format).is_ok()
}

/// The text of a YAML scalar; `None` for anything nested.
fn scalar_text(value: &Yaml) -> Option<String> {
    match value {
        Yaml::Null => Some(String::new()),
        Yaml::Bool(b) => Some(b.to_string()),
        Yaml::Number(n) => Some(n.to_string()),
        Yaml::String(s) => Some(s.clone()),
        _ => None,
    }
}

/// The lines that write one top-level key's value, as they are written.
fn source_of(fm: &str, key: &str) -> Option<String> {
    let mut lines = fm.lines();
    let first = lines.by_ref().find_map(|line| {
        let (written, rest) = line.split_once(':')?;
        (!line.starts_with([' ', '\t']) && unquote(written) == key).then_some(rest.trim())
    })?;
    let mut out: Vec<&str> = Vec::new();
    if !first.is_empty() {
        out.push(first);
    }
    out.extend(lines.take_while(|l| l.starts_with([' ', '\t', '-']) || l.trim().is_empty()));
    Some(out.join("\n").trim_end().to_string())
}

fn property(fm: &str, key: String, value: &Yaml) -> Property {
    let tags = key.eq_ignore_ascii_case("tags") || key.eq_ignore_ascii_case("tag");
    let aliases = key.eq_ignore_ascii_case("aliases") || key.eq_ignore_ascii_case("alias");
    let list = |items: Vec<String>| {
        if tags {
            PropValue::Tags(items)
        } else {
            PropValue::List(items)
        }
    };
    let scalars = match value {
        Yaml::Sequence(items) => items.iter().map(scalar_text).collect::<Option<Vec<_>>>(),
        _ => None,
    };
    let typed = match value {
        Yaml::Sequence(_) => scalars.map(|mut items| {
            if tags || aliases {
                items.retain(|i| !i.is_empty());
            }
            list(items)
        }),
        Yaml::Mapping(_) | Yaml::Tagged(_) => None,
        _ if tags || aliases => scalar_text(value).map(|s| {
            let split: &[char] = if tags { &[',', ' '] } else { &[','] };
            list(
                s.split(split)
                    .map(|i| i.trim().to_string())
                    .filter(|i| !i.is_empty())
                    .collect(),
            )
        }),
        Yaml::Null => Some(PropValue::Text(String::new())),
        Yaml::Bool(b) => Some(PropValue::Checkbox(*b)),
        // A number the UI cannot hold exactly stays text, so that a save cannot round it.
        Yaml::Number(n) => n
            .as_f64()
            .filter(|f| f.is_finite() && (n.is_f64() || f.abs() < 9e15))
            .map(PropValue::Number),
        Yaml::String(s) if s.contains('\n') => None,
        Yaml::String(s) if is_date(s) => Some(PropValue::Date(s.clone())),
        Yaml::String(s) if is_date_time(s) => Some(PropValue::DateTime(s.clone())),
        Yaml::String(s) => Some(PropValue::Text(s.clone())),
    };
    match typed {
        Some(value) => Property {
            key,
            value,
            editable: true,
        },
        None => Property {
            value: PropValue::Text(
                source_of(fm, &key)
                    .or_else(|| serde_norway::to_string(value).ok())
                    .unwrap_or_default(),
            ),
            key,
            editable: false,
        },
    }
}

/// Every top-level key of the block with its type; `None` when the block is not a YAML mapping.
fn read_properties(fm: &str) -> Option<Vec<Property>> {
    if fm.trim().is_empty() {
        return Some(Vec::new());
    }
    match serde_norway::from_str::<Yaml>(fm).ok()? {
        Yaml::Null => Some(Vec::new()),
        Yaml::Mapping(map) => Some(
            map.iter()
                .map(|(key, value)| {
                    let key = scalar_text(key).unwrap_or_else(|| {
                        serde_norway::to_string(key)
                            .unwrap_or_default()
                            .trim()
                            .to_string()
                    });
                    property(fm, key, value)
                })
                .collect(),
        ),
        _ => None,
    }
}

/// What a broken block still tells: `type`, `tags` and `aliases`, as the line reader finds them.
fn fallback_properties(fields: &[(String, FmValue)]) -> Vec<Property> {
    fields
        .iter()
        .filter_map(|(key, value)| {
            let value = match (key.to_ascii_lowercase().as_str(), value) {
                ("type", FmValue::Scalar(s)) => PropValue::Text(s.clone()),
                (name @ ("tags" | "tag" | "aliases" | "alias"), value) => {
                    let items = match value {
                        FmValue::List(items) => items.clone(),
                        FmValue::Scalar(s) => s
                            .split(if name.starts_with("tag") {
                                &[',', ' '][..]
                            } else {
                                &[','][..]
                            })
                            .map(|i| i.trim().to_string())
                            .filter(|i| !i.is_empty())
                            .collect(),
                    };
                    if name.starts_with("tag") {
                        PropValue::Tags(items)
                    } else {
                        PropValue::List(items)
                    }
                }
                _ => return None,
            };
            Some(Property {
                key: key.clone(),
                value,
                // `type` is read through `editable`; nothing of a broken block is rewritten.
                editable: key.eq_ignore_ascii_case("type"),
            })
        })
        .collect()
}

/// Lowercase kebab form of a tag, without the leading `#`.
pub fn clean_tag(tag: &str) -> String {
    let mut out = String::new();
    for c in tag.trim().trim_start_matches('#').chars() {
        if c.is_alphanumeric() || c == '/' || c == '_' {
            out.extend(c.to_lowercase());
        } else if (c == '-' || c.is_whitespace()) && !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

fn is_tag_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-' || c == '/'
}

/// Calls `visit(line_number, line_start_offset, line, in_code_fence)` for every body line.
fn for_body_lines(src: &str, body_start: usize, mut visit: impl FnMut(usize, usize, &str, bool)) {
    let mut fence: Option<&str> = None;
    let mut offset = body_start;
    let first_line = src[..body_start].matches('\n').count() + 1;
    for (i, raw) in src[body_start..].split_inclusive('\n').enumerate() {
        let line = raw.trim_end_matches(['\n', '\r']);
        let t = line.trim_start();
        let marker = if t.starts_with("```") {
            Some("```")
        } else if t.starts_with("~~~") {
            Some("~~~")
        } else {
            None
        };
        match (fence, marker) {
            (None, Some(m)) => {
                fence = Some(m);
                visit(first_line + i, offset, line, true);
            }
            (Some(open), Some(m)) if open == m => {
                fence = None;
                visit(first_line + i, offset, line, true);
            }
            (f, _) => visit(first_line + i, offset, line, f.is_some()),
        }
        offset += raw.len();
    }
}

/// What follows `#` in a link: a heading path, or `^id` of a block.
fn split_anchor(anchor: Option<&str>) -> (Option<String>, Option<String>) {
    match anchor.map(str::trim) {
        Some(a) => match a.strip_prefix('^') {
            Some(id) => (None, Some(id.to_string())),
            None => (Some(a.to_string()), None),
        },
        None => (None, None),
    }
}

/// The block id a line ends with, and the line without it.
fn split_block_id(line: &str) -> Option<(&str, &str)> {
    let line = line.trim_end();
    let at = line.rfind('^')?;
    let (before, id) = (&line[..at], &line[at + 1..]);
    let own_word = before.is_empty() || before.ends_with(char::is_whitespace);
    (own_word && !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .then(|| (before.trim_end(), id))
}

/// The block id a line ends with or is.
pub fn block_id_of(line: &str) -> Option<&str> {
    split_block_id(line).map(|(_, id)| id)
}

/// Byte ranges of the tags written in the text, without their `#`. The one scanner for indexing
/// and renaming.
fn scan_tags(src: &str, body_start: usize) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for_body_lines(src, body_start, |_, base, line, in_fence| {
        if in_fence {
            return;
        }
        let mut in_code = false;
        let mut before: [char; 2] = [' ', ' '];
        let mut chars = line.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            if c == '`' {
                in_code = !in_code;
            } else if c == '#'
                && !in_code
                // `(#a` is a tag, the anchor of `[text](#a)` is not.
                && (before[1].is_whitespace() || (before[1] == '(' && before[0] != ']'))
            {
                let mut end = i + 1;
                let mut named = false;
                while let Some(&(at, next)) = chars.peek()
                    && is_tag_char(next)
                {
                    named |= !next.is_ascii_digit();
                    end = at + next.len_utf8();
                    chars.next();
                }
                if named {
                    out.push((base + i + 1, base + end));
                }
            }
            before = [before[1], c];
        }
    });
    out
}

/// The new name of a tag when `from` is renamed to `to`: the tag itself or one nested under it.
/// Matching ignores case as the index does; the levels below `from` stay as written.
#[allow(dead_code)] // The tag rename (M2) rewrites frontmatter lists with it.
pub fn renamed_tag(tag: &str, from: &str, to: &str) -> Option<String> {
    let from = clean_tag(from);
    let clean = clean_tag(tag);
    let below = clean.strip_prefix(&from)?;
    if from.is_empty() || !(below.is_empty() || below.starts_with('/')) {
        return None;
    }
    let mut out = to.trim().trim_start_matches('#').to_string();
    for part in tag
        .trim()
        .trim_start_matches('#')
        .split('/')
        .skip(from.split('/').count())
    {
        out.push('/');
        out.push_str(part);
    }
    Some(out)
}

/// Renames a tag in the text of a note, leaving code and the frontmatter alone. `None` when
/// nothing changed.
#[allow(dead_code)] // The tag rename (M2) calls it.
pub fn rewrite_body_tags(src: &str, from: &str, to: &str) -> Option<String> {
    let (_, body_start) = split_frontmatter(src);
    let mut out = String::with_capacity(src.len());
    let mut last = 0;
    for (start, end) in scan_tags(src, body_start) {
        if let Some(new) = renamed_tag(&src[start..end], from, to) {
            out.push_str(&src[last..start]);
            out.push_str(&new);
            last = end;
        }
    }
    (last > 0).then(|| {
        out.push_str(&src[last..]);
        out
    })
}

/// Takes a tag off the text of a note: its `#` goes and the word stays, so that no sentence loses
/// one. Tags nested under it stay. `None` when the text does not carry it.
pub fn untag_body(src: &str, tag: &str) -> Option<String> {
    let wanted = clean_tag(tag);
    let (_, body_start) = split_frontmatter(src);
    let mut out = String::with_capacity(src.len());
    let mut last = 0;
    for (start, end) in scan_tags(src, body_start) {
        if clean_tag(&src[start..end]) == wanted {
            out.push_str(&src[last..start - 1]);
            last = start;
        }
    }
    (last > 0).then(|| out + &src[last..])
}

/// How a heading and a link to it are compared: case and the characters a link cannot hold ignored.
fn anchor_key(text: &str) -> String {
    text.replace("%20", " ")
        .replace(['#', '^', '[', ']', '|', ':', '*', '`'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn is_list_item(line: &str) -> bool {
    let t = line.trim_start();
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    t.starts_with("- ")
        || t.starts_with("* ")
        || t.starts_with("+ ")
        || (digits > 0 && (t[digits..].starts_with(". ") || t[digits..].starts_with(") ")))
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The first and last line (indices) of the block the id on line `at` names.
fn block_bounds(lines: &[&str], at: usize) -> Option<(usize, usize)> {
    let alone = split_block_id(lines[at]).is_some_and(|(before, _)| before.is_empty());
    // An id on its own line names the block above it.
    let end = if alone {
        (0..at).rev().find(|&i| !lines[i].trim().is_empty())?
    } else {
        at
    };
    let line = lines[end];
    let fence = |l: &str| l.trim_start().starts_with("```") || l.trim_start().starts_with("~~~");
    if alone && fence(line) {
        return Some(((0..end).rev().find(|&i| fence(lines[i]))?, end));
    }
    if is_list_item(line) && !alone {
        let deeper = lines[end + 1..]
            .iter()
            .take_while(|l| !l.trim().is_empty() && indent_of(l) > indent_of(line))
            .count();
        return Some((end, end + deeper));
    }
    let mut start = end;
    while start > 0 {
        let previous = lines[start - 1];
        let t = previous.trim_start();
        let breaks = t.is_empty() || t.starts_with('#') || fence(previous);
        // A paragraph does not reach into the list above it.
        if breaks || (!alone && is_list_item(previous)) {
            break;
        }
        start -= 1;
    }
    Some((start, end))
}

/// The lines a `#Heading`, `#Heading#Sub` or `#^id` anchor names, as 1-based file lines, both
/// ends included. `body` holds the lines from file line `first_line` on.
pub fn anchor_range(
    body: &[&str],
    first_line: usize,
    headings: &[Heading],
    blocks: &[(String, usize)],
    anchor: &str,
) -> Option<(usize, usize)> {
    let anchor = anchor.trim().trim_start_matches('#');
    if let Some(id) = anchor.strip_prefix('^') {
        let (_, line) = blocks.iter().find(|(b, _)| b.eq_ignore_ascii_case(id))?;
        let (start, end) = block_bounds(body, line.checked_sub(first_line)?)?;
        return Some((start + first_line, end + first_line));
    }
    let mut from = 0;
    let mut until = headings.len();
    let mut found = None;
    for part in anchor.split('#').filter(|p| !p.trim().is_empty()) {
        let key = anchor_key(part);
        let at = (from..until).find(|&i| anchor_key(&headings[i].text) == key)?;
        from = at + 1;
        until = (from..until)
            .find(|&i| headings[i].level <= headings[at].level)
            .unwrap_or(until);
        found = Some(at);
    }
    let at = found?;
    let end = headings[at + 1..]
        .iter()
        .find(|h| h.level <= headings[at].level)
        .map(|h| h.line - 1)
        .unwrap_or(first_line + body.len() - 1);
    Some((headings[at].line, end))
}

/// The text of a range of body lines without block ids, at most `limit` characters.
pub fn text_of(body: &[&str], limit: usize) -> String {
    let lines: Vec<&str> = body
        .iter()
        .map(|l| split_block_id(l).map_or(*l, |(before, _)| before))
        .collect();
    lines.join("\n").trim_end().chars().take(limit).collect()
}

/// Finds every link in the body: `[[Target#Heading|Alias]]`, `![[Embed]]` and `[text](Note.md)`.
pub fn scan_links(src: &str, body_start: usize) -> Vec<Link> {
    let mut links = Vec::new();
    for_body_lines(src, body_start, |line_no, base, line, in_fence| {
        if in_fence {
            return;
        }
        let bytes = line.as_bytes();
        let mut i = 0;
        let mut in_code = false;
        while i < bytes.len() {
            match bytes[i] {
                b'`' => {
                    in_code = !in_code;
                    i += 1;
                }
                b'[' if !in_code && bytes.get(i + 1) == Some(&b'[') => {
                    let Some(close) = line[i + 2..].find("]]") else {
                        i += 2;
                        continue;
                    };
                    let inner = &line[i + 2..i + 2 + close];
                    if !inner.contains('[') && !inner.contains('\n') {
                        let (target_part, alias) = match inner.split_once('|') {
                            // In a table the pipe is written `\|`; the backslash is not the target's.
                            Some((t, a)) => (
                                t.strip_suffix('\\').unwrap_or(t),
                                Some(a.trim().to_string()),
                            ),
                            None => (inner, None),
                        };
                        let (target, anchor) = match target_part.split_once('#') {
                            Some((t, a)) => (t, Some(a)),
                            None => (target_part, None),
                        };
                        let (heading, block) = split_anchor(anchor);
                        if !target.trim().is_empty() {
                            let lead = target.len() - target.trim_start().len();
                            let start = base + i + 2 + lead;
                            links.push(Link {
                                target: target.trim().to_string(),
                                heading,
                                block,
                                alias,
                                embed: i > 0 && bytes[i - 1] == b'!',
                                line: line_no,
                                span: (start, start + target.trim().len()),
                                markdown: false,
                            });
                        }
                    }
                    i += close + 4;
                }
                b']' if !in_code && bytes.get(i + 1) == Some(&b'(') => {
                    let Some(close) = line[i + 2..].find(')') else {
                        i += 2;
                        continue;
                    };
                    let url = &line[i + 2..i + 2 + close];
                    let path = url.split('#').next().unwrap_or("");
                    if path.to_lowercase().ends_with(".md")
                        && !path.contains("://")
                        && !path.contains(' ')
                    {
                        let decoded = path.replace("%20", " ");
                        let (heading, block) = split_anchor(url.split_once('#').map(|(_, a)| a));
                        links.push(Link {
                            target: decoded[..decoded.len() - 3].to_string(),
                            heading,
                            block,
                            alias: None,
                            embed: false,
                            line: line_no,
                            span: (base + i + 2, base + i + 2 + path.len()),
                            markdown: true,
                        });
                    }
                    i += close + 3;
                }
                _ => i += 1,
            }
        }
    });
    links
}

/// What a connection says of its two ends, in the order a page groups them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    Supports,
    Contradicts,
    ExampleOf,
    AppliesTo,
    Source,
    Concept,
}

/// The strongest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Strength {
    Strong,
    Medium,
    Weak,
}

/// One connection written under a `Connections` heading; a `Concepts` line gives several.
#[derive(Debug, Clone, PartialEq)]
pub struct TieLine {
    pub relation: Relation,
    /// The note linked, as written, without heading or alias.
    pub target: String,
    /// `None` for `source` and `concept`.
    pub strength: Option<Strength>,
    /// 1-based line in the whole file.
    pub line: usize,
    /// The line, trimmed.
    pub text: String,
    /// What a `Source` line says after the source in parentheses, when that is a passage link:
    /// the inside of the `[[...]]`, as `Study (text)#^p12|Chapter 3, p. 41`.
    pub passage: Option<String>,
    /// Why it holds: the indented words on the lines right after it.
    pub reason: Option<String>,
    /// Of two that contradict each other: when each holds, as `Both hold: ...` after it says.
    pub both_hold: Option<String>,
    /// The last line that belongs to it.
    pub end: usize,
}

const BOTH_HOLD: &str = "Both hold:";

/// The words of a line that goes on with the connection above it: indented, and no list, heading
/// or quote of its own.
fn tie_note(line: &str) -> Option<&str> {
    let words = line.trim();
    (line.starts_with("  ") || line.starts_with('\t'))
        .then_some(words)
        .filter(|w| !w.is_empty() && !is_list_item(line) && !w.starts_with(['#', '>', '|']))
}

fn joined(old: Option<String>, more: &str) -> Option<String> {
    Some(match old {
        Some(old) => format!("{old} {more}"),
        None => more.to_string(),
    })
    .filter(|s| !s.is_empty())
}

/// The lines that go under a connection line.
pub fn tie_notes(reason: Option<&str>, both_hold: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    out.extend(reason.map(|r| format!("  {r}")));
    out.extend(both_hold.map(|w| format!("  {BOTH_HOLD} {w}")));
    out
}

/// How a relation is written at the start of a connection line.
pub fn relation_word(relation: Relation) -> &'static str {
    match relation {
        Relation::Supports => "Supports",
        Relation::Contradicts => "Contradicts",
        Relation::ExampleOf => "Example of",
        Relation::AppliesTo => "Applies to",
        Relation::Source => "Source",
        Relation::Concept => "Concepts",
    }
}

/// The passage link of a `Source` line.
fn source_passage(line: &str) -> Option<String> {
    let (_, after) = line.split_once("]]")?;
    let inner = after.trim().strip_prefix("([[")?.strip_suffix("]])")?;
    (!inner.contains("[[") && inner.contains("#^")).then(|| inner.to_string())
}

/// The note a `[[...]]` at the start of `text` names, and what follows it.
fn leading_wikilink(text: &str) -> Option<(&str, &str)> {
    let (inner, rest) = text.strip_prefix("[[")?.split_once("]]")?;
    if inner.contains('[') {
        return None;
    }
    let target = inner.split(['|', '#']).next().unwrap_or("");
    // In a table the pipe is written `\|`.
    let target = target.trim_end_matches('\\').trim();
    (!target.is_empty()).then_some((target, rest.trim_start()))
}

/// A list line of the frozen form, as its relation, targets and strength.
fn tie_line(line: &str) -> Option<(Relation, Vec<&str>, Option<Strength>)> {
    let item = line.trim_start().strip_prefix(['-', '*', '+'])?;
    if !item.starts_with(char::is_whitespace) {
        return None;
    }
    let (label, rest) = item.split_once(':')?;
    let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
    let relation = match label.to_ascii_lowercase().as_str() {
        "supports" => Relation::Supports,
        "contradicts" => Relation::Contradicts,
        "example of" => Relation::ExampleOf,
        "applies to" => Relation::AppliesTo,
        "source" => Relation::Source,
        "concepts" => Relation::Concept,
        _ => return None,
    };
    let (target, mut rest) = leading_wikilink(rest.trim())?;
    let mut targets = vec![target];
    let strength = match relation {
        Relation::Source => {
            // The section of the source the idea is from.
            if !(rest.is_empty() || rest.starts_with('(') && rest.ends_with(')')) {
                return None;
            }
            None
        }
        Relation::Concept => {
            while !rest.is_empty() {
                let (next, after) = leading_wikilink(rest.strip_prefix(',')?.trim_start())?;
                targets.push(next);
                rest = after;
            }
            None
        }
        _ => {
            let word = rest.strip_prefix('(')?.strip_suffix(')')?.trim();
            Some(match word.to_ascii_lowercase().as_str() {
                "strong" => Strength::Strong,
                "medium" => Strength::Medium,
                "weak" => Strength::Weak,
                _ => return None,
            })
        }
    };
    Some((relation, targets, strength))
}

/// The connections of a note: the list lines under a heading `Connections`, of any level, up to
/// the next heading. A line of another shape is only an ordinary link.
pub fn ties(src: &str) -> Vec<TieLine> {
    let (_, body_start) = split_frontmatter(src);
    let mut out: Vec<TieLine> = Vec::new();
    let mut inside = false;
    for_body_lines(src, body_start, |line_no, _, line, in_fence| {
        if in_fence {
            return;
        }
        if inside
            && let Some(words) = tie_note(line)
            && out.last().is_some_and(|t| t.end + 1 == line_no)
        {
            for tie in out.iter_mut().filter(|t| t.end + 1 == line_no) {
                tie.end = line_no;
                let when = words
                    .get(..BOTH_HOLD.len())
                    .filter(|w| w.eq_ignore_ascii_case(BOTH_HOLD))
                    .map(|_| words[BOTH_HOLD.len()..].trim());
                match when {
                    Some(when) => tie.both_hold = Some(when.to_string()),
                    // What goes on after `Both hold:` still says when.
                    None if tie.both_hold.is_some() => {
                        tie.both_hold = joined(tie.both_hold.take(), words)
                    }
                    None => tie.reason = joined(tie.reason.take(), words),
                }
            }
            return;
        }
        let line = split_block_id(line).map_or(line, |(before, _)| before);
        if let Some(heading) = heading_of(line) {
            inside = heading.1.eq_ignore_ascii_case("connections");
            return;
        }
        if !inside {
            return;
        }
        let Some((relation, targets, strength)) = tie_line(line) else {
            return;
        };
        let passage = match relation {
            Relation::Source => source_passage(line),
            _ => None,
        };
        out.extend(targets.into_iter().map(|target| TieLine {
            passage: passage.clone(),
            relation,
            target: target.to_string(),
            strength,
            line: line_no,
            text: line.trim().chars().take(240).collect(),
            reason: None,
            both_hold: None,
            end: line_no,
        }));
    });
    out
}

/// The list lines under every heading of one name, of any level, each up to the next heading, with
/// their 1-based line in the whole file. Lines nested under another are not their own.
pub fn list_lines_under<'a>(src: &'a str, heading: &str) -> Vec<(usize, &'a str)> {
    let (_, body_start) = split_frontmatter(src);
    let first = src[..body_start].matches('\n').count();
    let mut out = Vec::new();
    let mut inside = false;
    let mut fenced = false;
    for (i, line) in src.lines().enumerate().skip(first) {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
        } else if !fenced {
            if let Some((_, text)) = heading_of(line) {
                inside = text.eq_ignore_ascii_case(heading);
            } else if inside && indent_of(line) < 2 && is_list_item(line) {
                out.push((i + 1, line));
            }
        }
    }
    out
}

/// The level and text of a heading line.
fn heading_of(line: &str) -> Option<(u8, &str)> {
    let t = line.trim_start();
    let level = t.chars().take_while(|c| *c == '#').count();
    ((1..=6).contains(&level) && t[level..].starts_with(' '))
        .then(|| (level as u8, t[level..].trim().trim_end_matches('#').trim()))
}

pub fn parse(src: &str) -> Parsed {
    let (fm, body_start) = split_frontmatter(src);
    let fields = fm.map(parse_frontmatter).unwrap_or_default();
    let typed = fm.map_or_else(|| Some(Vec::new()), read_properties);
    let broken = typed.is_none();
    let props = typed.unwrap_or_else(|| fallback_properties(&fields));
    let mut parsed = Parsed {
        body_start,
        props,
        broken,
        ..Default::default()
    };
    parsed.links = scan_links(src, body_start);

    let mut written = parsed.items("tags", &[',', ' ']);
    written.extend(parsed.items("tag", &[',', ' ']));
    let mut tags: Vec<String> = written.iter().map(|t| clean_tag(t)).collect();
    tags.extend(
        scan_tags(src, body_start)
            .into_iter()
            .map(|(start, end)| clean_tag(&src[start..end])),
    );
    let mut headings = Vec::new();
    let mut blocks = Vec::new();
    for_body_lines(src, body_start, |line_no, _, line, in_fence| {
        if in_fence {
            return;
        }
        let id = split_block_id(line);
        if let Some((_, id)) = id {
            blocks.push((id.to_string(), line_no));
        }
        if let Some((level, text)) = heading_of(id.map_or(line, |(before, _)| before)) {
            headings.push(Heading {
                level,
                text: text.to_string(),
                line: line_no,
            });
        }
    });
    tags.retain(|t| !t.is_empty());
    tags.sort();
    tags.dedup();
    parsed.tags = tags;
    parsed.headings = headings;
    parsed.blocks = blocks;
    parsed
}

/// Rewrites link targets. `replace` gets each link and returns the new target text, or None to keep it.
/// Headings and aliases are kept. Returns None when nothing changed.
pub fn rewrite_links(
    src: &str,
    mut replace: impl FnMut(&Link) -> Option<String>,
) -> Option<String> {
    let (_, body_start) = split_frontmatter(src);
    let mut out = String::with_capacity(src.len());
    let mut last = 0;
    let mut changed = false;
    for link in scan_links(src, body_start) {
        if let Some(new_target) = replace(&link) {
            let text = if link.markdown {
                format!("{}.md", new_target.replace(' ', "%20"))
            } else {
                new_target
            };
            out.push_str(&src[last..link.span.0]);
            out.push_str(&text);
            last = link.span.1;
            changed = true;
        }
    }
    if !changed {
        return None;
    }
    out.push_str(&src[last..]);
    Some(out)
}

/// The body without frontmatter.
pub fn body(src: &str) -> &str {
    let (_, start) = split_frontmatter(src);
    &src[start..]
}

/// A short plain excerpt for lists: the first lines of prose, without Markdown marks.
pub fn excerpt(src: &str, max: usize) -> String {
    let mut out = String::new();
    for line in body(src).lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with("```") || t.starts_with("---") {
            continue;
        }
        let t = t.trim_start_matches(['>', '-', '*', ' ']);
        for c in t.chars() {
            if !matches!(c, '[' | ']' | '*' | '`' | '_') {
                out.push(c);
            }
        }
        out.push(' ');
        if out.chars().count() >= max {
            break;
        }
    }
    let trimmed: String = out.trim().chars().take(max).collect();
    trimmed
}

pub fn word_count(src: &str) -> usize {
    body(src)
        .split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knowledge_connection_lines_are_read_loosely_and_nothing_else_is() {
        let src = "---\ntype: idea\n---\n- Supports: [[Outside]] (strong)\n## connections \n- Source: [[S]] (Practice (part 2))\n* concepts : [[A]],[[B|b]]\n-   EXAMPLE   of:  [[C#Part]]  ( Weak ) ^id\n  - Applies to: [[D]] (medium)\n- Supports: [[E]]\n- Supports: [[E]] (huge)\n- Supports: [[E]] (strong) and more\n- Supports: [[E]], [[F]] (strong)\n- Supports: ![[E]] (strong)\n- See also: [[E]] (strong)\n- Source: [[S]] more\n- Concepts: [[A]],\nSupports: [[E]] (strong)\n```\n- Supports: [[Code]] (strong)\n```\n## Next\n- Supports: [[After]] (strong)\n### Connections\n- Contradicts: [[G]] (strong)\n";
        let read: Vec<(Relation, String, Option<Strength>)> = ties(src)
            .into_iter()
            .map(|t| (t.relation, t.target, t.strength))
            .collect();
        let tie = |r, t: &str, s| (r, t.to_string(), s);
        assert_eq!(
            read,
            vec![
                tie(Relation::Source, "S", None),
                tie(Relation::Concept, "A", None),
                tie(Relation::Concept, "B", None),
                tie(Relation::ExampleOf, "C", Some(Strength::Weak)),
                tie(Relation::AppliesTo, "D", Some(Strength::Medium)),
                tie(Relation::Contradicts, "G", Some(Strength::Strong)),
            ]
        );
        assert_eq!(ties(src)[0].line, 6);
    }

    #[test]
    fn knowledge_a_source_line_names_its_passage_and_list_lines_are_read_under_every_heading() {
        let src = "---\ntype: idea\n---\n## Action steps\n- one\n  - detail\n```\n- code\n```\n## Connections\n- Source: [[S]] ([[S (text)#^p12|Chapter 3, p. 41]])\n- Source: [[T]] (Chapter 1)\n### action steps\n* two\n## Other\n- three\n";
        let passages: Vec<(String, Option<String>)> = ties(src)
            .into_iter()
            .map(|t| (t.target, t.passage))
            .collect();
        assert_eq!(
            passages,
            vec![
                (
                    "S".into(),
                    Some("S (text)#^p12|Chapter 3, p. 41".to_string())
                ),
                ("T".into(), None)
            ]
        );
        assert_eq!(
            list_lines_under(src, "Action steps"),
            vec![(5, "- one"), (14, "* two")]
        );
    }

    #[test]
    fn frontmatter_forms() {
        let src = "---\ntype: idea\ntags: [alpha, \"two words\", '#Beta']\naliases:\n  - First Alias\n  - \"Second: one\"\nsource: \"[[Deep Work]]\"\nempty:\n---\nBody #inline and [[Link]]\n";
        let p = parse(src);
        assert_eq!(p.note_type().as_deref(), Some("idea"));
        assert_eq!(p.aliases(), vec!["First Alias", "Second: one"]);
        assert!(
            p.props
                .iter()
                .any(|p| p.value == PropValue::Text("[[Deep Work]]".into()))
        );
        assert_eq!(p.tags, vec!["alpha", "beta", "inline", "two-words"]);
        assert_eq!(p.links.len(), 1);
        assert_eq!(p.links[0].line, 10);
        assert_eq!(&src[p.body_start..p.body_start + 4], "Body");
    }

    #[test]
    fn no_frontmatter_without_closing_fence() {
        let p = parse("---\nnot closed\n[[A]]");
        assert_eq!(p.body_start, 0);
        assert_eq!(p.links.len(), 1);
    }

    #[test]
    fn links_in_all_forms_and_not_in_code() {
        let src = "See [[Note One]], [[folder/Two#Part|shown]] and ![[Image.png]].\n`[[code]]` stays.\n```\n[[fenced]]\n```\n[md](Other%20Note.md#h) and [web](https://x.io/a.md)\n[[#local]]";
        let links = scan_links(src, 0);
        let targets: Vec<&str> = links.iter().map(|l| l.target.as_str()).collect();
        assert_eq!(
            targets,
            vec!["Note One", "folder/Two", "Image.png", "Other Note"]
        );
        assert_eq!(links[1].heading.as_deref(), Some("Part"));
        assert_eq!(links[1].alias.as_deref(), Some("shown"));
        assert!(links[2].embed);
        assert_eq!(&src[links[0].span.0..links[0].span.1], "Note One");
    }

    #[test]
    fn tags_and_headings() {
        let p = parse(
            "# Title\nText #one, (#two/sub) not#three #123 `#code`\n## Second #\n```\n# not heading #nope\n```\n",
        );
        assert_eq!(p.tags, vec!["one", "two/sub"]);
        assert_eq!(p.headings.len(), 2);
        assert_eq!(p.headings[1].text, "Second");
        assert_eq!(p.headings[1].line, 3);
    }

    #[test]
    fn rewrite_keeps_heading_and_alias() {
        let src =
            "---\ntags: [x]\n---\n[[B]] and [[B#Sec|alias]] and [[Other]] `[[B]]` [t](B.md#x)\r\n";
        let out =
            rewrite_links(src, |l| (l.target == "B").then(|| "New Name".to_string())).unwrap();
        assert_eq!(
            out,
            "---\ntags: [x]\n---\n[[New Name]] and [[New Name#Sec|alias]] and [[Other]] `[[B]]` [t](New%20Name.md#x)\r\n"
        );
        assert!(rewrite_links(src, |_| None).is_none());
    }

    #[test]
    fn yaml_scalars_are_quoted_when_needed() {
        assert_eq!(yaml_scalar("Deep Work"), "Deep Work");
        assert_eq!(yaml_scalar("[[Deep Work]]"), "\"[[Deep Work]]\"");
        assert_eq!(yaml_scalar("a: b"), "\"a: b\"");
        assert_eq!(yaml_scalar("true"), "\"true\"");
        assert_eq!(yaml_scalar("2026"), "\"2026\"");
        let block = frontmatter(&[
            ("type", FmValue::Scalar("idea".into())),
            ("tags", FmValue::List(vec!["a".into(), "b c".into()])),
            ("skip", FmValue::Scalar(String::new())),
        ]);
        assert_eq!(block, "---\ntype: idea\ntags: [a, b c]\n---\n");
        let back = parse_frontmatter(&block[4..block.len() - 4]);
        assert_eq!(back.len(), 2);
    }

    #[test]
    fn excerpt_skips_marks() {
        assert_eq!(
            excerpt(
                "---\na: b\n---\n# H\n\n> A **bold** [[link]] line\nnext",
                40
            ),
            "A bold link line next"
        );
    }

    const TYPED: &str = include_str!("../../scripts/sample-vault/Typed properties.md");
    const BROKEN: &str = include_str!("../../scripts/sample-vault/Broken frontmatter.md");
    const TOUR: &str = include_str!("../../scripts/sample-vault/Markdown tour.md");

    #[test]
    fn props_every_type_is_read_from_the_fixture() {
        let p = parse(TYPED);
        assert!(!p.broken);
        let got: Vec<(&str, &PropValue, bool)> = p
            .props
            .iter()
            .map(|p| (p.key.as_str(), &p.value, p.editable))
            .collect();
        let text = |s: &str| PropValue::Text(s.into());
        let list = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let expected = [
            ("type", text("note"), true),
            ("status", text("draft"), true),
            ("summary", text("A text with: a colon"), true),
            (
                "authors",
                PropValue::List(list(&["A. Example", "B. Sample"])),
                true,
            ),
            ("count", PropValue::Number(42.0), true),
            ("ratio", PropValue::Number(0.75), true),
            ("done", PropValue::Checkbox(false), true),
            ("due", PropValue::Date("2026-10-05".into()), true),
            (
                "reviewed",
                PropValue::DateTime("2026-10-05T18:30".into()),
                true,
            ),
            ("source", text("[[Effort]]"), true),
            (
                "aliases",
                PropValue::List(list(&["Property tour", "Typed"])),
                true,
            ),
            (
                "tags",
                PropValue::Tags(list(&["reference", "learning/memory"])),
                true,
            ),
            ("nested", text("  unit: days\n  values: [1, 2, 4]"), false),
            ("empty", text(""), true),
        ];
        assert_eq!(got.len(), expected.len(), "{got:?}");
        for (got, want) in got.iter().zip(&expected) {
            assert_eq!(*got, (want.0, &want.1, want.2));
        }
        assert_eq!(p.aliases(), ["Property tour", "Typed"]);
        assert_eq!(p.tags, ["learning/memory", "reference"]);
    }

    #[test]
    fn props_broken_frontmatter_keeps_type_tags_and_aliases() {
        let p = parse(BROKEN);
        assert!(p.broken);
        assert_eq!(p.note_type().as_deref(), Some("note"));
        assert_eq!(p.tags, ["reference"]);
        assert!(p.props.iter().all(|p| p.key != "title"));
        // A key written twice is not valid YAML either.
        assert!(parse("---\na: 1\na: 2\n---\n").broken);
        // A list is not a set of properties; an empty block is none.
        assert!(parse("---\n- a\n---\n").broken);
        let empty = parse("---\n---\nx");
        assert!(!empty.broken && empty.props.is_empty());
    }

    #[test]
    fn props_values_an_input_cannot_hold_are_not_editable() {
        let p = parse(
            "---\nlong: |\n  one\n  two\nbig: 12345678901234567890\nobjects:\n  - a: 1\nlink: [[A]]\nyear: \"2026\"\nday: 2026-13-40\n---\n",
        );
        let editable: Vec<&str> = p
            .props
            .iter()
            .filter(|p| p.editable)
            .map(|p| p.key.as_str())
            .collect();
        assert_eq!(editable, ["year", "day"], "{:?}", p.props);
        assert!(p.props.iter().all(|p| p.value.kind() == PropType::Text));
    }

    #[test]
    fn anchor_links_carry_heading_block_and_an_escaped_pipe() {
        let p = parse(TOUR);
        let find = |alias: Option<&str>, block: bool| {
            p.links
                .iter()
                .find(|l| l.alias.as_deref() == alias && l.block.is_some() == block)
                .unwrap()
        };
        let table = find(Some("a link"), false);
        assert_eq!(table.target, "Spaced repetition");
        assert_eq!(&TOUR[table.span.0..table.span.1], "Spaced repetition");
        assert!(p.links.iter().all(|l| !l.target.ends_with('\\')));
        assert_eq!(find(None, true).block.as_deref(), Some("interval-rule"));
        assert!(
            p.links
                .iter()
                .any(|l| l.heading.as_deref() == Some("Why it works#Effort"))
        );
        let renamed = rewrite_links("| [[A\\|b]] |\n", |_| Some("C".into())).unwrap();
        assert_eq!(renamed, "| [[C\\|b]] |\n");
        let md = scan_links("[x](N.md#^id)", 0);
        assert_eq!(
            (md[0].block.as_deref(), md[0].heading.as_deref()),
            (Some("id"), None)
        );
    }

    #[test]
    fn anchor_block_ids_are_read_at_line_ends_only() {
        let p = parse("a ^one\n`b ^two`\nx^2\n^[inline note]\n```\n^no\n```\n^three\n## H ^four\n");
        let ids: Vec<(&str, usize)> = p.blocks.iter().map(|(i, l)| (i.as_str(), *l)).collect();
        assert_eq!(ids, [("one", 1), ("three", 8), ("four", 9)]);
        assert_eq!(p.headings[0].text, "H");
    }

    #[test]
    fn tags_are_renamed_in_text_but_not_in_code_or_link_anchors() {
        let src = "---\ntags: [a]\n---\n## Head #a\n#a #a/B (#A) #ab `#a` [x](#a)\n```\n#a\n```\n";
        assert_eq!(
            rewrite_body_tags(src, "a", "c").unwrap(),
            "---\ntags: [a]\n---\n## Head #c\n#c #c/B (#c) #ab `#a` [x](#a)\n```\n#a\n```\n"
        );
        assert_eq!(rewrite_body_tags("#ab only", "a", "c"), None);
        assert_eq!(renamed_tag("#A/b/C", "a/b", "x").as_deref(), Some("x/C"));
        assert_eq!(renamed_tag("ab", "a", "x"), None);
    }
}
