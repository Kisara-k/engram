//! What the owner already holds that bears on the paragraph they are writing or reading: at most
//! two ideas, each with why. Read from the index alone; no model. The bar is strict: a wrong
//! suggestion costs more attention than a missing one, so most paragraphs get none.

use super::Engine;
use crate::error::Result;
use crate::index::{Index, NoteRec, key_terms};
use crate::knowledge::{self, ItemRef};
use crate::markdown::{self, Relation, Strength};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

const SHOWN: usize = 2;
/// Words of a paragraph that are looked up, the first ones.
const TERMS: usize = 60;
/// Ideas whose text is read after the lookup.
const READ: usize = 16;

/// Words that say nothing about a subject, beside the index's own list.
const GENERAL: &str = "the and all any may per via nor too few etc own shall whether against \
    around across along onto toward towards behind beside besides except outside inside near \
    don didn doesn isn wasn couldn wouldn ive able action actions actually add added almost already always any anyone \
    anything are around ask asked away back bad because began begin best better big bit bring but \
    came can change come connection connections day days did different difficult done easy end \
    enough evening evidence example examples far feel felt few find first for get gets getting give \
    given gives goes going gone good got great had half hard has help helps her high him his hour \
    hours how important instead its keep keeps kept kind knew know known knows large last later \
    least left less let long longer look looked lot low made main make makes making matter maybe \
    mean means minute minutes month months morning move need needed needs never new next nice night \
    not nothing now off often old once one ones open our out own part people perhaps person place \
    plan point possible probably put question quite rather read reading real really reason right \
    said saw say says second see seem seems seen set several she show shows simple small someone \
    something sometimes soon start started step steps still stop sure take taken takes tell thing \
    things think thinking third thought three time times today together told tomorrow tonight too \
    took tried true try trying two use used useful user uses using usually want wanted was way ways \
    week weeks well went who why without wonder word words work worked working works world worth \
    write writing written wrong wrote year years yes yesterday yet you";

/// Past forms the search's stemming does not lead back to their word.
const PAST: &[(&str, &str)] = &[
    ("ate", "eat"),
    ("bought", "buy"),
    ("broke", "break"),
    ("broken", "break"),
    ("built", "build"),
    ("chose", "choose"),
    ("chosen", "choose"),
    ("drank", "drink"),
    ("fell", "fall"),
    ("forgot", "forget"),
    ("forgotten", "forget"),
    ("fought", "fight"),
    ("grew", "grow"),
    ("grown", "grow"),
    ("held", "hold"),
    ("learnt", "learn"),
    ("lost", "lose"),
    ("paid", "pay"),
    ("ran", "run"),
    ("rewrote", "rewrite"),
    ("slept", "sleep"),
    ("sold", "sell"),
    ("spent", "spend"),
    ("spoke", "speak"),
    ("taught", "teach"),
    ("won", "win"),
];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AtHand {
    pub idea: ItemRef,
    /// What a link to it from this note is written as.
    pub link: String,
    /// One line saying why it is shown.
    pub reason: String,
}

/// An idea a newer one took the place of.
pub(super) fn superseded(rec: &NoteRec) -> bool {
    rec.prop("superseded_by").is_some_and(|v| !v.is_empty())
}

/// A word without its ending, near enough to tell that two are forms of one.
fn stem(word: &str) -> String {
    let word = PAST
        .iter()
        .find(|(past, _)| *past == word)
        .map_or(word, |(_, now)| now);
    let long = |s: &str| s.chars().count() >= 3;
    let mut s = word.to_string();
    if let Some(cut) = s.strip_suffix("ies").filter(|c| long(c)) {
        s = format!("{cut}y");
    } else if !s.ends_with("ss")
        && !s.ends_with("us")
        && let Some(cut) = s.strip_suffix('s').filter(|c| long(c))
    {
        s = cut.to_string();
    }
    for end in ["ing", "ed", "er", "ly"] {
        if let Some(cut) = s
            .strip_suffix(end)
            .filter(|c| long(c) && c.contains(['a', 'e', 'i', 'o', 'u', 'y']))
        {
            s = cut.to_string();
            let tail: Vec<char> = s.chars().rev().take(2).collect();
            if tail[0] == tail[1] && !matches!(tail[0], 'l' | 's' | 'z') {
                s.pop();
            }
            break;
        }
    }
    match s.strip_suffix('e').filter(|c| long(c)) {
        Some(cut) => cut.to_string(),
        None => s,
    }
}

/// The words of a text that name a subject, each once by its stem, with the form written first.
fn subject(text: &str) -> Vec<(String, String)> {
    static GENERAL_STEMS: std::sync::LazyLock<HashSet<String>> =
        std::sync::LazyLock::new(|| GENERAL.split_whitespace().map(stem).collect());
    let mut seen = HashSet::new();
    key_terms(text)
        .into_iter()
        .map(|word| (stem(&word), word))
        .filter(|(stem, _)| !GENERAL_STEMS.contains(stem) && seen.insert(stem.clone()))
        .collect()
}

/// What a note claims: its text without headings and without its list of connections.
fn claim(body: &str) -> String {
    let mut out = String::new();
    let mut skipped = false;
    for line in body.lines() {
        if let Some(heading) = line.trim_start().strip_prefix('#') {
            let name = heading.trim_start_matches('#').trim();
            skipped = name.eq_ignore_ascii_case("connections");
        } else if !skipped {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn words_joined(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// An idea that shares words with a text, and how much they weigh.
struct Close {
    path: String,
    score: f32,
    /// The words as the text writes them, the rarest first.
    shared: Vec<String>,
    in_name: usize,
}

/// Every idea sharing at least two subject words with the text, the closest first, and how many
/// subject words the text has.
fn close(index: &Index, text: &str, leave_out: &HashSet<String>) -> (Vec<Close>, usize) {
    let words = subject(text);
    let notes = index.records().filter(|r| r.is_item()).count();
    // A word in more notes than this tells nothing apart.
    let common = (notes / 5).max(30);
    // Among few notes every word is in a good part of them, which says little of how rare it is.
    let of = notes.max(200) as f32;
    let weigh = |found: usize| (1.0 + of / found.max(1) as f32).ln() / (1.0 + of).ln();
    let mut weights: Vec<f32> = vec![0.0; words.len()];
    let mut hits: HashMap<String, f32> = HashMap::new();
    for (i, (stem, word)) in words.iter().enumerate().take(TERMS) {
        // The search has its own stemming; a past form is looked up by its word.
        let asked = match PAST.iter().any(|(past, _)| past == word) {
            true => stem,
            false => word,
        };
        let Some(found) = index.notes_with_word(asked, common) else {
            continue;
        };
        weights[i] = weigh(found.len());
        for path in found {
            if !leave_out.contains(&path)
                && index
                    .get(&path)
                    .is_some_and(|r| r.kind_of().like_idea() && !superseded(r))
            {
                *hits.entry(path).or_default() += weights[i];
            }
        }
    }
    let mut ranked: Vec<(String, f32)> = hits.into_iter().collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut out: Vec<Close> = ranked
        .into_iter()
        .take(READ)
        .filter_map(|(path, _)| {
            let rec = index.get(&path)?;
            let name: HashSet<String> = subject(&format!("{} {}", rec.stem, rec.aliases.join(" ")))
                .into_iter()
                .map(|(stem, _)| stem)
                .collect();
            let said: HashSet<String> = subject(&claim(&index.body_of(&path)))
                .into_iter()
                .map(|(stem, _)| stem)
                .collect();
            let mut shared: Vec<(f32, &String)> = Vec::new();
            let (mut score, mut in_name) = (0.0, 0);
            for (i, (stem, word)) in words.iter().enumerate() {
                if weights[i] == 0.0 {
                    continue;
                }
                if name.contains(stem) {
                    in_name += 1;
                    score += weights[i];
                } else if said.contains(stem) {
                    score += 0.6 * weights[i];
                } else {
                    continue;
                }
                shared.push((weights[i], word));
            }
            shared.sort_by(|a, b| b.0.total_cmp(&a.0));
            (shared.len() >= 2).then(|| Close {
                path: path.clone(),
                score,
                shared: shared.into_iter().map(|(_, w)| w.clone()).collect(),
                in_name,
            })
        })
        .collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.path.cmp(&b.path)));
    (out, words.len())
}

/// The ideas that share most of a question's words, for a first look before a model is asked.
pub(super) fn by_words(index: &Index, question: &str, limit: usize) -> Vec<String> {
    let (found, asked) = close(index, question, &HashSet::new());
    found
        .into_iter()
        .filter(|c| c.shared.len() * 2 >= asked && c.in_name > 0)
        .take(limit)
        .map(|c| c.path)
        .collect()
}

/// The ideas that bear on `text`, a paragraph of the note at `path`. `linked` are the links the
/// note holds as it is on screen, which may be newer than the file; `hidden` are ideas, by path,
/// the owner does not want offered here.
fn at_hand(
    index: &Index,
    path: &str,
    text: &str,
    linked: &[String],
    hidden: &[String],
) -> Vec<AtHand> {
    let rec = index.get(path);
    let resolve = |target: &String| index.resolve(target, path);
    let here: HashSet<String> = markdown::scan_links(text, 0)
        .iter()
        .filter_map(|l| resolve(&l.target))
        .collect();
    let mut held: HashSet<String> = linked.iter().filter_map(resolve).collect();
    held.extend(here.iter().cloned());
    held.insert(path.to_string());
    if let Some(rec) = rec {
        held.extend(rec.links.iter().filter_map(|l| resolve(&l.target)));
        held.extend(index.ties_of(path).iter().map(|t| t.other.path.clone()));
    }
    // An idea taken from this very text says nothing new about it.
    let source = rec
        .filter(|r| r.is_library())
        .and_then(|r| index.linked_by(r, "source"))
        .map(|s| s.path.clone());
    let from_here = |idea: &NoteRec| {
        index
            .sources_of(idea)
            .iter()
            .any(|(s, _)| s.path == path || Some(&s.path) == source.as_ref())
    };

    let topics: HashSet<&String> = rec
        .iter()
        .flat_map(|r| r.tags.iter().filter(|t| *t != "source"))
        .collect();
    let left_out: HashSet<String> = held.iter().chain(hidden).cloned().collect();
    let (found, asked) = close(index, text, &left_out);
    // More words share something by chance.
    let wanted = match asked {
        0..=20 => 3,
        21..=40 => 4,
        _ => 5,
    };
    let mut passing: Vec<(Close, Option<String>)> = Vec::new();
    for c in found {
        let Some(idea) = index.get(&c.path) else {
            continue;
        };
        if from_here(idea) {
            continue;
        }
        let words = c.shared.len();
        let topic = idea.tags.iter().find(|t| topics.contains(t)).cloned();
        let tie = index
            .ties_of(&c.path)
            .into_iter()
            .find(|t| t.strength.is_some() && t.other.path != path && held.contains(&t.other.path))
            .map(|t| t.other.stem.clone());
        let by_words = words >= wanted && c.in_name >= 1 && c.score >= 0.45 * wanted as f32;
        // One word less will do when the owner's own topic or connection says the same.
        let backed = words + 1 >= wanted && c.in_name >= 2 && c.score >= 0.4 * wanted as f32;
        let why = match (by_words, backed, &topic, &tie) {
            (true, ..) => None,
            (_, true, _, Some(tie)) => Some(format!(", and connected to \"{tie}\"")),
            (_, true, Some(topic), _) => Some(format!(", in {topic}")),
            _ => continue,
        };
        passing.push((c, why));
    }

    let mut out: Vec<AtHand> = Vec::new();
    let mut push = |rec: &NoteRec, reason: String| {
        if out.len() < SHOWN && !out.iter().any(|a| a.idea.path == rec.path) {
            out.push(AtHand {
                idea: knowledge::item_ref(rec),
                link: index.link_text_for(&rec.path, path),
                reason,
            });
        }
    };
    // The opposite of what the paragraph names, or of what it is about, is worth the most.
    let opposite = |about: &str| {
        index
            .ties_of(about)
            .into_iter()
            .filter(|t| {
                t.relation == Relation::Contradicts
                    && t.strength != Some(Strength::Weak)
                    && t.other.kind_of().like_idea()
                    && !superseded(t.other)
                    && t.written.both_hold.is_none()
                    && !left_out.contains(&t.other.path)
            })
            .map(|t| t.other)
            .next()
    };
    let mut named: Vec<&String> = here.iter().collect();
    named.sort();
    for about in named {
        if let (Some(other), Some(rec)) = (opposite(about), index.get(about))
            && rec.kind_of().like_idea()
        {
            push(other, format!("Says the opposite of \"{}\"", rec.stem));
        }
    }
    for (c, why) in &passing {
        let Some(rec) = index.get(&c.path) else {
            continue;
        };
        let words: Vec<&str> = c.shared.iter().take(3).map(String::as_str).collect();
        let why = why.as_deref().unwrap_or_default();
        push(rec, format!("Also about {}{why}", words_joined(&words)));
        if let Some(other) = opposite(&c.path) {
            push(other, format!("Says the opposite of \"{}\"", rec.stem));
        }
    }
    out
}

impl Engine {
    /// At most two ideas that bear on a paragraph of the note at `path`; usually none.
    pub fn at_hand(
        &self,
        path: &str,
        text: &str,
        linked: &[String],
        hidden: &[String],
    ) -> Result<Vec<AtHand>> {
        self.with_ws(|ws| Ok(at_hand(&ws.index, path, text, linked, hidden)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::testing::fixture;

    fn idea(topic: &str, text: &str) -> String {
        format!("---\ntype: idea\ntags: [{topic}]\n---\n{text}\n")
    }

    /// A small second brain on several subjects, as one person might keep it.
    fn brain(more: &[(&str, &str)]) -> (tempfile::TempDir, crate::vault::Vault, Index) {
        let held = [
            (
                "Sleep before a test beats cramming",
                "learning",
                "Staying up to study costs more marks than the extra hours bring, because memory settles during sleep.\n\n## Connections\n\n- Contradicts: [[Cramming works for facts]] (medium)",
            ),
            (
                "Cramming works for facts",
                "learning",
                "A long session the evening before is enough for an exam on names and dates.",
            ),
            (
                "Rereading feels like knowing",
                "learning",
                "A page read twice looks familiar, and that is mistaken for being able to recall it.",
            ),
            (
                "Testing yourself is a way of learning",
                "learning",
                "Trying to recall an answer strengthens the memory more than another look at the chapter.",
            ),
            (
                "Charge for the outcome, not the hours",
                "business/pricing",
                "Clients pay for the result. A price by the hour punishes the fast and caps income.",
            ),
            (
                "Raise prices with new clients first",
                "business/pricing",
                "Existing clients keep their rate for a while, so a higher price is tested without risk.",
            ),
            (
                "Meetings without an agenda run over",
                "work",
                "Without a list of decisions to take, a meeting fills the slot it was given.",
            ),
            (
                "Morning light sets the body clock",
                "health/sleep",
                "Bright light soon after waking makes falling asleep easier that evening.",
            ),
            (
                "Coffee after noon delays sleep",
                "health/sleep",
                "Half of the caffeine is still in the blood six hours later.",
            ),
            (
                "A habit needs a fixed cue",
                "habits",
                "Tie the new behaviour to something that already happens every day, such as brushing teeth.",
            ),
            (
                "Machine models overfit small data",
                "ai",
                "With few samples a network memorises noise; hold out a validation set.",
            ),
            (
                "Strength grows during rest",
                "health",
                "Muscle is built between sessions; training the same muscle daily slows progress.",
            ),
        ];
        let mut files: Vec<(String, String)> = held
            .iter()
            .map(|(name, topic, text)| (format!("Ideas/{name}.md"), idea(topic, text)))
            .collect();
        files.extend(more.iter().map(|(p, c)| (p.to_string(), c.to_string())));
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(p, c)| (p.as_str(), c.as_str()))
            .collect();
        fixture(&files)
    }

    fn shown(index: &Index, text: &str) -> Vec<(String, String)> {
        at_hand(index, "Journal/2026-12-29.md", text, &[], &[])
            .into_iter()
            .map(|a| (a.idea.name, a.reason))
            .collect()
    }

    #[test]
    fn at_hand_finds_what_bears_on_a_paragraph() {
        let (_dir, _vault, index) = brain(&[]);
        for (text, wanted) in [
            (
                "The chemistry test is on Friday. I slept four hours because I was cramming until two.",
                "Sleep before a test beats cramming",
            ),
            (
                "Reread the chapter on cells for the third time. It all looks familiar, but I could not recall a single step.",
                "Rereading feels like knowing",
            ),
            (
                "Quoted the bakery a price by the hour again and finished in half of them. The client would have paid for the outcome.",
                "Charge for the outcome, not the hours",
            ),
            (
                "Another meeting that ran twenty minutes over. Nobody had written an agenda or said which decisions we had to take.",
                "Meetings without an agenda run over",
            ),
            (
                "Two cups of coffee after lunch, then awake until one. The caffeine still gets me and sleep is a mess.",
                "Coffee after noon delays sleep",
            ),
            (
                "I want flossing to become a habit. Maybe a cue such as brushing my teeth, which already happens.",
                "A habit needs a fixed cue",
            ),
            (
                "Our network reaches 99 percent on the training samples and fails on the validation set. Too few samples, so it overfits.",
                "Machine models overfit small data",
            ),
        ] {
            let found = shown(&index, text);
            assert_eq!(
                found.first().map(|f| f.0.as_str()),
                Some(wanted),
                "{text}\n{found:?}"
            );
            assert!(found.len() <= SHOWN);
        }
    }

    #[test]
    fn at_hand_shows_nothing_rather_than_something_weak() {
        let (_dir, _vault, index) = brain(&[]);
        for text in [
            "",
            "Bought bread, called the dentist and fixed the bike.",
            "I need to test the new machine at work and learn how the light is set.",
            "Long day. The meeting with Anna was good and we had coffee.",
            "The train to Leipzig was late, so I read a novel about a lighthouse keeper.",
            "Paid the electricity bill. The price went up again.",
            "Dinner with the neighbours. Their daughter starts school and has already lost two teeth.",
            "Watched the match with Tom. Our team lost in the last minute, and the evening ended early.",
            "The new clock in the kitchen runs two minutes fast.",
            "Ran six kilometres along the river, slower than last week, but the light was beautiful.",
            "Set up the new laptop, copied the data over and changed the passwords.",
            "The body of the car needs paint, and the garage wants a fixed price before Monday.",
        ] {
            assert_eq!(shown(&index, text), [], "{text}");
        }
    }

    /// Paragraphs written after the bar was set, to see that it was not fitted to the ones above.
    #[test]
    fn at_hand_holds_on_paragraphs_it_was_not_tuned_on() {
        let (_dir, _vault, index) = brain(&[]);
        for (text, wanted) in [
            (
                "New clients will hear the higher price from January. Existing clients keep the old rate until summer.",
                "Raise prices with new clients first",
            ),
            (
                "I train legs every day and the weights have not gone up for a month. Perhaps the muscle never gets its rest.",
                "Strength grows during rest",
            ),
            (
                "Opened the curtains right after waking. If bright light really sets the clock, I should fall asleep earlier.",
                "Morning light sets the body clock",
            ),
        ] {
            let found = shown(&index, text);
            assert_eq!(
                found.first().map(|f| f.0.as_str()),
                Some(wanted),
                "{text}\n{found:?}"
            );
        }
        for text in [
            "Cleaned the kitchen, answered mail and slept early.",
            "The client dinner was in a loud place. Good food, and the price was fair.",
            "Read about the history of the lighthouse and how its light was fuelled with oil.",
            "Anna trains for a marathon and rests on Sundays.",
            "The project needs a decision on the data centre. We meet again on Thursday with the vendor.",
            "Mum's memory is getting worse. She asked the same question three times during lunch.",
        ] {
            assert_eq!(shown(&index, text), [], "{text}");
        }
    }

    #[test]
    fn at_hand_names_the_words_and_the_opposite() {
        let (_dir, _vault, index) = brain(&[]);
        let found = shown(
            &index,
            "The chemistry test is on Friday. I slept four hours because I was cramming until two.",
        );
        assert!(found[0].1.starts_with("Also about "), "{found:?}");
        for word in ["test", "slept", "cramming"] {
            assert!(found[0].1.contains(word), "{found:?}");
        }
        assert_eq!(
            found[1],
            (
                "Cramming works for facts".into(),
                "Says the opposite of \"Sleep before a test beats cramming\"".into()
            )
        );
        // Naming an idea is enough to be told what contradicts it.
        let found = shown(&index, "I still go by [[Cramming works for facts]].");
        assert_eq!(found[0].0, "Sleep before a test beats cramming");
    }

    #[test]
    fn at_hand_leaves_out_what_is_linked_superseded_or_taken_from_the_text() {
        const TEXT: &str = "Quoted a price by the hour again. The client would have paid for the outcome and the result.";
        const WANTED: &str = "Charge for the outcome, not the hours";
        let (_dir, _vault, index) = brain(&[]);
        assert_eq!(shown(&index, TEXT)[0].0, WANTED);
        // Linked elsewhere in the note, saved or not.
        let linked = at_hand(&index, "Notes/New.md", TEXT, &[WANTED.to_string()], &[]);
        assert!(linked.iter().all(|a| a.idea.name != WANTED));
        let path = format!("Ideas/{WANTED}.md");
        let hidden = at_hand(&index, "Notes/New.md", TEXT, &[], &[path]);
        assert!(hidden.iter().all(|a| a.idea.name != WANTED));
        let note = format!("See [[{WANTED}]].\n\n{TEXT}\n");
        let (_dir, _vault, index) = brain(&[("Notes/Quote.md", &note)]);
        let saved = at_hand(&index, "Notes/Quote.md", TEXT, &[], &[]);
        assert!(saved.iter().all(|a| a.idea.name != WANTED));

        let old = "---\ntype: idea\nsuperseded_by: \"[[A habit needs a fixed cue]]\"\n---\nClients pay a price for the outcome.\n";
        let taken = "---\ntype: idea\nsource: \"[[Talk]]\"\n---\nClients pay a price by the hour or for the outcome.\n";
        let (_dir, _vault, index) = brain(&[
            ("Ideas/Price the outcome for the client.md", old),
            ("Ideas/A client pays the price of an outcome.md", taken),
            ("Sources/Talk.md", "---\ntype: source\n---\nA talk.\n"),
            (
                "Sources/text/Talk (text).md",
                "---\ntype: source-text\nsource: \"[[Talk]]\"\n---\nWords.\n",
            ),
        ]);
        let reading = at_hand(&index, "Sources/text/Talk (text).md", TEXT, &[], &[]);
        assert_eq!(reading.len(), 1, "{reading:?}");
        assert_eq!(reading[0].idea.name, WANTED);
    }

    #[test]
    #[ignore = "benchmark: cargo test --release bench_at_hand -- --ignored --nocapture"]
    fn bench_at_hand() {
        let words: Vec<String> = (0..3000).map(|i| format!("w{}x{i}", i % 7)).collect();
        let files: Vec<(String, String)> = (0..3000)
            .map(|i| {
                let text: Vec<&str> = (0..80)
                    .map(|j| words[(i * 31 + j * j * 7) % words.len()].as_str())
                    .collect();
                (
                    format!("Ideas/{} {i}.md", text[0]),
                    idea("a", &text.join(" ")),
                )
            })
            .collect();
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(p, c)| (p.as_str(), c.as_str()))
            .collect();
        let (_dir, _vault, index) = fixture(&files);
        let text = words[100..160].join(" ");
        let start = std::time::Instant::now();
        for _ in 0..20 {
            at_hand(&index, "Notes/x.md", &text, &[], &[]);
        }
        println!("3000 ideas, 60 words: {:?} each", start.elapsed() / 20);
    }
}
