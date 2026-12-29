//! Highlights in Markdown text, written `==text==`: where the shown words of a selection stand in
//! what is written, and the marks put around them or taken off. Pure; no I/O.
//!
//! A selection is known by its letters and digits alone, since everything else may be Markdown.

use crate::markdown;
use std::ops::Range;

/// A run of inline text: a line without its list or quote mark, or a cell of a table.
struct Run {
    at: Range<usize>,
    /// It carries on the paragraph of the line before it.
    continues: bool,
}

/// A stretch that is either marked whole or not at all, with the part of it a reader sees.
struct Atom {
    at: Range<usize>,
    shown: Range<usize>,
}

/// An opening and a closing mark, as `**` and `**`.
struct Pair {
    mark: u8,
    open: Range<usize>,
    close: Range<usize>,
}

#[derive(Default)]
struct Inline {
    atoms: Vec<Atom>,
    pairs: Vec<Pair>,
}

/// How much of a line is list, quote and heading marks.
fn prefix_len(line: &str) -> usize {
    let mut rest = line;
    loop {
        rest = rest.trim_start();
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        let hashes = rest.chars().take_while(|c| *c == '#').count();
        let next = if let Some(next) = rest.strip_prefix('>') {
            next
        } else if ["- ", "* ", "+ "].iter().any(|m| rest.starts_with(m)) {
            &rest[2..]
        } else if digits > 0
            && (rest[digits..].starts_with(". ") || rest[digits..].starts_with(") "))
        {
            &rest[digits + 2..]
        } else if (1..=6).contains(&hashes) && rest[hashes..].starts_with(' ') {
            &rest[hashes..]
        } else if ["[ ] ", "[x] ", "[X] "].iter().any(|m| rest.starts_with(m)) {
            &rest[4..]
        } else if rest.starts_with("[!")
            && let Some(end) = rest.find(']')
        {
            rest[end + 1..].trim_start_matches(['+', '-'])
        } else {
            return line.len() - rest.len();
        };
        rest = next;
    }
}

fn runs(text: &str) -> Vec<Run> {
    let mut out = Vec::new();
    let mut fence: Option<&str> = None;
    let mut offset = 0;
    for raw in text.split_inclusive('\n') {
        let start = offset;
        offset += raw.len();
        let mut line = raw.trim_end();
        let t = line.trim_start();
        if let Some(open) = fence {
            if t.starts_with(open) || (open == "$$" && t.ends_with("$$")) {
                fence = None;
            }
            continue;
        }
        if let Some(open) = ["```", "~~~", "$$"].into_iter().find(|m| t.starts_with(m)) {
            if open != "$$" || t.len() < 4 || !t.ends_with("$$") {
                fence = Some(open);
            }
            continue;
        }
        if let Some(id) = markdown::block_id_of(line) {
            line = line[..line.len() - id.len() - 1].trim_end();
        }
        if t.starts_with('|') {
            if t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) {
                continue;
            }
            let mut from = None;
            for (i, _) in line.match_indices('|') {
                if line[..i].ends_with('\\') {
                    continue;
                }
                if let Some(from) = from {
                    out.push(Run {
                        at: start + from..start + i,
                        continues: false,
                    });
                }
                from = Some(i + 1);
            }
            continue;
        }
        let prefix = prefix_len(line);
        if prefix < line.len() {
            out.push(Run {
                at: start + prefix..start + line.len(),
                continues: prefix == 0,
            });
        }
    }
    out
}

/// The atom that starts at `i`, if one does.
fn atom_at(text: &str, i: usize) -> Option<Atom> {
    let rest = &text[i..];
    let hidden = |len: usize| Atom {
        at: i..i + len,
        shown: i..i,
    };
    let until = |open: &str, close: &str| {
        let inner = rest.strip_prefix(open)?;
        Some(open.len() + inner.find(close)? + close.len())
    };
    if rest.starts_with('`') {
        let ticks = rest.chars().take_while(|c| *c == '`').count();
        let len = until(&rest[..ticks], &rest[..ticks])?;
        return Some(Atom {
            at: i..i + len,
            shown: i + ticks..i + len - ticks,
        });
    }
    if rest.starts_with("![[") {
        return until("![[", "]]").map(hidden);
    }
    if rest.starts_with("[[") {
        let len = until("[[", "]]")?;
        let label = rest[2..len - 2].find('|').map_or(2, |at| at + 3);
        return Some(Atom {
            at: i..i + len,
            shown: i + label..i + len - 2,
        });
    }
    if rest.starts_with("%%") {
        return until("%%", "%%").map(hidden);
    }
    if rest.starts_with('$') && !rest[1..].starts_with([' ', '$']) {
        return until("$", "$").map(hidden);
    }
    if rest.starts_with("[^") {
        let len = until("[^", "]")?;
        return Some(Atom {
            at: i..i + len,
            shown: i + 2..i + len - 1,
        });
    }
    if rest.starts_with('[') || rest.starts_with("![") {
        let open = rest.find('[')? + 1;
        let close = open + rest[open..].find("](")?;
        // `[a] and [b](c)`: the first bracket is only a bracket.
        if rest[open..close].contains(['[', ']']) {
            return None;
        }
        let len = close + rest[close..].find(')')? + 1;
        return Some(match open {
            1 => Atom {
                at: i..i + len,
                shown: i + 1..i + close,
            },
            _ => hidden(len),
        });
    }
    if rest.starts_with('&') {
        let len = until("&", ";")?;
        let name = &rest[1..len - 1];
        return (!name.is_empty()
            && len < 12
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '#'))
        .then(|| hidden(len));
    }
    None
}

fn inline(text: &str) -> Inline {
    let mut out = Inline::default();
    let mut open: Vec<(u8, Range<usize>)> = Vec::new();
    let mut i = 0;
    while let Some(c) = text[i..].chars().next() {
        if c == '\\' {
            i += 1 + text[i + 1..].chars().next().map_or(0, char::len_utf8);
            continue;
        }
        if let Some(atom) = atom_at(text, i) {
            i = atom.at.end;
            out.atoms.push(atom);
            continue;
        }
        if !matches!(c, '*' | '_' | '~' | '=') {
            i += c.len_utf8();
            continue;
        }
        let len = text[i..].chars().take_while(|x| *x == c).count();
        let at = i..i + len;
        i = at.end;
        if c == '=' && len != 2 {
            continue;
        }
        let before = text[..at.start].chars().next_back();
        let after = text[at.end..].chars().next();
        let touches = |x: Option<char>| x.is_some_and(|x| !x.is_whitespace());
        // Inside a word an underscore is a letter like any other.
        let free = |x: Option<char>| c != '_' || !x.is_some_and(char::is_alphanumeric);
        let found = open
            .iter()
            .rposition(|(m, o)| *m == c as u8 && o.len() == len && o.end < at.start);
        if let Some(from) = found.filter(|_| touches(before) && free(after)) {
            out.pairs.push(Pair {
                mark: c as u8,
                open: open[from].1.clone(),
                close: at,
            });
            open.truncate(from);
        } else if touches(after) && free(before) {
            open.push((c as u8, at));
        }
    }
    out
}

/// Every letter and digit a reader sees, with the byte it stands at.
fn letters(text: &str) -> Vec<(usize, char)> {
    let mut out = Vec::new();
    for run in runs(text) {
        let part = &text[run.at.clone()];
        let atoms = inline(part).atoms;
        out.extend(
            part.char_indices()
                .filter(|(i, c)| {
                    c.is_alphanumeric()
                        && !atoms
                            .iter()
                            .any(|a| a.at.contains(i) && !a.shown.contains(i))
                })
                .map(|(i, c)| (run.at.start + i, c)),
        );
    }
    out
}

/// Marks that must not be taken for punctuation of the words.
const SYNTAX: &str = "*_~=`[]$|\\<>%^";

/// Marks the shown words `quote`; of several places, the one with about `near` letters before it.
/// `None` when they are not there, or stand in code or a formula. Marks they touch become one.
pub fn highlight(text: &str, quote: &str, near: usize) -> Option<String> {
    let wanted: Vec<char> = quote.chars().filter(|c| c.is_alphanumeric()).collect();
    let all = letters(text);
    if wanted.is_empty() || all.len() < wanted.len() {
        return None;
    }
    let first = (0..=all.len() - wanted.len())
        .filter(|&i| all[i..].iter().zip(&wanted).all(|((_, a), b)| a == b))
        .min_by_key(|i| i.abs_diff(near))?;
    let last = all[first + wanted.len() - 1];
    let mut range = all[first].0..last.0 + last.1.len_utf8();
    // Punctuation the selection holds at its ends.
    let edge = |c: &char| !c.is_alphanumeric() && !c.is_whitespace() && !SYNTAX.contains(*c);
    let trimmed = quote.trim();
    let tail = trimmed.rfind(char::is_alphanumeric)?;
    let tail = &trimmed[tail..];
    for c in tail.chars().skip(1).take_while(edge) {
        if text[range.end..].starts_with(c) {
            range.end += c.len_utf8();
        }
    }
    let head = &trimmed[..trimmed.find(char::is_alphanumeric)?];
    for c in head.chars().rev().take_while(edge) {
        if text[..range.start].ends_with(c) {
            range.start -= c.len_utf8();
        }
    }

    let mut out = text.to_string();
    let mut marked = false;
    for run in runs(text).into_iter().rev() {
        let (from, to) = (range.start.max(run.at.start), range.end.min(run.at.end));
        if from >= to {
            continue;
        }
        let part = &text[run.at.clone()];
        let piece = &text[from..to];
        if !piece.contains(char::is_alphanumeric) {
            continue;
        }
        let from = from + piece.len() - piece.trim_start().len() - run.at.start;
        let to = to - (piece.len() - piece.trim_end().len()) - run.at.start;
        out.replace_range(run.at.clone(), &marked_run(part, from..to)?);
        marked = true;
    }
    // The words themselves never change.
    let kept = letters(&out).into_iter().map(|(_, c)| c);
    (marked && kept.eq(all.into_iter().map(|(_, c)| c))).then_some(out)
}

fn marked_run(text: &str, mut at: Range<usize>) -> Option<String> {
    let inline = inline(text);
    loop {
        let before = at.clone();
        let mut take = |whole: Range<usize>| {
            at.start = at.start.min(whole.start);
            at.end = at.end.max(whole.end);
        };
        for atom in &inline.atoms {
            if before.start < atom.at.end && atom.at.start < before.end {
                take(atom.at.clone());
            }
        }
        for pair in &inline.pairs {
            let whole = pair.open.start..pair.close.end;
            let inside = before.start >= pair.open.end && before.end <= pair.close.start;
            let apart = before.end <= whole.start || before.start >= whole.end;
            let touches = before.end >= whole.start && before.start <= whole.end;
            if if pair.mark == b'=' {
                touches
            } else {
                !inside && !apart
            } {
                take(whole);
            }
        }
        if at == before {
            break;
        }
    }
    if text[..at.start].ends_with('=') || text[at.end..].starts_with('=') {
        return None;
    }
    let mut words = text[at.clone()].to_string();
    for mark in highlight_marks(&inline).into_iter().rev() {
        if at.contains(&mark.start) {
            words.replace_range(mark.start - at.start..mark.end - at.start, "");
        }
    }
    Some(format!(
        "{}=={words}=={}",
        &text[..at.start],
        &text[at.end..]
    ))
}

/// The `==` of a run, in order.
fn highlight_marks(inline: &Inline) -> Vec<Range<usize>> {
    let mut out: Vec<Range<usize>> = inline
        .pairs
        .iter()
        .filter(|p| p.mark == b'=')
        .flat_map(|p| [p.open.clone(), p.close.clone()])
        .collect();
    out.sort_by_key(|r| r.start);
    out
}

/// The text without the highlight the letter number `near` stands in. One that goes on over the
/// lines of a paragraph goes whole. `None` when there is none.
pub fn without_highlight_at(text: &str, near: usize) -> Option<String> {
    let letter = letters(text).get(near)?.0;
    let runs = runs(text);
    let marks = |run: &Run| -> Vec<(Range<usize>, Range<usize>)> {
        let shift = |r: &Range<usize>| r.start + run.at.start..r.end + run.at.start;
        inline(&text[run.at.clone()])
            .pairs
            .iter()
            .filter(|p| p.mark == b'=')
            .map(|p| (shift(&p.open), shift(&p.close)))
            .collect()
    };
    let here = runs.iter().position(|r| r.at.contains(&letter))?;
    let found = marks(&runs[here])
        .into_iter()
        .find(|(open, close)| (open.start..close.end).contains(&letter))?;
    let mut gone = vec![found.clone()];
    let mut at = here;
    let mut now = found.clone();
    while now.1.end == runs[at].at.end
        && let Some(run) = runs.get(at + 1).filter(|r| r.continues)
        && let Some(next) = marks(run).into_iter().find(|m| m.0.start == run.at.start)
    {
        gone.push(next.clone());
        (now, at) = (next, at + 1);
    }
    (now, at) = (found, here);
    while at > 0
        && runs[at].continues
        && now.0.start == runs[at].at.start
        && let Some(before) = marks(&runs[at - 1])
            .into_iter()
            .find(|m| m.1.end == runs[at - 1].at.end)
    {
        gone.push(before.clone());
        (now, at) = (before, at - 1);
    }
    let mut cuts: Vec<Range<usize>> = gone.into_iter().flat_map(|(a, b)| [a, b]).collect();
    cuts.sort_by_key(|r| r.start);
    let mut out = text.to_string();
    for cut in cuts.into_iter().rev() {
        out.replace_range(cut, "");
    }
    Some(out)
}

/// The text as it was before anything in it was highlighted.
pub fn without_highlights(text: &str) -> String {
    let mut out = text.to_string();
    for run in runs(text).into_iter().rev() {
        for mark in highlight_marks(&inline(&text[run.at.clone()]))
            .into_iter()
            .rev()
        {
            out.replace_range(run.at.start + mark.start..run.at.start + mark.end, "");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marked(text: &str, quote: &str) -> String {
        highlight(text, quote, 0).unwrap_or_else(|| panic!("not marked: {quote}"))
    }

    #[test]
    fn marks_go_around_the_shown_words_and_come_off_again() {
        for (text, quote, want) in [
            ("One two three. ^p1", "two three.", "One ==two three.== ^p1"),
            // Emphasis that is cut is taken whole; inside it the mark stays inside.
            (
                "A **bold word** here",
                "word here",
                "A ==**bold word** here==",
            ),
            ("A **bold word** here", "word", "A **bold ==word==** here"),
            // Links and code go whole, whatever stands behind them.
            (
                "See [the talk](https://e.com/a1) now",
                "talk",
                "See ==[the talk](https://e.com/a1)== now",
            ),
            (
                "See [[Note|the note]] now",
                "the note now",
                "See ==[[Note|the note]] now==",
            ),
            ("Run `a == b` twice", "b twice", "Run ==`a == b` twice=="),
            // Each line, item and cell has marks of its own.
            (
                "one two\nthree four ^p2",
                "two three",
                "one ==two==\n==three== four ^p2",
            ),
            (
                "- first one\n- second one",
                "one second",
                "- first ==one==\n- ==second== one",
            ),
            ("> said so", "said", "> ==said== so"),
            (
                "| a1 | b2 |\n|---|---|\n| c3 | d4 |",
                "d4",
                "| a1 | b2 |\n|---|---|\n| c3 | ==d4== |",
            ),
            ("Größe über alles", "über", "Größe ==über== alles"),
            (
                "He said (quietly) so",
                "(quietly)",
                "He said ==(quietly)== so",
            ),
        ] {
            assert_eq!(marked(text, quote), want);
            assert_eq!(without_highlights(want), text);
        }
    }

    #[test]
    fn marks_that_touch_become_one() {
        let once = marked("one two three four", "two three");
        assert_eq!(once, "one ==two three== four");
        assert_eq!(marked(&once, "three four"), "one ==two three four==");
        assert_eq!(
            marked(&once, "one two three four"),
            "==one two three four=="
        );
        assert_eq!(marked(&once, "three"), once);
        assert_eq!(marked("==foo==bar", "bar"), "==foobar==");
    }

    #[test]
    fn marks_the_place_that_was_meant() {
        let text = "the cat and the dog and the bird";
        assert_eq!(
            highlight(text, "the", 9).unwrap(),
            "the cat and ==the== dog and the bird"
        );
        assert!(highlight(text, "the fish", 0).is_none());
        assert!(highlight(text, " ... ", 0).is_none());
        assert!(highlight("```\nlet a = 1;\n```", "let a", 0).is_none());
        assert!(highlight("$$\nx = 1\n$$", "x", 0).is_none());
        assert!(highlight("so $x^2$ is", "so x2 is", 0).is_none());
        assert!(highlight("![[picture one.png]]", "picture", 0).is_none());
    }

    #[test]
    fn marks_come_off_whole_and_alone() {
        let text = "a ==one==\n==two== and ==three==";
        // "a", "one": the letter 1 is in the first, which goes on in the second line.
        assert_eq!(
            without_highlight_at(text, 1).unwrap(),
            "a one\ntwo and ==three=="
        );
        assert_eq!(
            without_highlight_at(text, 4).unwrap(),
            "a one\ntwo and ==three=="
        );
        assert_eq!(
            without_highlight_at(text, 10).unwrap(),
            "a ==one==\n==two== and three"
        );
        assert!(without_highlight_at(text, 0).is_none());
        assert!(without_highlight_at(text, 99).is_none());
        // Two items are two highlights.
        assert_eq!(
            without_highlight_at("- ==a==\n- ==b==", 0).unwrap(),
            "- a\n- ==b=="
        );
    }

    #[test]
    fn marks_leave_equals_signs_of_the_text_alone() {
        for text in [
            "if a == b and c == d",
            "`==x==`",
            "```\n==x==\n```",
            "a === b",
        ] {
            assert_eq!(without_highlights(text), text);
        }
    }
}
