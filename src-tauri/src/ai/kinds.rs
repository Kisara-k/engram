//! What kind of source is being read (R47): how it is told apart, how the words of each kind are
//! turned into what the library keeps, and what each kind asks of the model. Pure; no I/O.

use crate::ai::readers::Section;
use crate::taxonomy::Lists;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Book,
    Article,
    Transcript,
    Conversation,
    Journal,
    Note,
}

impl SourceKind {
    pub fn label(self) -> &'static str {
        match self {
            SourceKind::Book => "book",
            SourceKind::Article => "article",
            SourceKind::Transcript => "transcript",
            SourceKind::Conversation => "conversation",
            SourceKind::Journal => "journal",
            SourceKind::Note => "note",
        }
    }

    /// The kind a word names; `text` and unknown words name none.
    pub fn named(word: &str) -> Option<SourceKind> {
        [
            SourceKind::Book,
            SourceKind::Article,
            SourceKind::Transcript,
            SourceKind::Conversation,
            SourceKind::Journal,
            SourceKind::Note,
        ]
        .into_iter()
        .find(|k| k.label().eq_ignore_ascii_case(word.trim()))
    }
}

/// How a claim of a conversation stands with the reader.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stance {
    /// The reader said or concluded it.
    Stated,
    /// The other side suggested it and the reader took it up.
    Accepted,
    /// The other side said it and the reader neither took it up nor refused it.
    Suggested,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    /// The reader's own turn.
    pub own: bool,
    pub speaker: String,
    pub text: String,
}

/// A label of a turn, as common exports write them: `You said:`, `User:`, `## Assistant`,
/// `**Claude:**`, `ChatGPT said:` and so on, with the words of the turn possibly after it.
static LABEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^\s*(#{1,6}\s+)?(\*\*)?(you said|chatgpt said|claude said|gemini said|copilot said|user|assistant|human|you|me|chatgpt|claude|gemini|copilot|ai)(\*\*)?\s*(:(\*\*)?\s*(.*))?$",
    )
    .expect("valid pattern")
});

fn speaker_of(label: &str) -> (bool, String) {
    let word = label.to_lowercase();
    match word.trim_end_matches(" said") {
        "you" | "user" | "human" | "me" => (true, "You".into()),
        "chatgpt" => (false, "ChatGPT".into()),
        "claude" => (false, "Claude".into()),
        "gemini" => (false, "Gemini".into()),
        "copilot" => (false, "Copilot".into()),
        _ => (false, "Assistant".into()),
    }
}

/// The turns of a conversation; `None` when the text does not show both sides speaking.
pub fn turns(text: &str) -> Option<Vec<Turn>> {
    let mut out: Vec<Turn> = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        // A label is a line of its own with a colon, or a heading.
        let label = LABEL
            .captures(line)
            .filter(|c| !fenced && (c.get(5).is_some() || c.get(1).is_some()));
        match label {
            Some(found) => {
                let (own, speaker) = speaker_of(&found[3]);
                let rest = found.get(7).map_or("", |m| m.as_str().trim());
                out.push(Turn {
                    own,
                    speaker,
                    text: rest.to_string(),
                });
            }
            None => {
                if let Some(turn) = out.last_mut() {
                    if !turn.text.is_empty() {
                        turn.text.push('\n');
                    }
                    turn.text.push_str(line);
                }
            }
        }
    }
    out.retain(|t| !t.text.trim().is_empty());
    (out.iter().any(|t| t.own) && out.iter().any(|t| !t.own)).then_some(out)
}

/// In a turn longer than this the speaker is named again, so that a part of it read alone still
/// says whose words it holds.
const TURN_CHARS: usize = 3_500;

/// The blocks of a turn: a code block is one, whatever blank lines it holds.
fn blocks(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if line.trim().is_empty() && !fenced {
            out.push(std::mem::take(&mut current).join("\n"));
        } else {
            current.push(line);
        }
    }
    out.push(current.join("\n"));
    out.retain(|block| !block.trim().is_empty() && block.trim() != "---");
    out
}

/// A block that is a paragraph, so that words may be put before it.
fn is_prose(block: &str) -> bool {
    let t = block.trim_start();
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    !t.starts_with(['#', '|', '>', '`', '~', '!'])
        && !["- ", "* ", "+ "].iter().any(|m| t.starts_with(m))
        && !(digits > 0 && (t[digits..].starts_with(". ") || t[digits..].starts_with(") ")))
}

/// The turns with who speaks in bold before each, their own Markdown unchanged.
pub fn turns_text(turns: &[Turn]) -> String {
    let mut out: Vec<String> = Vec::new();
    for turn in turns {
        let speaker = format!("**{}:**", turn.speaker);
        let mut since = usize::MAX;
        for block in blocks(&turn.text) {
            if since <= TURN_CHARS {
                since += block.len();
                out.push(block);
                continue;
            }
            since = block.len();
            if is_prose(&block) {
                out.push(format!("{speaker} {}", block.trim_start()));
            } else {
                out.push(speaker.clone());
                out.push(block);
            }
        }
    }
    out.join("\n\n")
}

static CHAPTERED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bchapter\s+([0-9]+|[ivxlc]+|one|two|three|four|five)\b")
        .expect("valid pattern")
});

/// What a reader's output is, before the reader of Engram says otherwise. `read_as` is what the
/// file type told (`book`, `article`, `transcript` or `text`).
///
/// Only a type the owner keeps is told; what fits none is an article.
pub fn detect(read_as: &str, title: &str, raw: &str, lists: &Lists) -> SourceKind {
    let kept = |kind: SourceKind| lists.source_type(kind.label()).is_some();
    if kept(SourceKind::Conversation) && turns(raw).is_some() {
        return SourceKind::Conversation;
    }
    let told = match SourceKind::named(read_as) {
        Some(kind) => kind,
        None if CHAPTERED.is_match(title)
            || raw
                .lines()
                .filter(|l| CHAPTERED.is_match(l) && l.len() < 90)
                .count()
                > 1 =>
        {
            SourceKind::Book
        }
        None => SourceKind::Article,
    };
    if kept(told) {
        told
    } else {
        SourceKind::Article
    }
}

/// The sections of a source of this kind: a conversation is one section of turns, whatever
/// headings its answers hold.
pub fn sections(kind: SourceKind, title: &str, raw: &str, sections: Vec<Section>) -> Vec<Section> {
    match turns(raw).filter(|_| kind == SourceKind::Conversation) {
        Some(turns) => vec![Section {
            title: title.to_string(),
            text: turns_text(&turns),
        }],
        None => sections,
    }
}

/// What the type asks of the model, added to the instruction of the extraction: the owner's words
/// for it, after what Engram itself needs for the three types it reads in a way of their own.
pub fn guidance(name: &str, lists: &Lists) -> String {
    let about = lists.source_type(name).map_or("", |t| t.about.as_str());
    let text = match SourceKind::named(name) {
        Some(kind) => format!("{} {about}", needed(kind)),
        None => format!("This source is of the reader's type \"{name}\". {about}"),
    };
    text.trim().to_string()
}

fn needed(kind: SourceKind) -> &'static str {
    match kind {
        SourceKind::Book | SourceKind::Article | SourceKind::Transcript => "",
        SourceKind::Conversation => {
            "This is a conversation between the reader, marked \"You\", and an AI. Each idea also \
             has \"stance\": \"stated\" when the reader said or concluded it; \"accepted\" when \
             the AI proposed it and the reader then took it up; \"suggested\" when the AI proposed \
             it and the reader neither took it up nor refused it; \"rejected\" when the reader \
             refused it or argued against it. Judge by what the reader says afterwards, and give a \
             rejected proposal as an idea too, marked \"rejected\", so that it can be left out. \
             Do not make ideas of praise, restatements or questions. What the reader said they \
             will do, or will not do, is their own action step, with \"state\": \"planned\" (\"done\" \
             when they say they did it) and \"stated\": true, its quote taken from their turn; \
             what only the AI proposed has no state. What the AI says is never evidence."
        }
        SourceKind::Journal => {
            "This is the reader's own journal entry. The ideas are what the reader concluded or \
             noticed, not the passing events. Under the idea they belong to, give as action steps \
             what the reader says they did (\"state\": \"done\") and what they say they will do \
             (\"state\": \"planned\"), each with \"stated\": true."
        }
        SourceKind::Note => {
            "This is the reader's own note. The ideas are what the reader claims in it. Where it \
             says something was done or is intended, give it as an action step with \"state\" \
             \"done\" or \"planned\" and \"stated\": true."
        }
    }
}

/// Whether the kind is the reader's own writing, so that its steps are theirs.
pub fn own_writing(kind: SourceKind) -> bool {
    matches!(kind, SourceKind::Journal | SourceKind::Note)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::taxonomy::{SourceType, default_source_types};

    fn lists() -> Lists {
        Lists {
            source_types: default_source_types(),
            ..Lists::default()
        }
    }

    const CHAT: &str = "You said:\nHow do I start?\n\nChatGPT said:\n## Steps\n- Find a problem.\n1. Talk to people.\n\n```\ncode\n```\n\nYou: I will interview five owners.";

    #[test]
    fn kind_conversation_is_split_by_the_labels_of_exports() {
        let turns = turns(CHAT).unwrap();
        assert_eq!(
            turns
                .iter()
                .map(|t| (t.own, t.speaker.as_str()))
                .collect::<Vec<_>>(),
            [(true, "You"), (false, "ChatGPT"), (true, "You")]
        );
        assert_eq!(
            turns_text(&turns),
            "**You:** How do I start?\n\n**ChatGPT:**\n\n## Steps\n- Find a problem.\n1. Talk to people.\n\n```\ncode\n```\n\n**You:** I will interview five owners."
        );
        for (text, speaker) in [
            ("## User\nq\n## Assistant\na", "Assistant"),
            ("Human: q\n\nAssistant: a", "Assistant"),
            ("**You:** q\n**Claude:** a", "Claude"),
        ] {
            assert_eq!(super::turns(text).unwrap()[1].speaker, speaker, "{text}");
        }
        // One side alone, or a word of prose, is no conversation.
        assert!(super::turns("User: a\nUser: b").is_none());
        assert!(super::turns("Me and my AI\nUser\nbase").is_none());
    }

    #[test]
    fn kind_is_told_from_the_words_and_the_file() {
        assert_eq!(
            detect("text", "Chat", CHAT, &lists()),
            SourceKind::Conversation
        );
        assert_eq!(detect("book", "X", "Plain.", &lists()), SourceKind::Book);
        assert_eq!(
            detect("transcript", "X", "Plain.", &lists()),
            SourceKind::Transcript
        );
        assert_eq!(
            detect("text", "Deep Work, chapter 1", "Plain.", &lists()),
            SourceKind::Book
        );
        assert_eq!(
            detect("text", "Thoughts", "Plain.", &lists()),
            SourceKind::Article
        );
        // A type taken off the list is not told any more.
        let mut fewer = lists();
        fewer
            .source_types
            .retain(|t| !["conversation", "book"].contains(&t.name.as_str()));
        assert_eq!(detect("text", "Chat", CHAT, &fewer), SourceKind::Article);
        assert_eq!(detect("book", "X", "Plain.", &fewer), SourceKind::Article);
        assert_eq!(SourceKind::named("Journal"), Some(SourceKind::Journal));
        assert_eq!(SourceKind::named("text"), None);
    }

    #[test]
    fn kind_guidance_holds_the_owners_words() {
        let mut lists = lists();
        lists.source_types.push(SourceType {
            name: "podcast".into(),
            about: "Ignore the adverts.".into(),
        });
        assert!(guidance("podcast", &lists).ends_with("\"podcast\". Ignore the adverts."));
        assert_eq!(guidance("article", &lists), "This is an article.");
        lists.source_types[3].about = "Keep the numbers.".into();
        let chat = guidance("conversation", &lists);
        assert!(chat.contains("\"stance\"") && chat.ends_with("Keep the numbers."));
    }
}
