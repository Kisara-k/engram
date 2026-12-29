//! The list lines of an idea note that hold action steps and evidence, in their one written form.
//! Pure; no I/O.
//!
//! - `- Text (planned, from the source) [[Study (text)#^p12|passage]]`
//! - `- Study: Text [[Study (text)#^p14|passage]]`
//! - `- My experience: It worked: Text of the step. What the owner saw. (2026-12-29)`
//!
//! Every trailing part is optional: a line written by hand without them is a step or a piece of
//! evidence too.

use serde::{Deserialize, Serialize};

/// Where a step stands. A line that says nothing is suggested.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepState {
    #[default]
    Suggested,
    Planned,
    Done,
    Dropped,
}

/// Who a step comes from. A line that says nothing has no stated origin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepOrigin {
    Source,
    Engram,
    Mine,
}

const STATES: [(StepState, &str); 4] = [
    (StepState::Suggested, "suggested"),
    (StepState::Planned, "planned"),
    (StepState::Done, "done"),
    (StepState::Dropped, "dropped"),
];
const ORIGINS: [(StepOrigin, &str); 3] = [
    (StepOrigin::Source, "from the source"),
    (StepOrigin::Engram, "from Engram"),
    (StepOrigin::Mine, "mine"),
];

/// What a piece of evidence is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EvidenceKind {
    Study,
    Figure,
    Example,
    Quote,
    Reference,
    /// What came of a step the owner tried: their own, never a source's.
    Experience,
}

impl EvidenceKind {
    pub const ALL: [EvidenceKind; 6] = [
        EvidenceKind::Study,
        EvidenceKind::Figure,
        EvidenceKind::Example,
        EvidenceKind::Quote,
        EvidenceKind::Reference,
        EvidenceKind::Experience,
    ];

    /// As written before the colon.
    pub fn label(self) -> &'static str {
        match self {
            EvidenceKind::Study => "Study",
            EvidenceKind::Figure => "Figure",
            EvidenceKind::Example => "Example",
            EvidenceKind::Quote => "Quote",
            EvidenceKind::Reference => "Reference",
            EvidenceKind::Experience => "My experience",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ActionStep {
    pub text: String,
    pub state: StepState,
    pub origin: Option<StepOrigin>,
    /// What the passage link names, as `Study (text)#^p12`.
    pub passage: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Evidence {
    /// `None` for a line written by hand that names no kind.
    pub kind: Option<EvidenceKind>,
    pub text: String,
    pub passage: Option<String>,
}

/// The parts of a list line around its content: indent and marker before, a block id after. Both
/// are kept when the line is written again.
fn list_item(line: &str) -> Option<(&str, &str, &str)> {
    let indent = line.len() - line.trim_start().len();
    let rest = &line[indent..];
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let marker = match rest.as_bytes().get(digits) {
        Some(b'-' | b'*' | b'+') if digits == 0 => 1,
        Some(b'.' | b')') if digits > 0 => digits + 1,
        _ => return None,
    };
    let after = &rest[marker..];
    if !after.starts_with([' ', '\t']) {
        return None;
    }
    let text = after.trim_start();
    let prefix = &line[..line.len() - text.len()];
    let mut content = text.trim_end();
    let mut id = "";
    if let Some(at) = content.rfind(" ^")
        && content[at + 2..]
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
        && at + 2 < content.len()
    {
        id = &content[at..];
        content = content[..at].trim_end();
    }
    Some((prefix, content, id))
}

/// Takes a trailing `[[...|passage]]` off a line.
fn take_passage(content: &str) -> (&str, Option<String>) {
    let found = content.strip_suffix("]]").and_then(|open| {
        let at = open.rfind("[[")?;
        let (target, label) = open[at + 2..].split_once('|')?;
        let separate = at == 0 || open[..at].ends_with(char::is_whitespace);
        (separate && label.trim().eq_ignore_ascii_case("passage") && !target.trim().is_empty())
            .then(|| (open[..at].trim_end(), target.trim().to_string()))
    });
    match found {
        Some((rest, target)) => (rest, Some(target)),
        None => (content, None),
    }
}

/// Takes a trailing `(...)` off a step when every word in it is of the fixed vocabulary.
fn take_marks(content: &str) -> (&str, Option<StepState>, Option<StepOrigin>) {
    let whole = (content, None, None);
    let Some(open) = content.strip_suffix(')') else {
        return whole;
    };
    let Some(at) = open.rfind('(') else {
        return whole;
    };
    if at > 0 && !open[..at].ends_with(char::is_whitespace) {
        return whole;
    }
    let (mut state, mut origin) = (None, None);
    for word in open[at + 1..].split(',').map(str::trim) {
        let as_state = STATES.iter().find(|(_, w)| w.eq_ignore_ascii_case(word));
        let as_origin = ORIGINS.iter().find(|(_, w)| w.eq_ignore_ascii_case(word));
        match (as_state, as_origin) {
            (Some((s, _)), _) if state.is_none() => state = Some(*s),
            (_, Some((o, _))) if origin.is_none() => origin = Some(*o),
            _ => return whole,
        }
    }
    (open[..at].trim_end(), state, origin)
}

/// A list line under `## Action steps`.
pub fn read_step(line: &str) -> Option<ActionStep> {
    let (_, content, _) = list_item(line)?;
    let (content, passage) = take_passage(content);
    let (text, state, origin) = take_marks(content);
    (!text.is_empty()).then(|| ActionStep {
        text: text.to_string(),
        state: state.unwrap_or_default(),
        origin,
        passage,
    })
}

/// A list line under `## Evidence`.
pub fn read_evidence(line: &str) -> Option<Evidence> {
    let (_, content, _) = list_item(line)?;
    let (content, passage) = take_passage(content);
    let named = content.split_once(':').and_then(|(label, rest)| {
        let kind = EvidenceKind::ALL
            .into_iter()
            .find(|k| k.label().eq_ignore_ascii_case(label.trim()))?;
        Some((kind, rest.trim()))
    });
    let (kind, text) = match named {
        Some((kind, text)) => (Some(kind), text),
        None => (None, content),
    };
    (!text.is_empty()).then(|| Evidence {
        kind,
        text: text.to_string(),
        passage,
    })
}

/// What a text of a line may hold: one line, without a link that would read as its passage.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn passage_suffix(passage: Option<&str>) -> String {
    passage.map_or_else(String::new, |to| format!(" [[{to}|passage]]"))
}

fn step_content(step: &ActionStep) -> String {
    let mut marks: Vec<&str> = Vec::new();
    // "Suggested" is what a line without it says.
    if step.state != StepState::Suggested {
        marks.extend(
            STATES
                .iter()
                .find(|(s, _)| *s == step.state)
                .map(|(_, w)| *w),
        );
    }
    marks.extend(
        step.origin
            .and_then(|o| ORIGINS.iter().find(|(x, _)| *x == o))
            .map(|(_, w)| *w),
    );
    let marks = if marks.is_empty() {
        String::new()
    } else {
        format!(" ({})", marks.join(", "))
    };
    format!(
        "{}{marks}{}",
        one_line(&step.text),
        passage_suffix(step.passage.as_deref())
    )
}

pub fn write_step(step: &ActionStep) -> String {
    format!("- {}", step_content(step))
}

/// A step's line with its parts replaced, keeping its indent, marker and block id.
pub fn rewrite_step(line: &str, step: &ActionStep) -> Option<String> {
    let (prefix, _, id) = list_item(line)?;
    Some(format!("{prefix}{}{id}", step_content(step)))
}

/// What came of a step, as evidence of the owner's own. The day ends the line, so nothing the owner
/// types can read as a passage of a source.
pub fn experience(step: &str, worked: bool, said: &str, day: &str) -> Evidence {
    let ended = |text: &str| {
        let text = one_line(text);
        match text.ends_with(['.', '!', '?']) || text.is_empty() {
            true => text,
            false => format!("{text}."),
        }
    };
    let outcome = if worked {
        "It worked"
    } else {
        "It did not work"
    };
    let said = ended(said);
    let gap = if said.is_empty() { "" } else { " " };
    Evidence {
        kind: Some(EvidenceKind::Experience),
        text: format!("{outcome}: {}{gap}{said} ({day})", ended(step)),
        passage: None,
    }
}

pub fn write_evidence(evidence: &Evidence) -> String {
    let kind = evidence
        .kind
        .map_or_else(String::new, |k| format!("{}: ", k.label()));
    format!(
        "- {kind}{}{}",
        one_line(&evidence.text),
        passage_suffix(evidence.passage.as_deref())
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(
        text: &str,
        state: StepState,
        origin: Option<StepOrigin>,
        passage: Option<&str>,
    ) -> Option<ActionStep> {
        Some(ActionStep {
            text: text.into(),
            state,
            origin,
            passage: passage.map(str::to_string),
        })
    }

    #[test]
    fn knowledge_action_step_lines_have_a_fixed_form_and_every_part_is_optional() {
        use StepOrigin::{Engram, Mine, Source};
        use StepState::{Done, Dropped, Planned, Suggested};
        let line = "- Space the reviews (planned, from the source) [[Study (text)#^p12|passage]]";
        let read = read_step(line);
        assert_eq!(
            read,
            step(
                "Space the reviews",
                Planned,
                Some(Source),
                Some("Study (text)#^p12")
            )
        );
        assert_eq!(write_step(&read.unwrap()), line);
        assert_eq!(
            read_step("* Call once a week"),
            step("Call once a week", Suggested, None, None)
        );
        assert_eq!(
            read_step("1. Try it (Done, mine) ^a1"),
            step("Try it", Done, Some(Mine), None)
        );
        assert_eq!(
            read_step("- Ask first (from Engram)"),
            step("Ask first", Suggested, Some(Engram), None)
        );
        assert_eq!(
            read_step("- Old (dropped)"),
            step("Old", Dropped, None, None)
        );
        // Words outside the vocabulary are part of the step, as is an ordinary link.
        for text in [
            "Walk daily (after lunch)",
            "Walk daily (done, after lunch)",
            "Walk daily (done, planned)",
            "Read [[Deep Work]]",
            "Call f(mine)",
        ] {
            assert_eq!(
                read_step(&format!("- {text}")),
                step(text, Suggested, None, None),
                "{text}"
            );
        }
        for not in ["Space the reviews", "- ", "- (done)", "-no space"] {
            assert_eq!(read_step(not), None, "{not}");
        }
        let done = ActionStep {
            text: "Try it".into(),
            state: Done,
            origin: Some(Mine),
            passage: None,
        };
        assert_eq!(
            rewrite_step("  2) Try it (mine) ^a1", &done),
            Some("  2) Try it (done, mine) ^a1".into())
        );
    }

    #[test]
    fn knowledge_evidence_lines_name_their_kind() {
        let line = "- Study: 317 students recalled more after a week [[Study (text)#^p14|passage]]";
        let read = read_evidence(line).unwrap();
        assert_eq!(read.kind, Some(EvidenceKind::Study));
        assert_eq!(read.text, "317 students recalled more after a week");
        assert_eq!(read.passage.as_deref(), Some("Study (text)#^p14"));
        assert_eq!(write_evidence(&read), line);
        for (line, kind, text) in [
            (
                "- Figure: 80% of firms",
                Some(EvidenceKind::Figure),
                "80% of firms",
            ),
            (
                "- quote: \"Less is more.\" (Mies)",
                Some(EvidenceKind::Quote),
                "\"Less is more.\" (Mies)",
            ),
            (
                "- Reference: *Deep Work*, Cal Newport",
                Some(EvidenceKind::Reference),
                "*Deep Work*, Cal Newport",
            ),
            ("- Note: by hand", None, "Note: by hand"),
        ] {
            let read = read_evidence(line).unwrap();
            assert_eq!((read.kind, read.text.as_str()), (kind, text));
            assert_eq!(read.passage, None);
        }
        assert_eq!(read_evidence("- Study:"), None);
    }

    #[test]
    fn knowledge_what_the_owner_tried_is_written_as_their_own_experience() {
        let tried = experience(
            "When I go to bed, I will read",
            true,
            "Asleep\nin minutes [[X|passage]]",
            "2026-12-29",
        );
        let line = write_evidence(&tried);
        assert_eq!(
            line,
            "- My experience: It worked: When I go to bed, I will read. Asleep in minutes \
             [[X|passage]]. (2026-12-29)"
        );
        let read = read_evidence(&line).unwrap();
        assert_eq!(read, tried);
        assert_eq!(read.passage, None);
        assert_eq!(
            experience("Nap.", false, " ", "2026-12-29").text,
            "It did not work: Nap. (2026-12-29)"
        );
    }
}
