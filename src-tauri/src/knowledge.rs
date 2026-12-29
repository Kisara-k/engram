//! What the index means: the kinds, what a page shows of its item, the items under a topic, and
//! what Home lists. Pure over the index; nothing of it is stored.

pub use crate::index::{Importance, ItemRef, Kind};
pub use crate::markdown::{Relation, Strength};

use crate::index::{Index, NoteRec};
use crate::markdown::PropValue;
use crate::vault;
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};

/// How many related items a page offers.
const RELATED: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TieDirection {
    Out,
    In,
}

#[derive(Debug, Clone, Serialize)]
pub struct Tie {
    pub item: ItemRef,
    pub relation: Relation,
    /// `None` for `source` and `concept`.
    pub strength: Option<Strength>,
    pub direction: TieDirection,
    /// The line, or for `in` the sentence in the other note.
    pub context: String,
    /// Why it holds, as written under the line in the note that has it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Of a contradiction that was settled: when each of the two holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub both_hold: Option<String>,
}

/// An idea and its place in a replacement: the newer one, or the one replaced.
#[derive(Debug, Clone, Serialize)]
pub struct Replacement {
    #[serde(flatten)]
    pub item: ItemRef,
    /// The day it was replaced, `YYYY-MM-DD`, when the note says so.
    pub on: Option<String>,
}

/// The day an idea was replaced.
pub const SUPERSEDED_ON: &str = "superseded_on";

pub fn superseded_on(rec: &NoteRec) -> Option<String> {
    match rec.prop(SUPERSEDED_ON)? {
        PropValue::Date(day) => Some(day.clone()),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct IdeaRef {
    #[serde(flatten)]
    pub item: ItemRef,
    pub importance: Option<Importance>,
    pub source: Option<ItemRef>,
    pub topics: Vec<String>,
    pub connections: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct PageContext {
    pub item: ItemRef,
    pub folder: String,
    pub ties: Vec<Tie>,
    /// Of an idea: where it comes from, each source once.
    pub sources: Vec<IdeaSource>,
    /// Of a source: its reading copies in the library, the first kept first.
    pub texts: Vec<SourceText>,
    /// Of a source, ranked; of a concept, the ideas that share it.
    pub ideas: Vec<IdeaRef>,
    /// Of an idea, those not yet connected; of a concept, related concepts.
    pub related: Vec<ItemRef>,
    /// Of a question: the notes used.
    pub used: Vec<ItemRef>,
    pub boards: Vec<ItemRef>,
    /// Of an idea: the one that replaced it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub superseded: Option<Replacement>,
    /// Of an idea: those it replaced.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub replaces: Vec<Replacement>,
}

/// One reading copy of a source.
#[derive(Debug, Clone, Serialize)]
pub struct SourceText {
    pub path: String,
    /// Its text is no longer what it was written as.
    pub edited: bool,
}

/// The reading copies of a source: those that name it, and those its text links, which still do
/// after the source was renamed.
fn texts_of(index: &Index, source: &NoteRec) -> Vec<SourceText> {
    let linked: HashSet<String> = source
        .links
        .iter()
        .filter_map(|l| index.resolve(&l.target, &source.path))
        .collect();
    let mut found: Vec<&NoteRec> = index
        .records()
        .filter(|r| r.is_library())
        .filter(|r| {
            linked.contains(&r.path)
                || index
                    .linked_by(r, "source")
                    .is_some_and(|s| s.path == source.path)
        })
        .collect();
    // The chapters of a book in their order, whenever each was added.
    found.sort_by_key(|r| (crate::library::part_of(r), r.ctime, r.path.clone()));
    found
        .into_iter()
        .map(|r| SourceText {
            path: r.path.clone(),
            edited: index.edited(&r.path),
        })
        .collect()
}

/// The source a reading copy belongs to: the one it names, else the one that links it, which still
/// does after the source was renamed.
pub fn source_of_text<'a>(index: &'a Index, path: &str) -> Option<&'a NoteRec> {
    let text = index.get(path)?;
    index.linked_by(text, "source").or_else(|| {
        index
            .records()
            .filter(|r| r.kind_of() == Kind::Source)
            .find(|r| {
                r.links
                    .iter()
                    .any(|l| index.resolve(&l.target, &r.path).as_deref() == Some(path))
            })
    })
}

/// What a reader of a source sees beside its text.
#[derive(Debug, Clone, Serialize)]
pub struct Reading {
    pub source: Option<ItemRef>,
    /// The texts of the source, the chapters of a book in their order.
    pub parts: Vec<ReadingPart>,
    /// Of the asked text: what rests on its paragraphs.
    pub beside: Vec<Beside>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReadingPart {
    pub path: String,
    pub title: String,
    pub words: usize,
    /// How many ideas rest on a passage of it.
    pub ideas: usize,
}

/// What an idea takes from a paragraph; the claim comes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Rests {
    Idea,
    Evidence,
    Step,
}

#[derive(Debug, Clone, Serialize)]
pub struct Beside {
    pub idea: ItemRef,
    /// The paragraph, as in `^p12`, without the mark.
    pub block: String,
    pub what: Rests,
}

/// `path` is a source or one of its texts.
pub fn reading(index: &Index, path: &str) -> Option<Reading> {
    let rec = index.get(path)?;
    let source = match rec.is_library() {
        true => source_of_text(index, path),
        false => Some(rec),
    };
    let mut texts: Vec<String> = source
        .map(|s| texts_of(index, s).into_iter().map(|t| t.path).collect())
        .unwrap_or_default();
    if rec.is_library() && !texts.iter().any(|t| t == path) {
        texts.push(path.to_string());
    }
    let mut ideas: HashMap<&str, HashSet<&str>> = HashMap::new();
    let mut beside: BTreeMap<(&str, &str), Rests> = BTreeMap::new();
    for idea in index.records().filter(|r| r.kind_of().like_idea()) {
        for link in &idea.links {
            let Some(block) = &link.block else { continue };
            let Some(to) = index.resolve(&link.target, &idea.path) else {
                continue;
            };
            let Some(text) = texts.iter().find(|t| **t == to) else {
                continue;
            };
            ideas.entry(text).or_default().insert(&idea.path);
            if to != path {
                continue;
            }
            let under = idea.headings.iter().rev().find(|h| h.line < link.line);
            let what = match under.map(|h| h.text.to_lowercase()).as_deref() {
                Some("evidence") => Rests::Evidence,
                Some("action steps") => Rests::Step,
                _ => Rests::Idea,
            };
            let held = beside.entry((&idea.path, block)).or_insert(what);
            *held = what.min(*held);
        }
    }
    Some(Reading {
        source: source.map(item_ref),
        beside: beside
            .into_iter()
            .filter_map(|((idea, block), what)| {
                Some(Beside {
                    idea: item_ref(index.get(idea)?),
                    block: block.to_string(),
                    what,
                })
            })
            .collect(),
        parts: texts
            .iter()
            .filter_map(|text| {
                let rec = index.get(text)?;
                let first = rec.headings.first().filter(|h| h.level <= 2);
                Some(ReadingPart {
                    path: text.clone(),
                    title: first.map_or_else(|| rec.stem.clone(), |h| h.text.clone()),
                    words: index.meta(text).map_or(0, |m| m.words),
                    ideas: ideas.get(text.as_str()).map_or(0, HashSet::len),
                })
            })
            .collect(),
    })
}

/// A source of an idea and the passages of it the idea names.
#[derive(Debug, Clone, Serialize)]
pub struct IdeaSource {
    #[serde(flatten)]
    pub item: ItemRef,
    pub passages: Vec<Passage>,
}

/// A paragraph of a reading copy a `Source`, step or evidence line links.
#[derive(Debug, Clone, Serialize)]
pub struct Passage {
    /// The reading copy; `None` when it is gone.
    pub path: Option<String>,
    /// The anchor to open it at, as `^p12`.
    pub anchor: String,
    /// What the link says, as "Chapter 3, p. 41".
    pub label: String,
}

/// Reads the inside of a passage link, `Study (text)#^p12|Chapter 3`.
pub fn passage(index: &Index, link: &str, from: &str) -> Passage {
    let (to, label) = link.split_once('|').unwrap_or((link, ""));
    // In a table the pipe is written `\|`.
    let to = to.trim_end_matches('\\');
    let (target, anchor) = to.split_once('#').unwrap_or((to, ""));
    Passage {
        path: index.resolve(target.trim(), from),
        anchor: anchor.trim().to_string(),
        label: label.trim().to_string(),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct TopicItems {
    pub kind: Kind,
    pub items: Vec<ItemRef>,
}

pub fn item_ref(rec: &NoteRec) -> ItemRef {
    ItemRef {
        path: rec.path.clone(),
        name: rec.stem.clone(),
        kind: rec.kind_of(),
    }
}

fn board_ref(path: &str) -> ItemRef {
    ItemRef {
        path: path.to_string(),
        name: vault::name_of(path).to_string(),
        kind: Kind::Board,
    }
}

pub fn idea_ref(index: &Index, rec: &NoteRec) -> IdeaRef {
    IdeaRef {
        item: item_ref(rec),
        importance: rec.importance(),
        source: index.linked_by(rec, "source").map(item_ref),
        topics: rec.tags.clone(),
        connections: index.connection_count(&rec.path),
    }
}

/// High before low before none.
fn weight(importance: Option<Importance>) -> u8 {
    match importance {
        Some(Importance::High) => 0,
        Some(Importance::Low) => 1,
        None => 2,
    }
}

fn name_key(rec: &NoteRec) -> (String, String) {
    (rec.stem.to_lowercase(), rec.path.clone())
}

/// Importance first, then the place in the list the page's note keeps, then the name.
fn ranked<'a>(
    index: &'a Index,
    paths: impl IntoIterator<Item = &'a str>,
    listed: &HashMap<String, usize>,
) -> Vec<IdeaRef> {
    let mut recs: Vec<&NoteRec> = paths.into_iter().filter_map(|p| index.get(p)).collect();
    recs.sort_by_cached_key(|r| {
        (
            weight(r.importance()),
            listed.get(&r.path).copied().unwrap_or(usize::MAX),
            name_key(r),
        )
    });
    recs.into_iter().map(|r| idea_ref(index, r)).collect()
}

/// What an incoming connection is shown with: the sentence of the other note that links here
/// outside its list of connections, else what that note opens with, else the line itself.
fn sentence(index: &Index, other: &NoteRec, path: &str, line: &str) -> String {
    let prose = other.links.iter().enumerate().find(|(_, link)| {
        !other
            .ties
            .iter()
            .any(|t| (t.line..=t.end).contains(&link.line))
            && index.resolve(&link.target, &other.path).as_deref() == Some(path)
    });
    match prose {
        Some((i, _)) => other.link_context[i].clone(),
        None => index
            .opening(&other.path)
            .unwrap_or_else(|| line.to_string()),
    }
}

/// The connections of a note, grouped by relation, the written ones first, the strongest first.
fn ties(index: &Index, path: &str) -> Vec<Tie> {
    let mut found = index.ties_of(path);
    found.sort_by_cached_key(|t| (t.relation, t.incoming, t.strength, name_key(t.other)));
    let mut seen = HashSet::new();
    found
        .into_iter()
        .filter(|t| seen.insert((t.relation, t.incoming, t.other.path.as_str())))
        .map(|t| Tie {
            item: item_ref(t.other),
            relation: t.relation,
            strength: t.strength,
            direction: if t.incoming {
                TieDirection::In
            } else {
                TieDirection::Out
            },
            context: if t.incoming {
                sentence(index, t.other, path, &t.written.text)
            } else {
                t.written.text.clone()
            },
            reason: t.written.reason.clone(),
            both_hold: t.written.both_hold.clone(),
        })
        .collect()
}

/// The ideas that name a concept on a `Concepts` line or are listed by it.
fn sharing(index: &Index, concept: &NoteRec) -> HashSet<String> {
    let mut out: HashSet<String> = index.listed_ideas(concept).into_keys().collect();
    out.extend(
        index
            .ties_of(&concept.path)
            .into_iter()
            .filter(|t| {
                t.incoming && t.relation == Relation::Concept && t.other.kind_of().like_idea()
            })
            .map(|t| t.other.path.clone()),
    );
    out
}

/// The concepts that share ideas with this one, those sharing the most first.
fn related_concepts(index: &Index, concept: &NoteRec, ideas: &HashSet<String>) -> Vec<ItemRef> {
    let mut found: Vec<(usize, &NoteRec)> = index
        .records()
        .filter(|r| r.kind_of() == Kind::Concept && r.path != concept.path)
        .filter_map(|r| {
            let shared = sharing(index, r).intersection(ideas).count();
            (shared > 0).then_some((shared, r))
        })
        .collect();
    found.sort_by_cached_key(|(shared, r)| (Reverse(*shared), name_key(r)));
    found
        .into_iter()
        .take(RELATED)
        .map(|(_, r)| item_ref(r))
        .collect()
}

/// Ideas of similar wording, topics or links that nothing ties to this one yet.
fn related_ideas(index: &Index, path: &str) -> Vec<ItemRef> {
    let tied: HashSet<&str> = index
        .ties_of(path)
        .into_iter()
        .map(|t| t.other.path.as_str())
        .collect();
    index
        .related(path, usize::MAX)
        .into_iter()
        .filter(|r| !r.linked && !tied.contains(r.path.as_str()))
        .filter_map(|r| index.get(&r.path))
        .filter(|r| r.kind_of().like_idea() && index.superseded(&r.path).is_none())
        .take(RELATED)
        .map(item_ref)
        .collect()
}

/// The ideas this one replaced, the last first.
fn replaced_by(index: &Index, path: &str) -> Vec<Replacement> {
    let mut found: Vec<Replacement> = index
        .records()
        .filter(|r| r.prop("superseded_by").is_some())
        .filter(|r| index.superseded(&r.path).is_some_and(|n| n.path == path))
        .map(|r| Replacement {
            item: item_ref(r),
            on: superseded_on(r),
        })
        .collect();
    found.sort_by(|a, b| b.on.cmp(&a.on).then(a.item.name.cmp(&b.item.name)));
    found
}

/// The sections of the page of a note or a board. `None` when there is neither at the path.
pub fn page(index: &Index, path: &str) -> Option<PageContext> {
    let item = match index.get(path) {
        Some(rec) => item_ref(rec),
        None => board_ref(&index.items().into_iter().find(|i| i.path == path)?.path),
    };
    let mut page = PageContext {
        item,
        folder: vault::folder_of(path).to_string(),
        ties: ties(index, path),
        sources: Vec::new(),
        texts: Vec::new(),
        ideas: Vec::new(),
        related: Vec::new(),
        used: Vec::new(),
        boards: index
            .canvases_showing(|file| file == path)
            .iter()
            .map(|p| board_ref(p))
            .collect(),
        superseded: None,
        replaces: Vec::new(),
    };
    let Some(rec) = index.get(path) else {
        return Some(page);
    };
    match rec.kind_of() {
        Kind::Source => {
            let all = index.source_ideas();
            let ideas = all.get(path).into_iter().flatten().map(String::as_str);
            page.ideas = ranked(index, ideas, &index.listed_ideas(rec));
            page.texts = texts_of(index, rec);
        }
        Kind::Idea | Kind::Own(_) => {
            page.sources = index
                .sources_of(rec)
                .into_iter()
                .map(|(source, passages)| IdeaSource {
                    item: item_ref(source),
                    passages: passages
                        .into_iter()
                        .map(|link| passage(index, link, &rec.path))
                        .collect(),
                })
                .collect();
            page.related = related_ideas(index, path);
            page.superseded = index.superseded(path).map(|item| Replacement {
                item,
                on: superseded_on(rec),
            });
            page.replaces = replaced_by(index, path);
        }
        Kind::Concept => {
            let ideas = sharing(index, rec);
            page.related = related_concepts(index, rec, &ideas);
            page.ideas = ranked(
                index,
                ideas.iter().map(String::as_str),
                &index.listed_ideas(rec),
            );
        }
        Kind::Journal | Kind::Note => {
            let all = index.source_ideas();
            let ideas = all.get(path).into_iter().flatten().map(String::as_str);
            page.ideas = ranked(index, ideas, &HashMap::new());
        }
        Kind::Question => {
            let mut seen = HashSet::from([rec.path.clone()]);
            page.used = rec
                .links_under("Notes used")
                .into_iter()
                .filter_map(|l| index.resolve(&l.target, &rec.path))
                .filter(|p| seen.insert(p.clone()))
                .filter_map(|p| index.get(&p))
                .map(item_ref)
                .collect();
        }
        Kind::Board => {}
    }
    Some(page)
}

/// Where a kind stands on a topic's page, after the ideas and the owner's kinds.
const TOPIC_ORDER: [Kind; 6] = [
    Kind::Source,
    Kind::Concept,
    Kind::Question,
    Kind::Note,
    Kind::Journal,
    Kind::Board,
];

/// The items with a topic or one nested under it, by kind; kinds with none are left out.
pub fn topic_items(index: &Index, topic: &str) -> Vec<TopicItems> {
    let mut recs: Vec<&NoteRec> = index
        .notes_with_tag(topic)
        .iter()
        .filter_map(|p| index.get(p))
        .filter(|r| r.is_item())
        .collect();
    recs.sort_by_cached_key(|r| (weight(r.importance()), name_key(r)));
    let own = index.own_kinds().map(|k| Kind::named(&k.name));
    std::iter::once(Kind::Idea)
        .chain(own)
        .chain(TOPIC_ORDER)
        .filter_map(|kind| {
            let items: Vec<ItemRef> = recs
                .iter()
                .filter(|r| r.kind_of() == kind)
                .map(|r| item_ref(r))
                .collect();
            (!items.is_empty()).then_some(TopicItems { kind, items })
        })
        .collect()
}

/// Ideas worth coming back to: of high importance, the longest unchanged first.
pub fn revisit(index: &Index, limit: usize) -> Vec<IdeaRef> {
    let mut recs: Vec<&NoteRec> = index
        .records()
        .filter(|r| r.kind_of() == Kind::Idea && r.importance() == Some(Importance::High))
        .collect();
    recs.sort_by_cached_key(|r| (r.mtime, name_key(r)));
    recs.into_iter()
        .take(limit)
        .map(|r| idea_ref(index, r))
        .collect()
}

fn answered(rec: &NoteRec) -> bool {
    match rec.prop("answered") {
        Some(PropValue::Checkbox(done)) => *done,
        Some(PropValue::Text(text)) => text.eq_ignore_ascii_case("true"),
        _ => false,
    }
}

/// The questions not marked answered, the last changed first.
pub fn open_questions(index: &Index) -> Vec<ItemRef> {
    let mut recs: Vec<&NoteRec> = index
        .records()
        .filter(|r| r.kind_of() == Kind::Question && !answered(r))
        .collect();
    recs.sort_by_cached_key(|r| (Reverse(r.mtime), name_key(r)));
    recs.into_iter().map(item_ref).collect()
}

/// How many items there are of every kind, also of those with none.
pub fn counts(index: &Index) -> BTreeMap<Kind, usize> {
    let mut out: BTreeMap<Kind, usize> = Kind::ALL.into_iter().map(|k| (k, 0)).collect();
    for rec in index.records().filter(|r| r.is_item()) {
        *out.entry(rec.kind_of()).or_default() += 1;
    }
    out.insert(Kind::Board, index.items().len());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::testing::{SAMPLE, fixture};

    const GAPS: &str = "Ideas/Gaps should grow.md";
    const TESTING: &str = "Ideas/Testing is a way of learning.md";
    const DIFFICULTIES: &str = "Sources/Desirable Difficulties.md";

    fn names<'a>(items: impl IntoIterator<Item = &'a ItemRef>) -> Vec<&'a str> {
        items.into_iter().map(|i| i.name.as_str()).collect()
    }

    fn idea_names(page: &PageContext) -> Vec<&str> {
        names(page.ideas.iter().map(|i| &i.item))
    }

    fn tied(
        page: &PageContext,
        direction: TieDirection,
    ) -> Vec<(Relation, &str, Option<Strength>)> {
        page.ties
            .iter()
            .filter(|t| t.direction == direction)
            .map(|t| (t.relation, t.item.name.as_str(), t.strength))
            .collect()
    }

    #[test]
    fn knowledge_each_item_has_its_kind_and_the_counts_are_right() {
        let (_d, _v, index) = fixture(SAMPLE);
        let kind = |p: &str| page(&index, p).unwrap().item.kind;
        assert_eq!(kind(DIFFICULTIES), Kind::Source);
        assert_eq!(kind(GAPS), Kind::Idea);
        assert_eq!(kind("Concepts/Effort.md"), Kind::Concept);
        assert_eq!(kind("Questions/Why does testing help.md"), Kind::Question);
        assert_eq!(kind("Journal/2026-10-14.md"), Kind::Journal);
        assert_eq!(kind("Notes/Reading habits.md"), Kind::Note);
        assert_eq!(kind("Map.canvas"), Kind::Board);
        assert!(page(&index, "Nowhere.md").is_none());
        assert_eq!(
            counts(&index).into_iter().collect::<Vec<_>>(),
            vec![
                (Kind::Source, 7),
                (Kind::Idea, 7),
                (Kind::Concept, 3),
                (Kind::Question, 2),
                (Kind::Journal, 3),
                (Kind::Note, 2),
                (Kind::Board, 1),
            ]
        );
    }

    #[test]
    fn knowledge_the_type_names_the_kind_and_never_the_folder() {
        let (_d, _v, index) = fixture(&[
            ("Journal/2026-01-01.md", "no type"),
            ("Ideas/A.md", "no type"),
            ("B.md", "---\ntype: Meeting\n---\nx"),
        ]);
        for path in ["Journal/2026-01-01.md", "Ideas/A.md", "B.md"] {
            assert_eq!(page(&index, path).unwrap().item.kind, Kind::Note, "{path}");
        }
    }

    #[test]
    fn knowledge_an_idea_gives_its_source_importance_and_connections_from_both_ends() {
        let (_d, _v, index) = fixture(SAMPLE);
        let gaps = page(&index, GAPS).unwrap();
        assert_eq!(gaps.sources[0].item.name, "Talk on Forgetting");
        assert_eq!(
            tied(&gaps, TieDirection::Out),
            vec![
                (
                    Relation::Supports,
                    "Testing is a way of learning",
                    Some(Strength::Medium)
                ),
                (
                    Relation::AppliesTo,
                    "Spaced repetition",
                    Some(Strength::Strong)
                ),
                (Relation::Source, "Talk on Forgetting", None),
            ]
        );
        assert_eq!(
            tied(&gaps, TieDirection::In),
            vec![(
                Relation::Contradicts,
                "Cramming buys a day",
                Some(Strength::Weak)
            )]
        );
        let incoming = gaps
            .ties
            .iter()
            .find(|t| t.direction == TieDirection::In)
            .unwrap();
        assert_eq!(
            incoming.context,
            "Study massed the evening before lasts long enough for the exam and not much longer."
        );
        assert_eq!(
            gaps.ties[0].context,
            "- Supports: [[Testing is a way of learning]] (medium)"
        );
        let idea = idea_ref(&index, index.get(GAPS).unwrap());
        assert_eq!(
            (idea.importance, idea.connections),
            (Some(Importance::High), 3)
        );

        // Found from the target too, with relation and strength.
        let concept = page(&index, "Concepts/Spaced repetition.md").unwrap();
        assert_eq!(
            tied(&concept, TieDirection::In),
            vec![
                (
                    Relation::Supports,
                    "Testing is a way of learning",
                    Some(Strength::Strong)
                ),
                (
                    Relation::AppliesTo,
                    "Gaps should grow",
                    Some(Strength::Strong)
                ),
            ]
        );
    }

    #[test]
    fn knowledge_a_line_of_another_shape_is_an_ordinary_link() {
        let (_d, _v, index) = fixture(&[
            (
                "A.md",
                "## Connections\n- Supports: [[B]]\n- Contradicts: [[C]] (weak)\n",
            ),
            ("B.md", "b"),
            ("C.md", "c"),
        ]);
        let ties = page(&index, "A.md").unwrap().ties;
        assert_eq!(names(ties.iter().map(|t| &t.item)), vec!["C"]);
        assert_eq!(index.backlinks("B.md").len(), 1);
        let strengths: Vec<Option<Strength>> =
            index.graph().edges.iter().map(|e| e.strength).collect();
        assert_eq!(strengths, vec![None, Some(Strength::Weak)]);
        assert_eq!(
            serde_json::to_value(&index.graph().edges[1]).unwrap(),
            serde_json::json!(["A.md", "C.md", "weak", "contradicts"])
        );
    }

    #[test]
    fn knowledge_a_source_ranks_its_ideas_and_names_its_text() {
        let (_d, _v, index) = fixture(SAMPLE);
        let source = page(&index, DIFFICULTIES).unwrap();
        // High importance first, each group in the order of the source's own list.
        assert_eq!(
            idea_names(&source),
            vec![
                "Testing is a way of learning",
                "Mixing kinds of problems",
                "Rereading feels like knowing",
            ]
        );
        // A text kept before there was a library is still found.
        assert_eq!(
            source.texts[0].path,
            "Sources/text/Desirable Difficulties (text).md"
        );
    }

    #[test]
    fn knowledge_the_rank_is_importance_then_the_list_then_the_name() {
        let idea =
            |importance: &str| format!("---\ntype: idea\nsource: \"[[S]]\"\n{importance}\n---\nx");
        let (high, low, none) = (idea("importance: high"), idea("importance: low"), idea(""));
        let (_d, _v, index) = fixture(&[
            (
                "S.md",
                "---\ntype: source\n---\n## Ideas\n- [[Z]]\n- [[Y]]\n## Other\n- [[A]]\n",
            ),
            ("A.md", &high),
            ("B.md", &low),
            ("N.md", &none),
            ("Y.md", &high),
            ("Z.md", &high),
        ]);
        assert_eq!(
            idea_names(&page(&index, "S.md").unwrap()),
            vec!["Z", "Y", "A", "B", "N"]
        );
    }

    #[test]
    fn knowledge_a_concept_lists_the_ideas_that_share_it() {
        let (_d, _v, index) = fixture(SAMPLE);
        let retrieval = page(&index, "Concepts/Retrieval practice.md").unwrap();
        assert_eq!(
            idea_names(&retrieval),
            vec!["Testing is a way of learning", "Mixing kinds of problems"]
        );
        assert_eq!(names(&retrieval.related), vec!["Effort"]);
    }

    #[test]
    fn knowledge_a_question_names_the_notes_used_and_an_item_its_boards_and_related_ideas() {
        let (_d, _v, index) = fixture(SAMPLE);
        let answered = page(&index, "Questions/Why does testing help.md").unwrap();
        assert_eq!(
            names(&answered.used),
            vec!["Testing is a way of learning", "Effort"]
        );
        assert_eq!(
            names(&open_questions(&index)),
            vec!["How long should the first gap be"]
        );
        let spaced = page(&index, "Concepts/Spaced repetition.md").unwrap();
        assert_eq!(names(&spaced.boards), vec!["Map"]);
        let testing = page(&index, TESTING).unwrap();
        assert!(testing.related.iter().all(|r| r.kind == Kind::Idea));
        let tied: Vec<&str> = names(testing.ties.iter().map(|t| &t.item));
        assert!(
            testing
                .related
                .iter()
                .all(|r| !tied.contains(&r.name.as_str()))
        );
    }

    #[test]
    fn knowledge_a_topic_lists_its_items_by_kind_with_nested_topics() {
        let (_d, _v, index) = fixture(SAMPLE);
        let found = topic_items(&index, "#Learning");
        let kinds: Vec<Kind> = found.iter().map(|g| g.kind).collect();
        assert_eq!(
            kinds,
            vec![
                Kind::Idea,
                Kind::Source,
                Kind::Concept,
                Kind::Question,
                Kind::Note
            ]
        );
        // Every idea is under `learning` or below it; the important ones first.
        assert_eq!(
            names(&found[0].items),
            vec![
                "Gaps should grow",
                "Mixing kinds of problems",
                "Testing is a way of learning",
                "Cramming buys a day",
                "Rereading feels like knowing",
            ]
        );
        assert!(topic_items(&index, "nothing").is_empty());
    }

    #[test]
    fn knowledge_worth_revisiting_is_important_and_longest_unchanged() {
        let (_d, vault, _) = fixture(SAMPLE);
        let set = |path: &str, seconds: u64| {
            std::fs::File::options()
                .write(true)
                .open(vault.abs(path).unwrap())
                .unwrap()
                .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds))
                .unwrap();
        };
        set("Ideas/Mixing kinds of problems.md", 1_000);
        set(GAPS, 2_000);
        set(TESTING, 3_000);
        let index = Index::build(&vault).unwrap();
        let found = revisit(&index, 2);
        assert_eq!(
            names(found.iter().map(|i| &i.item)),
            vec!["Mixing kinds of problems", "Gaps should grow"]
        );
    }

    #[test]
    fn knowledge_the_answers_follow_the_file() {
        let (_d, vault, mut index) = fixture(SAMPLE);
        let cramming = "Ideas/Cramming buys a day.md";
        let changed = vault
            .read(cramming)
            .unwrap()
            .replace("importance: low", "importance: high")
            .replace("(weak)", "(strong)");
        std::fs::write(vault.abs(cramming).unwrap(), changed).unwrap();
        index.update_file(&vault, cramming).unwrap();
        let talk = page(&index, "Sources/Talk on Forgetting.md").unwrap();
        assert_eq!(talk.ideas[1].importance, Some(Importance::High));
        assert_eq!(
            tied(&page(&index, GAPS).unwrap(), TieDirection::In),
            vec![(
                Relation::Contradicts,
                "Cramming buys a day",
                Some(Strength::Strong)
            )]
        );
        std::fs::remove_file(vault.abs(cramming).unwrap()).unwrap();
        index.update_file(&vault, cramming).unwrap();
        assert!(tied(&page(&index, GAPS).unwrap(), TieDirection::In).is_empty());
    }
}
