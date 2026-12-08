//! Pure Markdown reading: frontmatter, wikilinks, tags, headings. No I/O.
//!
//! One scanner (`scan_links`) finds links for both indexing and rewriting, so the two can never
//! disagree about what counts as a link. Links inside fenced code and inline code are not links.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Link {
    /// Target note as written, without heading or alias.
    pub target: String,
    pub heading: Option<String>,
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

#[derive(Debug, Clone, Default)]
pub struct Parsed {
    pub fields: Vec<(String, FmValue)>,
    pub links: Vec<Link>,
    pub tags: Vec<String>,
    pub headings: Vec<Heading>,
    /// Byte offset where the body starts (after the frontmatter block).
    #[cfg_attr(not(test), allow(dead_code))]
    pub body_start: usize,
}

impl Parsed {
    pub fn scalar(&self, key: &str) -> Option<&str> {
        self.fields.iter().find_map(|(k, v)| match v {
            FmValue::Scalar(s) if k.eq_ignore_ascii_case(key) && !s.is_empty() => Some(s.as_str()),
            _ => None,
        })
    }

    pub fn list(&self, key: &str) -> Vec<String> {
        self.fields
            .iter()
            .filter(|(k, _)| k.eq_ignore_ascii_case(key))
            .flat_map(|(_, v)| match v {
                FmValue::List(items) => items.clone(),
                FmValue::Scalar(s) => s.split([',', ' ']).map(str::to_string).collect(),
            })
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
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
                            Some((t, a)) => (t, Some(a.trim().to_string())),
                            None => (inner, None),
                        };
                        let (target, heading) = match target_part.split_once('#') {
                            Some((t, h)) => (t, Some(h.trim().to_string())),
                            None => (target_part, None),
                        };
                        if !target.trim().is_empty() {
                            let lead = target.len() - target.trim_start().len();
                            let start = base + i + 2 + lead;
                            links.push(Link {
                                target: target.trim().to_string(),
                                heading,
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
                        links.push(Link {
                            target: decoded[..decoded.len() - 3].to_string(),
                            heading: url.split_once('#').map(|(_, h)| h.to_string()),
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

pub fn parse(src: &str) -> Parsed {
    let (fm, body_start) = split_frontmatter(src);
    let fields = fm.map(parse_frontmatter).unwrap_or_default();
    let mut parsed = Parsed {
        fields,
        body_start,
        ..Default::default()
    };
    parsed.links = scan_links(src, body_start);

    let mut tags: Vec<String> = parsed
        .list("tags")
        .iter()
        .chain(parsed.list("tag").iter())
        .map(|t| clean_tag(t))
        .collect();
    let mut headings = Vec::new();
    for_body_lines(src, body_start, |line_no, _, line, in_fence| {
        if in_fence {
            return;
        }
        let t = line.trim_start();
        let level = t.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&level) && t[level..].starts_with(' ') {
            headings.push(Heading {
                level: level as u8,
                text: t[level..].trim().trim_end_matches('#').trim().to_string(),
                line: line_no,
            });
            return;
        }
        let chars: Vec<char> = line.chars().collect();
        let mut in_code = false;
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '`' {
                in_code = !in_code;
            } else if chars[i] == '#'
                && !in_code
                && (i == 0 || chars[i - 1].is_whitespace() || chars[i - 1] == '(')
            {
                let tag: String = chars[i + 1..]
                    .iter()
                    .take_while(|c| is_tag_char(**c))
                    .collect();
                if !tag.is_empty() && tag.chars().any(|c| !c.is_ascii_digit()) {
                    tags.push(clean_tag(&tag));
                    i += tag.chars().count();
                }
            }
            i += 1;
        }
    });
    tags.retain(|t| !t.is_empty());
    tags.sort();
    tags.dedup();
    parsed.tags = tags;
    parsed.headings = headings;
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
    fn frontmatter_forms() {
        let src = "---\ntype: idea\ntags: [alpha, \"two words\", '#Beta']\naliases:\n  - First Alias\n  - \"Second: one\"\nsource: \"[[Deep Work]]\"\nempty:\n---\nBody #inline and [[Link]]\n";
        let p = parse(src);
        assert_eq!(p.scalar("type"), Some("idea"));
        assert_eq!(p.list("aliases"), vec!["First Alias", "Second: one"]);
        assert_eq!(p.scalar("source"), Some("[[Deep Work]]"));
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
}
