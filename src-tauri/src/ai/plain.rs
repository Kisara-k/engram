//! Headings and tables that a text lost when it was copied out of a rendered page, a chat answer
//! above all: a table arrives as lines with tabs, a heading as a bare numbered line. Only marks and
//! blank lines are added; no word is changed, moved or left out. Pure; no I/O.

use std::borrow::Cow;

/// A numbered line longer than this is a list item, not a heading.
const HEADING_CHARS: usize = 100;
/// A text with a line longer than this is not wrapped by hand: each of its lines is a paragraph.
const PARAGRAPH_CHARS: usize = 140;

/// The text as Markdown.
pub fn to_markdown(text: &str) -> Cow<'_, str> {
    let lines: Vec<&str> = text.lines().collect();
    let code = fenced(&lines);
    let levels = headings(&lines, &code);
    let flat = levels.iter().any(Option::is_some);
    let paragraphs = flat && lines.iter().any(|l| l.chars().count() > PARAGRAPH_CHARS);
    if !flat && !lines.iter().any(|l| l.contains('\t')) {
        return Cow::Borrowed(text);
    }
    let mut out: Vec<String> = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        let rows = if code[at] {
            0
        } else {
            table_rows(&lines[at..])
        };
        if rows > 0 {
            apart(&mut out);
            for (i, row) in lines[at..at + rows].iter().enumerate() {
                let cells: Vec<String> = row
                    .split('\t')
                    .map(|c| c.trim().replace('|', "\\|"))
                    .collect();
                out.push(format!("| {} |", cells.join(" | ")));
                if i == 0 {
                    out.push(format!("|{}", " --- |".repeat(cells.len())));
                }
            }
            out.push(String::new());
            at += rows;
            continue;
        }
        if let Some(level) = levels[at] {
            apart(&mut out);
            out.push(format!("{} {}", "#".repeat(level), line.trim()));
            out.push(String::new());
        } else {
            let plain =
                |l: &str| !l.trim().is_empty() && !l.starts_with([' ', '\t']) && !is_item(l);
            if paragraphs && !code[at] && plain(line) && at > 0 && !code[at - 1] {
                apart(&mut out);
            }
            out.push(line.to_string());
        }
        at += 1;
    }
    let mut text = out.join("\n");
    text.push('\n');
    Cow::Owned(text)
}

/// Ends the block before with a blank line.
fn apart(out: &mut Vec<String>) {
    if out.last().is_some_and(|l| !l.trim().is_empty()) {
        out.push(String::new());
    }
}

/// Which lines belong to a fenced code block, the fences included.
fn fenced(lines: &[&str]) -> Vec<bool> {
    let mut inside = false;
    lines
        .iter()
        .map(|l| {
            let fence = l.trim_start().starts_with("```");
            let code = inside || fence;
            inside ^= fence;
            code
        })
        .collect()
}

/// How many lines from the first on are rows of one table: two or more with equally many tabs. A
/// line that starts with a tab is indented, not a row.
fn table_rows(lines: &[&str]) -> usize {
    let tabs = |l: &str| match l.starts_with('\t') {
        true => 0,
        false => l.trim_end_matches(['\r', '\n']).matches('\t').count(),
    };
    let columns = tabs(lines[0]);
    let rows = lines.iter().take_while(|l| tabs(l) == columns).count();
    if columns > 0 && rows > 1 { rows } else { 0 }
}

/// The number and words of a `3. Words` line.
fn numbered(line: &str) -> Option<(u32, &str)> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    let rest = line.get(digits..)?;
    let words = rest
        .strip_prefix(". ")
        .or_else(|| rest.strip_prefix(") "))?;
    Some((line[..digits].parse().ok()?, words.trim()))
}

fn is_bullet(line: &str) -> bool {
    ["- ", "* ", "+ ", "• "]
        .iter()
        .any(|mark| line.trim_start().starts_with(mark))
}

fn is_item(line: &str) -> bool {
    is_bullet(line) || numbered(line.trim_start()).is_some()
}

/// A line short enough for a heading that does not end like a sentence or a lead-in.
fn like_heading(words: &str) -> bool {
    !words.is_empty()
        && words.chars().count() <= HEADING_CHARS
        && !words.ends_with(['.', ':', ';', ','])
}

/// The heading level of every line that is one, for a text without Markdown headings of its own.
/// A numbered line with text between it and the next numbered line is a heading, unlike the items
/// of a list; the numbers tell a heading from one below it. Among such headings a short line right
/// before a list, after another list or a table, is one too.
fn headings(lines: &[&str], code: &[bool]) -> Vec<Option<usize>> {
    let mut levels = vec![None; lines.len()];
    let marked = |l: &str| l.starts_with('#') && l.trim_start_matches('#').starts_with(' ');
    if (0..lines.len()).any(|i| !code[i] && marked(lines[i])) {
        return levels;
    }
    let filled: Vec<usize> = (0..lines.len())
        .filter(|i| !lines[*i].trim().is_empty())
        .collect();
    // The last number seen at the first and the second level.
    let (mut outer, mut inner) = (0, 0);
    let mut found = 0;
    for (k, &i) in filled.iter().enumerate() {
        let near = |k: Option<usize>| k.and_then(|k| filled.get(k)).map(|&j| lines[j]);
        let (before, after) = (near(k.checked_sub(1)), near(Some(k + 1)));
        let alone = |l: Option<&str>| l.is_none_or(|l| numbered(l).is_none());
        let Some((n, words)) = numbered(lines[i]).filter(|(_, w)| !code[i] && like_heading(w))
        else {
            continue;
        };
        // Two headings may follow each other when the second starts a level.
        let follows = alone(before) || (n == 1 && k > 0 && levels[filled[k - 1]].is_some());
        let leads = after.is_some_and(|l| numbered(l).is_none_or(|(next, _)| n > 1 && next == 1));
        if words.is_empty() || !follows || !leads {
            continue;
        }
        levels[i] = if inner > 0 && n == inner + 1 {
            inner = n;
            Some(3)
        } else if n == outer + 1 {
            (outer, inner) = (n, 0);
            Some(2)
        } else if n == 1 {
            inner = 1;
            Some(3)
        } else {
            continue;
        };
        found += 1;
    }
    if found < 2 {
        return vec![None; lines.len()];
    }
    for w in filled.windows(3) {
        let [before, i, after] = [w[0], w[1], w[2]];
        let line = lines[i].trim();
        if !code[i]
            && levels[i].is_none()
            && levels[before].is_none()
            && (is_item(lines[before]) || lines[before].contains('\t'))
            && !is_item(line)
            && !line.contains('\t')
            && is_bullet(lines[after])
            && like_heading(line)
        {
            levels[i] = Some(3);
        }
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: &str = "Every line of a chat answer is a paragraph of its own once it is copied, so a line this long shows that nobody wrapped the text by hand anywhere in it.";

    #[test]
    fn plain_text_from_a_chat_gets_its_headings_and_tables_back() {
        let text = format!(
            "Three things matter:\n- light\n- timing\n1. Best tools\nRanked by use.\n1. First tool\n{LONG}\nMore of it.\n2. Second tool\nName\tUse\nshader\tAura | glow\nLimit: none.\n2. When to use them?\nApproach\tResult\nNone\tFast\nWhen it is better\n- often\n- always\nWhen it is not\n- rarely\nThe steps are:\n- one\n3. Test\nFive setups:\n1. No tools\n2. One tool\n"
        );
        let expected = format!(
            "Three things matter:\n- light\n- timing\n\n## 1. Best tools\n\nRanked by use.\n\n### 1. First tool\n\n{LONG}\n\nMore of it.\n\n### 2. Second tool\n\n| Name | Use |\n| --- | --- |\n| shader | Aura \\| glow |\n\nLimit: none.\n\n## 2. When to use them?\n\n| Approach | Result |\n| --- | --- |\n| None | Fast |\n\n### When it is better\n\n- often\n- always\n\n### When it is not\n\n- rarely\n\nThe steps are:\n- one\n\n## 3. Test\n\nFive setups:\n1. No tools\n2. One tool\n"
        );
        assert_eq!(to_markdown(&text), expected);
        // Done twice changes nothing more.
        assert_eq!(to_markdown(&expected), expected);
    }

    #[test]
    fn plain_text_that_has_its_form_stays_as_it_is() {
        for text in [
            "Just words.\nOn two lines.\n",
            "1. One\n2. Two\n3. Three\n",
            "1. One\n\n2. Two\n\nThe end.",
            "# Title\n\n1. First\ntext\n2. Second\ntext\n",
            "```\na\tb\nc\td\n```\n",
            "\tindented\n\tcode\n",
            "one\ttab only\n",
        ] {
            assert_eq!(to_markdown(text).trim_end(), text.trim_end());
        }
    }
}
