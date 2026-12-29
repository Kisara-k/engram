//! What code checks of an extraction before anybody sees it: whether quoted words are in the source,
//! whose steps they are, and what is left to doubt.

use super::source::{Doc, ReviewIdea};
use crate::library::Layout;
use crate::lines::StepOrigin;

/// Finds the passages of an idea and takes away quoted words that are not in the source. The idea,
/// its steps and its evidence stay.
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
    for cite in &mut idea.evidence {
        if !held(&cite.quote) {
            cite.quote = None;
        }
    }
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
