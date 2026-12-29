//! What code checks of an extraction before anybody sees it: whether quoted words are in the source,
//! whether a piece of evidence is what it is called, whose steps they are, and what is left to doubt.

use super::source::{Cite, Doc, ReviewIdea};
use crate::library::{Layout, normalise};
use crate::lines::{EvidenceKind, StepOrigin};
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

/// The most steps of one idea.
const STEPS: usize = 3;

/// A number written as a word, in the languages the owner reads.
static NUMBER_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\b(two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety|hundreds?|thousands?|millions?|billions?|half|halves|thirds?|quarters?|twice|double[ds]?|triple[ds]?|tenfold|dozens?|percent|zwei|drei|vier|fünf|sechs|sieben|acht|neun|zehn|zwanzig|hundert|tausend|millionen?|milliarden?|hälfte|drittel|viertel|doppelt\w*|prozent)\b",
    )
    .expect("valid pattern")
});

/// Whether a piece of evidence can be of the kind the model gave it, judged by the passage it was
/// read from. `named` is who said the words or what is pointed to.
pub(super) fn is_of_its_kind(kind: EvidenceKind, text: &str, named: &Value, passage: &str) -> bool {
    // An answer without the field says nothing about it.
    let named = || match named {
        Value::Null => false,
        Value::String(name) => is_named(name, passage),
        _ => true,
    };
    match kind {
        EvidenceKind::Figure => text.chars().any(|c| c.is_numeric()) || NUMBER_WORD.is_match(text),
        EvidenceKind::Quote | EvidenceKind::Reference => named(),
        EvidenceKind::Study | EvidenceKind::Example => true,
        // The owner's own, never a source's.
        EvidenceKind::Experience => false,
    }
}

/// Whether the passage has this name, at least by its longest word.
fn is_named(name: &str, passage: &str) -> bool {
    let name = normalise(name).to_lowercase();
    let longest = name
        .split(|c: char| !c.is_alphanumeric())
        .max_by_key(|word| word.chars().count())
        .unwrap_or_default();
    longest.chars().count() > 1 && normalise(passage).to_lowercase().contains(longest)
}

/// Finds the passages of an idea and takes away what the source does not bear out.
pub(super) fn settle(doc: &Doc, layout: &Layout, idea: &mut ReviewIdea) {
    let held = |quote: &Option<String>| quote.as_deref().is_some_and(|q| layout.says(q));
    for step in &mut idea.actions {
        if !held(&step.quote) {
            step.quote = None;
            // The source states a step only when its words can be shown.
            if step.origin == Some(StepOrigin::Source) {
                step.origin = Some(StepOrigin::Engram);
            }
        }
    }
    // A step Engram draws itself stands in for one the source does not give.
    let drawn = |origin: Option<StepOrigin>| origin == Some(StepOrigin::Engram);
    let given = idea.actions.iter().any(|s| !drawn(s.origin));
    let mut own = 0;
    idea.actions.retain(|step| {
        own += usize::from(drawn(step.origin));
        !drawn(step.origin) || (!given && own == 1)
    });
    idea.actions.truncate(STEPS);
    idea.evidence.retain_mut(|cite: &mut Cite| {
        if !held(&cite.quote) {
            cite.quote = None;
        }
        // A quotation is somebody's words as the source gives them.
        cite.kind != EvidenceKind::Quote || layout.quotes(&cite.text)
    });
    doc.find_passages(layout, idea);
}

/// Why an idea should be looked at before it is believed; `None` when words of the source bear it
/// out.
pub(super) fn doubt(layout: &Layout, idea: &ReviewIdea) -> Option<String> {
    let given = |quote: &Option<String>| quote.as_deref().is_some_and(|q| !q.trim().is_empty());
    if given(&idea.quote) {
        let quote = idea.quote.as_deref().unwrap_or_default();
        return (!layout.says(quote)).then(|| {
            "The words it quotes are not in the source, so they will not be saved.".into()
        });
    }
    let supported = idea.actions.iter().any(|s| s.passage.is_some())
        || idea.evidence.iter().any(|c| c.passage.is_some());
    (!supported).then(|| "It quotes nothing from the source.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn source_evidence_is_what_it_is_called_or_left_out() {
        const PASSAGE: &str = "In \u{201c}The Long Interval\u{201d}, Ada Writer reports that half of them forgot. \
            A friend said: \u{201c}do it daily\u{201d}. Things to keep: a list, a pen, a clock.";
        let fits = |kind, text: &str, named: Value| is_of_its_kind(kind, text, &named, PASSAGE);
        assert!(fits(
            EvidenceKind::Figure,
            "Half of them forgot.",
            Value::Null
        ));
        assert!(fits(EvidenceKind::Figure, "40 students", Value::Null));
        assert!(!fits(
            EvidenceKind::Figure,
            "Most people forget.",
            Value::Null
        ));
        assert!(fits(
            EvidenceKind::Reference,
            "The book",
            json!("The Long Interval")
        ));
        assert!(!fits(
            EvidenceKind::Reference,
            "A list, a pen, a clock",
            Value::Null
        ));
        assert!(!fits(EvidenceKind::Quote, "do it daily", Value::Null));
        assert!(!fits(EvidenceKind::Quote, "do it daily", json!("Seneca")));
        assert!(fits(EvidenceKind::Quote, "x", json!("A. Writer")));
    }
}
