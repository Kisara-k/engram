//! Property line surgery: sets or removes one top-level frontmatter key by replacing only the lines
//! of that key's own value, so that comments, order and quoting elsewhere stay byte for byte. What
//! cannot be edited that way without touching something else is refused. Pure.

use crate::error::{AppError, Result};
use crate::markdown::{self, PropValue, Property};
use serde_norway::{Mapping, Value as Yaml};

/// The note with `key` holding `value`; `None` removes the key. The text comes back unchanged when
/// the note already says that.
pub fn set(src: &str, key: &str, value: Option<PropValue>) -> Result<String> {
    check_key(key)?;
    let value = value.map(|v| tidy(key, v)).transpose()?;
    let (fm, body_start) = markdown::split_frontmatter(src);
    let old = mapping(fm.unwrap_or_default())?;
    let parsed = markdown::parse(src);
    let current = parsed.props.iter().find(|p| p.key == key);
    if let Some(current) = current
        && !current.editable
    {
        return Err(AppError::invalid(format!(
            "\"{key}\" holds a value that cannot be edited here (several lines, a nested value or \
             a very large number). Change it in source mode."
        )));
    }
    match (current, &value) {
        (None, None) => return Ok(src.to_string()),
        (Some(current), Some(wanted)) if same(&current.value, wanted) => {
            return Ok(src.to_string());
        }
        _ => {}
    }

    let bom = if src.starts_with('\u{feff}') { 3 } else { 0 };
    let (out, old_body) = match fm {
        Some(fm) => {
            let start = fm.as_ptr() as usize - src.as_ptr() as usize;
            let block = edit_block(fm, key, current, value.as_ref(), eol_of(&src[..start]))?;
            let out = format!("{}{block}{}", &src[..start], &src[start + fm.len()..]);
            (out, &src[body_start..])
        }
        None => {
            let eol = eol_of(src);
            let block = edit_block("", key, None, value.as_ref(), eol)?;
            let out = format!("{}---{eol}{block}---{eol}{}", &src[..bom], &src[bom..]);
            (out, &src[bom..])
        }
    };
    check(&out, old_body, key, value.as_ref(), old)?;
    Ok(out)
}

fn check_key(key: &str) -> Result<()> {
    if key.is_empty() || key.trim() != key || key.chars().any(char::is_control) {
        return Err(AppError::invalid(
            "A property needs a name on one line, without spaces around it.",
        ));
    }
    Ok(())
}

fn is_listed(key: &str) -> bool {
    ["tags", "tag", "aliases", "alias"]
        .iter()
        .any(|k| key.eq_ignore_ascii_case(k))
}

/// Refuses what a property line cannot hold, and drops the empty tags and aliases that reading
/// would drop anyway.
fn tidy(key: &str, value: PropValue) -> Result<PropValue> {
    let one_line = |s: &str| !s.contains(['\n', '\r']);
    let fits = match &value {
        PropValue::Text(s) | PropValue::Date(s) | PropValue::DateTime(s) => one_line(s),
        PropValue::List(items) | PropValue::Tags(items) => items.iter().all(|s| one_line(s)),
        PropValue::Number(n) => n.is_finite(),
        PropValue::Checkbox(_) => true,
    };
    if !fits {
        return Err(AppError::invalid(format!(
            "\"{key}\" holds one line of text or a finite number."
        )));
    }
    let filled = |mut items: Vec<String>| {
        if is_listed(key) {
            items.retain(|s| !s.is_empty());
        }
        items
    };
    Ok(match value {
        PropValue::List(items) => PropValue::List(filled(items)),
        PropValue::Tags(items) => PropValue::Tags(filled(items)),
        other => other,
    })
}

/// True when `read`, as reading found it, says what `wanted` says.
fn same(read: &PropValue, wanted: &PropValue) -> bool {
    use PropValue::*;
    match (read, wanted) {
        (List(a) | Tags(a), List(b) | Tags(b)) => a == b,
        (Text(a) | Date(a) | DateTime(a), Text(b)) => a == b,
        (read, wanted) => read == wanted,
    }
}

/// The block as a YAML mapping.
fn mapping(fm: &str) -> Result<Mapping> {
    let broken = |why: String| {
        AppError::invalid(format!(
            "The frontmatter of this note is not valid YAML ({why}), so it is left as it is. \
             Correct it in source mode."
        ))
    };
    if fm.trim().is_empty() {
        return Ok(Mapping::new());
    }
    match serde_norway::from_str::<Yaml>(fm) {
        Ok(Yaml::Null) => Ok(Mapping::new()),
        Ok(Yaml::Mapping(map)) => Ok(map),
        Ok(_) => Err(broken("it is not a list of properties".into())),
        Err(e) => Err(broken(e.to_string())),
    }
}

fn scalar_text(value: &Yaml) -> Option<String> {
    match value {
        Yaml::Null => Some(String::new()),
        Yaml::Bool(b) => Some(b.to_string()),
        Yaml::Number(n) => Some(n.to_string()),
        Yaml::String(s) => Some(s.clone()),
        _ => None,
    }
}

fn eol_of(text: &str) -> &'static str {
    match text.find('\n') {
        Some(at) if text[..at].ends_with('\r') => "\r\n",
        _ => "\n",
    }
}

/// Where the value starts on a line that writes `key` at column 0: just after its colon.
fn key_end(line: &str, key: &str) -> Option<usize> {
    if line.starts_with([' ', '\t', '#']) || line.starts_with("- ") {
        return None;
    }
    line.match_indices(':').find_map(|(at, _)| {
        let after = &line[at + 1..];
        let ends_key = after.is_empty() || after.starts_with([' ', '\t', '\r', '\n']);
        let written = ends_key.then(|| serde_norway::from_str::<Yaml>(line[..at].trim_end()))?;
        (scalar_text(&written.ok()?)? == key).then_some(at + 1)
    })
}

/// Follows quotes and brackets across the lines of one value, to tell where it ends and which `#`
/// starts a comment.
struct Scan {
    quote: Option<char>,
    depth: usize,
    /// A quote or bracket here would open a quoted or flow value.
    token_start: bool,
}

impl Scan {
    fn open(&self) -> bool {
        self.quote.is_some() || self.depth > 0
    }

    /// Reads one line; the offset of its comment, when it has one.
    fn line(&mut self, text: &str) -> Option<usize> {
        let mut chars = text.char_indices().peekable();
        let mut spaced = true;
        while let Some((at, c)) = chars.next() {
            match self.quote {
                Some('"') if c == '\\' => {
                    chars.next();
                }
                // `''` inside single quotes is one quote.
                Some('\'') if c == '\'' && chars.peek().is_some_and(|&(_, n)| n == '\'') => {
                    chars.next();
                }
                Some(q) => {
                    if c == q {
                        self.quote = None;
                    }
                }
                None => {
                    if c == '#' && spaced {
                        return Some(at);
                    }
                    if matches!(c, '"' | '\'') && self.token_start {
                        self.quote = Some(c);
                        self.token_start = false;
                    } else if matches!(c, '[' | '{') && (self.token_start || self.depth > 0) {
                        self.depth += 1;
                        self.token_start = true;
                    } else if matches!(c, ']' | '}') && self.depth > 0 {
                        self.depth -= 1;
                        self.token_start = false;
                    } else if c == ',' && self.depth > 0 {
                        self.token_start = true;
                    } else if !c.is_whitespace() {
                        self.token_start = false;
                    }
                }
            }
            spaced = c.is_whitespace();
        }
        None
    }
}

/// The lines one key and its value take up.
struct Entry<'a> {
    first: usize,
    last: usize,
    /// The value written on the key's line, without a comment.
    head: &'a str,
    /// The comment of the key's line with the space before it, or nothing.
    comment: &'a str,
    /// The indent of the value's first `- ` item line.
    items: Option<&'a str>,
}

/// Finds where the value of the key on line `first` ends: never at the next key, so that comments
/// and blank lines after it are not part of it.
fn entry<'a>(lines: &[&'a str], first: usize, colon: usize, key: &str) -> Result<Entry<'a>> {
    let rest = lines[first][colon..].trim_end_matches(['\r', '\n']);
    let mut scan = Scan {
        quote: None,
        depth: 0,
        token_start: true,
    };
    let comment_at = scan.line(rest);
    let value = &rest[..comment_at.unwrap_or(rest.len())];
    let head = value.trim();
    let comment = comment_at.map_or("", |_| &rest[value.trim_end().len()..]);
    let mut out = Entry {
        first,
        last: first,
        head,
        comment,
        items: None,
    };
    let block_scalar = head.starts_with(['|', '>']);
    let mut content_indent = None;
    let mut comment_seen = false;
    // A comment after the opening of a list in brackets is inside it.
    let mut comment_inside = comment_at.is_some() && scan.open();
    let mut first_content = true;
    for (at, raw) in lines.iter().enumerate().skip(first + 1) {
        let line = raw.trim_end();
        let text = line.trim_start();
        if text.is_empty() {
            continue;
        }
        let indent = line.len() - text.len();
        if block_scalar {
            // Everything indented as far as the first line is text, a `#` included.
            if indent == 0 || indent < *content_indent.get_or_insert(indent) {
                break;
            }
            out.last = at;
            continue;
        }
        let item = text == "-" || text.starts_with("- ");
        if !scan.open() {
            if text.starts_with('#') {
                comment_seen = true;
                continue;
            }
            if indent == 0 && !(item && head.is_empty()) {
                break;
            }
            scan.token_start = item || (head.is_empty() && first_content);
        }
        if item && out.items.is_none() && head.is_empty() {
            out.items = Some(&line[..indent]);
        }
        let scanned = text.strip_prefix("- ").unwrap_or(text);
        comment_inside |= scan.line(scanned).is_some() || comment_seen;
        first_content = false;
        out.last = at;
    }
    if scan.open() {
        return Err(AppError::invalid(format!(
            "Where the value of \"{key}\" ends could not be told. Change it in source mode."
        )));
    }
    if comment_inside {
        return Err(AppError::invalid(format!(
            "The value of \"{key}\" has a comment inside it, which a change here would lose. \
             Change it in source mode."
        )));
    }
    Ok(out)
}

/// A string as a YAML scalar that reads back as this string.
fn scalar(s: &str) -> String {
    let plain = markdown::yaml_scalar(s);
    let reads_back = serde_norway::from_str::<Yaml>(&format!("[{plain}]"))
        .is_ok_and(|v| v == Yaml::Sequence(vec![Yaml::String(s.to_string())]));
    if reads_back {
        plain
    } else {
        // A JSON string is a double-quoted YAML scalar.
        serde_json::Value::String(s.to_string()).to_string()
    }
}

fn number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 9e15 {
        format!("{}", n as i64)
    } else {
        serde_norway::to_string(&Yaml::Number(n.into()))
            .map_or_else(|_| n.to_string(), |s| s.trim_end().to_string())
    }
}

/// The lines that write a value, keeping the list style the key had.
fn render(written_key: &str, key: &str, value: &PropValue, old: Option<&Entry>) -> Vec<String> {
    let comment = old.map_or("", |e| e.comment);
    let one = |text: String| {
        let gap = if text.is_empty() { "" } else { " " };
        vec![format!("{written_key}{gap}{text}{comment}")]
    };
    match value {
        PropValue::Text(s) if s.is_empty() => one(String::new()),
        PropValue::Text(s) => one(scalar(s)),
        PropValue::Date(s) | PropValue::DateTime(s) => one(s.clone()),
        PropValue::Number(n) => one(number(*n)),
        PropValue::Checkbox(b) => one(b.to_string()),
        PropValue::List(items) | PropValue::Tags(items) => {
            let flow = old.is_some_and(|e| e.head.starts_with('['));
            // `tags: a` stays one word; a longer list takes the list form.
            let word = old.is_some_and(|e| !e.head.is_empty()) && is_listed(key);
            if items.is_empty() || flow {
                let items: Vec<String> = items.iter().map(|i| scalar(i)).collect();
                one(format!("[{}]", items.join(", ")))
            } else if word && items.len() == 1 {
                one(scalar(&items[0]))
            } else {
                let indent = old.and_then(|e| e.items).unwrap_or("  ");
                std::iter::once(format!("{written_key}{comment}"))
                    .chain(items.iter().map(|i| format!("{indent}- {}", scalar(i))))
                    .collect()
            }
        }
    }
}

/// The frontmatter text (every line ended) with the key set or removed.
fn edit_block(
    fm: &str,
    key: &str,
    current: Option<&Property>,
    value: Option<&PropValue>,
    eol: &str,
) -> Result<String> {
    let lines: Vec<&str> = fm.split_inclusive('\n').collect();
    let joined = |new: Vec<String>, eol: &str| -> String {
        new.into_iter().map(|line| line + eol).collect()
    };
    if current.is_none() {
        // Only a set reaches here; removing a key that is not there changes nothing.
        let new = value.map_or_else(Vec::new, |v| {
            render(&format!("{}:", scalar(key)), key, v, None)
        });
        return Ok(format!("{fm}{}", joined(new, eol)));
    }
    let mut written = lines
        .iter()
        .enumerate()
        .filter_map(|(at, line)| key_end(line, key).map(|colon| (at, colon)));
    let (Some((first, colon)), None) = (written.next(), written.next()) else {
        return Err(AppError::invalid(format!(
            "The line that writes \"{key}\" could not be told apart. Change it in source mode."
        )));
    };
    let old = entry(&lines, first, colon, key)?;
    let eol = eol_of(lines[first]);
    let new = value.map_or_else(Vec::new, |v| {
        render(&lines[first][..colon], key, v, Some(&old))
    });
    Ok(format!(
        "{}{}{}",
        lines[..old.first].concat(),
        joined(new, eol),
        lines[old.last + 1..].concat()
    ))
}

/// Reads the result again: the body and every other key must be as before, and the key must say
/// what was asked.
fn check(
    out: &str,
    old_body: &str,
    key: &str,
    value: Option<&PropValue>,
    mut old: Mapping,
) -> Result<()> {
    let refused = || {
        AppError::invalid(format!(
            "Changing \"{key}\" here would change another part of the note. Change it in source \
             mode."
        ))
    };
    let (Some(fm), body_start) = markdown::split_frontmatter(out) else {
        return Err(refused());
    };
    let mut new = mapping(fm).map_err(|_| refused())?;
    let others = |map: &mut Mapping| {
        map.retain(|k, _| scalar_text(k).as_deref() != Some(key));
    };
    others(&mut old);
    others(&mut new);
    if new != old || &out[body_start..] != old_body {
        return Err(refused());
    }
    let parsed = markdown::parse(out);
    let read = parsed.props.iter().find(|p| p.key == key);
    let says = match (read, value) {
        (None, None) => true,
        (Some(read), Some(wanted)) => read.editable && same(&read.value, wanted),
        _ => false,
    };
    if !says {
        return Err(AppError::invalid(format!(
            "\"{key}\" cannot hold that value."
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TYPED: &str = include_str!("../../scripts/sample-vault/Typed properties.md");
    const BROKEN: &str = include_str!("../../scripts/sample-vault/Broken frontmatter.md");

    fn text(s: &str) -> PropValue {
        PropValue::Text(s.into())
    }

    fn list(items: &[&str]) -> PropValue {
        PropValue::List(items.iter().map(|s| s.to_string()).collect())
    }

    fn put(src: &str, key: &str, value: PropValue) -> String {
        set(src, key, Some(value)).unwrap_or_else(|e| panic!("{key}: {e:?}"))
    }

    fn refused(src: &str, key: &str, value: Option<PropValue>) -> String {
        set(src, key, value).expect_err(src).message
    }

    #[test]
    fn props_set_and_remove_leave_every_other_line() {
        for crlf in [false, true] {
            let src = if crlf {
                format!(
                    "\u{feff}{}",
                    TYPED.replace("\r\n", "\n").replace('\n', "\r\n")
                )
            } else {
                TYPED.replace("\r\n", "\n")
            };
            let eol = if crlf { "\r\n" } else { "\n" };
            let cases = [
                ("status", "status: draft\n", text("done"), "status: done\n"),
                (
                    "authors",
                    "authors:\n  - A. Example\n  - B. Sample\n",
                    list(&["C"]),
                    "authors:\n  - C\n",
                ),
                ("count", "count: 42\n", PropValue::Number(7.0), "count: 7\n"),
                (
                    "ratio",
                    "ratio: 0.75\n",
                    PropValue::Number(-1.5),
                    "ratio: -1.5\n",
                ),
                (
                    "done",
                    "done: false\n",
                    PropValue::Checkbox(true),
                    "done: true\n",
                ),
                (
                    "due",
                    "due: 2026-10-05\n",
                    PropValue::Date("2027-01-31".into()),
                    "due: 2027-01-31\n",
                ),
                (
                    "reviewed",
                    "reviewed: 2026-10-05T18:30\n",
                    PropValue::DateTime("2027-01-31T08:00:05".into()),
                    "reviewed: 2027-01-31T08:00:05\n",
                ),
                (
                    "tags",
                    "tags: [reference, learning/memory]\n",
                    PropValue::Tags(vec!["a".into(), "".into()]),
                    "tags: [a]\n",
                ),
                ("empty", "empty:\n", text("now"), "empty: now\n"),
            ];
            for (key, before, value, after) in cases {
                let (before, after) = (before.replace('\n', eol), after.replace('\n', eol));
                assert_eq!(src.matches(&before).count(), 1, "{key}");
                assert_eq!(put(&src, key, value), src.replace(&before, &after), "{key}");
                assert_eq!(
                    set(&src, key, None).unwrap(),
                    src.replace(&before, ""),
                    "{key}"
                );
            }
            // A new key goes before the closing line.
            let end = format!("empty:{eol}---{eol}");
            assert_eq!(
                put(&src, "added", list(&["x", "y z"])),
                src.replace(
                    &end,
                    &format!("empty:{eol}added:{eol}  - x{eol}  - y z{eol}---{eol}")
                )
            );
            // The same value writes nothing, however it is quoted.
            assert_eq!(put(&src, "summary", text("A text with: a colon")), src);
            assert_eq!(set(&src, "absent", None).unwrap(), src);
        }
    }

    #[test]
    fn props_comments_and_blank_lines_around_a_value_survive() {
        let src = "---\nlist: # why\n- a\n- b\n\n# about next\n  # indented\n\nnext: 1 # one\n---\nBody\n";
        assert_eq!(
            put(src, "list", list(&["c"])),
            "---\nlist: # why\n- c\n\n# about next\n  # indented\n\nnext: 1 # one\n---\nBody\n"
        );
        assert_eq!(
            set(src, "list", None).unwrap(),
            "---\n\n# about next\n  # indented\n\nnext: 1 # one\n---\nBody\n"
        );
        assert_eq!(
            put(src, "next", PropValue::Number(2.0)),
            src.replace("next: 1 # one", "next: 2 # one")
        );
        // A `#` inside quotes is not a comment.
        assert_eq!(
            put("---\na: \"x # y\" # z\n---\n", "a", text("w")),
            "---\na: w # z\n---\n"
        );
        // A comment between the items would be lost.
        for src in [
            "---\nl:\n  - a\n  # between\n  - b\n---\n",
            "---\nl:\n  - a # beside\n---\n",
            "---\nl: [a, # beside\n  b]\n---\n",
        ] {
            assert!(refused(src, "l", Some(list(&["c"]))).contains("comment"));
            assert!(refused(src, "l", None).contains("comment"));
        }
    }

    #[test]
    fn props_values_over_several_lines_are_replaced_whole() {
        for (value, after) in [
            ("[a,\n  b]", "[c]"),
            ("[\"x # ]\",\n  b\n  ]", "[c]"),
            ("\n  [a,\n  b]", "\n  - c"),
            ("\n  - a\n  -\n    b", "\n  - c"),
        ] {
            let src = format!("---\nl: {value}\n# keep\nk: 1\n---\n");
            let want = if after.starts_with('\n') {
                format!("---\nl:{after}\n# keep\nk: 1\n---\n")
            } else {
                format!("---\nl: {after}\n# keep\nk: 1\n---\n")
            };
            assert_eq!(put(&src, "l", list(&["c"])), want);
        }
        // A folded text that reads as one line can be edited.
        let folded = "---\nt: >-\n  one\n  # two\n\n # keep\nk: 1\n---\n";
        assert_eq!(
            put(folded, "t", text("new")),
            "---\nt: new\n\n # keep\nk: 1\n---\n"
        );
        let quoted = "---\nt: \"one\n  two # not a comment\"\n# keep\n---\n";
        assert_eq!(put(quoted, "t", text("new")), "---\nt: new\n# keep\n---\n");
        // A plain value over two lines whose second starts with a quote keeps the comment too.
        let plain = "---\nt: one\n  'two\n# keep\n---\n";
        assert_eq!(put(plain, "t", text("new")), "---\nt: new\n# keep\n---\n");
    }

    #[test]
    fn props_edits_that_would_touch_anything_else_are_refused() {
        assert!(refused(BROKEN, "type", Some(text("x"))).contains("not valid YAML"));
        assert!(refused(BROKEN, "new", None).contains("not valid YAML"));
        let twice = "---\na: 1\na: 2\n---\n";
        assert!(refused(twice, "a", Some(text("x"))).contains("not valid YAML"));
        for key in ["nested", "long", "big"] {
            let src =
                "---\nnested:\n  a: 1\nlong: |\n  one\n  two\nbig: 12345678901234567890\n---\n";
            assert!(refused(src, key, Some(text("x"))).contains("cannot be edited"));
            assert!(refused(src, key, None).contains("cannot be edited"));
        }
        // The line of `b` also stands inside the text of `a`.
        let inside = "---\na: \"x\nb: not this\"\nb: 2\n---\n";
        assert!(refused(inside, "b", Some(text("y"))).contains("source mode"));
        // Removing the anchor would break the alias; changing it would change the other key.
        let anchored = "---\na: &x one\nb: *x\n---\n";
        refused(anchored, "a", None);
        refused(anchored, "a", Some(text("two")));
        refused("---\n{a: 1}\n---\n", "a", Some(text("x")));
        refused("---\n{a: 1}\n---\n", "b", Some(text("x")));
        refused("---\n---\n", " a", Some(text("x")));
        refused("", "a", Some(text("two\nlines")));
        refused("", "a", Some(PropValue::Number(f64::NAN)));
        assert!(refused("", "a", Some(PropValue::Date("soon".into()))).contains("cannot hold"));
        assert!(refused("", "tags", Some(text("a b"))).contains("cannot hold"));
    }

    #[test]
    fn props_block_is_made_for_a_note_without_one() {
        assert_eq!(
            put("Body\n", "status", text("new")),
            "---\nstatus: new\n---\nBody\n"
        );
        assert_eq!(
            put("\u{feff}Body\r\nmore", "n", PropValue::Number(1.0)),
            "\u{feff}---\r\nn: 1\r\n---\r\nBody\r\nmore"
        );
        assert_eq!(put("", "l", list(&[])), "---\nl: []\n---\n");
        assert_eq!(set("Body", "a", None).unwrap(), "Body");
        assert_eq!(put("---\n---\nx", "a", text("b")), "---\na: b\n---\nx");
    }

    #[test]
    fn props_any_one_line_text_reads_back_as_written() {
        for s in [
            "true",
            "null",
            "~",
            "yes",
            "12",
            "0x10",
            "0o7",
            ".inf",
            ".nan",
            "1e5",
            "+1",
            "a: b",
            "a #b",
            "- x",
            "[[A|b]]",
            "'q'",
            "\"q\"",
            "back\\slash",
            " lead",
            "tail ",
            "a\tb",
            "Grüße",
            "{a}",
            "*x",
            "&x",
            "!x",
            "%x",
            "@x",
            ".",
            "...",
            "---",
        ] {
            let out = put("---\nk: 1\n---\n", "k", text(s));
            let read = markdown::parse(&out).props;
            assert_eq!(read[0].value, text(s), "{out}");
            let out = put("", "k", list(&[s, "z"]));
            assert_eq!(
                markdown::parse(&out).props[0].value,
                list(&[s, "z"]),
                "{out}"
            );
            let name = s.trim().replace('\t', " ");
            let out = put("", &name, text("v"));
            assert_eq!(markdown::parse(&out).props[0].key, name, "{out}");
        }
        for n in [0.0, -3.0, 0.1, 1e300, 1.5e-9, 1e16] {
            let out = put("", "n", PropValue::Number(n));
            assert_eq!(
                markdown::parse(&out).props[0].value,
                PropValue::Number(n),
                "{out}"
            );
        }
    }

    #[test]
    fn props_list_style_is_kept() {
        assert_eq!(
            put(
                "---\ntags: a\n---\n",
                "tags",
                PropValue::Tags(vec!["b".into()])
            ),
            "---\ntags: b\n---\n"
        );
        assert_eq!(
            put("---\ntags: a, b\n---\n", "tags", list(&["c", "d"])),
            "---\ntags:\n  - c\n  - d\n---\n"
        );
        assert_eq!(
            put("---\nl: []\n---\n", "l", list(&["a"])),
            "---\nl: [a]\n---\n"
        );
        assert_eq!(
            put("---\n\"my key\" : [a]\n---\n", "my key", list(&["b"])),
            "---\n\"my key\" : [b]\n---\n"
        );
    }
}
