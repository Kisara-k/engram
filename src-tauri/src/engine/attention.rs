//! What Home remembers so that it neither nags nor repeats itself: since when a step is planned,
//! when its outcome was asked, which ideas were opened, seen or declined. One small file in the
//! app's data of the open second brain, never in a note; losing it only makes Home ask later.

use super::Engine;
use super::entries::{Entry, EntryQuery, What, entries};
use crate::changes;
use crate::error::Result;
use crate::knowledge::{self, Day, Less, Regard, Why};
use crate::lines::{ActionStep, StepState};
use crate::notes::Workspace;
use crate::vault;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

const FILE: &str = "home.json";
/// How many planned steps Home shows; the others wait.
const TRYING: usize = 3;
/// After asking about a step, answered "not yet" or ignored, it is left alone this long.
const QUIET_DAYS: Day = 7;
/// Ignored this often, a step is not asked about again.
const ASKED_MOST: u8 = 3;
/// What came of a step finished longer ago is forgotten.
const DONE_DAYS: Day = 30;

/// What is known of one step, planned or done.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct StepRegard {
    /// The day it was planned, or first seen planned.
    planned: Day,
    done: Option<Day>,
    asked: Option<Day>,
    /// Not asked about before this day.
    quiet_until: Day,
    /// How often it was asked about without an answer.
    ignored: u8,
    answered: bool,
}

impl StepRegard {
    fn planned(today: Day) -> StepRegard {
        StepRegard {
            planned: today,
            quiet_until: today + 1,
            ..StepRegard::default()
        }
    }

    fn may_be_asked(&self, today: Day) -> bool {
        !self.answered
            && self.quiet_until <= today
            && self.ignored < ASKED_MOST
            && self.done.is_none_or(|done| today - done <= DONE_DAYS)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Attention {
    steps: BTreeMap<String, StepRegard>,
    regard: Regard,
}

/// A step by its idea and its words: its line moves when the note is edited.
fn key(path: &str, text: &str) -> String {
    format!("{path}\n{text}")
}

impl Attention {
    fn file(config_dir: &Path, ws: &Workspace) -> PathBuf {
        changes::vault_data(config_dir, ws.vault.root()).join(FILE)
    }

    /// A file that is missing or broken gives nothing remembered.
    fn load(file: &Path) -> Attention {
        std::fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn save(&self, file: &Path) -> std::io::Result<()> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let temp = file.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&temp, serde_json::to_string(self)?)?;
        vault::retry(|| std::fs::rename(&temp, file)).inspect_err(|_| {
            let _ = std::fs::remove_file(&temp);
        })
    }

    /// A step was given another state or other words.
    fn step_changed(&mut self, path: &str, before: &ActionStep, after: &ActionStep, today: Day) {
        let known = self.steps.remove(&key(path, &before.text));
        let regard = match after.state {
            StepState::Planned if before.state == StepState::Planned => {
                known.unwrap_or_else(|| StepRegard::planned(today))
            }
            StepState::Planned => StepRegard::planned(today),
            StepState::Done if before.state == StepState::Done => match known {
                Some(known) => known,
                None => return,
            },
            StepState::Done => StepRegard {
                done: Some(today),
                quiet_until: today + 1,
                ignored: 0,
                ..known.unwrap_or_else(|| StepRegard::planned(today))
            },
            StepState::Suggested | StepState::Dropped => return,
        };
        self.steps.insert(key(path, &after.text), regard);
    }

    /// The planned steps Home shows, the longest planned first, and the one step whose outcome may
    /// be asked today.
    fn steps(&mut self, found: Vec<Entry>, today: Day) -> (Vec<Entry>, Option<Entry>) {
        let mut listed: Vec<(StepRegard, Entry)> = Vec::new();
        for entry in found {
            let key = key(&entry.path, &entry.text);
            let known = self.steps.get(&key).cloned();
            let regard = match (entry.state, known) {
                // Planned again after it was finished, or planned outside Home.
                (Some(StepState::Planned), known) => known
                    .filter(|k| !k.answered && k.done.is_none())
                    .unwrap_or_else(|| StepRegard::planned(today)),
                (_, Some(known)) => StepRegard {
                    done: known.done.or(Some(today)),
                    ..known
                },
                // Done before anything was remembered: not asked about.
                (_, None) => continue,
            };
            listed.push((regard, entry));
        }
        self.steps = listed
            .iter()
            .map(|(regard, entry)| (key(&entry.path, &entry.text), regard.clone()))
            .collect();
        listed.sort_by_key(|(regard, _)| regard.planned);
        let asked_today = listed.iter().any(|(r, _)| r.asked == Some(today));
        let ask = listed
            .iter()
            .filter(|(r, _)| !asked_today && r.may_be_asked(today))
            .min_by_key(|(r, _)| r.asked)
            .map(|(_, entry)| entry.clone());
        let trying = listed
            .into_iter()
            .map(|(_, entry)| entry)
            .filter(|e| e.state == Some(StepState::Planned))
            .take(TRYING)
            .collect();
        (trying, ask)
    }

    fn asked(&mut self, path: &str, text: &str, not_yet: bool, today: Day) {
        if let Some(regard) = self.steps.get_mut(&key(path, text)) {
            regard.asked = Some(today);
            regard.quiet_until = today + QUIET_DAYS;
            regard.ignored = if not_yet { 0 } else { regard.ignored + 1 };
        }
    }
}

/// What Home shows of the steps and of the ideas to come back to.
pub(super) struct Offered {
    pub trying: Vec<Entry>,
    pub ask: Option<Entry>,
    pub revisit: Vec<knowledge::Revisit>,
}

impl Engine {
    /// Reads what is remembered, lets `f` change it, and keeps it when it changed. Called while the
    /// workspace is held, so two changes never cross. That it could not be kept fails nothing.
    fn attention<T>(&self, ws: &Workspace, f: impl FnOnce(&mut Attention) -> T) -> T {
        let file = Attention::file(&self.inner.config_dir, ws);
        let before = Attention::load(&file);
        let mut now = before.clone();
        let out = f(&mut now);
        if now != before {
            let _ = now.save(&file);
        }
        out
    }

    pub(super) fn offered(&self, ws: &Workspace, revisit: usize) -> Result<Offered> {
        let query = EntryQuery {
            what: What::Steps,
            states: vec![StepState::Planned, StepState::Done],
            ..EntryQuery::default()
        };
        let steps = entries(ws, &query)?;
        let today = knowledge::today();
        Ok(self.attention(ws, |kept| {
            let (trying, ask) = kept.steps(steps, today);
            kept.regard.tidy(&ws.index, today);
            Offered {
                trying,
                ask,
                revisit: knowledge::revisit(&ws.index, &kept.regard, today, revisit),
            }
        }))
    }

    pub(super) fn step_changed(
        &self,
        ws: &Workspace,
        path: &str,
        before: &ActionStep,
        after: &ActionStep,
    ) {
        let today = knowledge::today();
        self.attention(ws, |kept| kept.step_changed(path, before, after, today));
    }

    /// What came of a step is written down; it is not asked about again.
    pub(super) fn step_answered(&self, ws: &Workspace, path: &str, text: &str) {
        let today = knowledge::today();
        self.attention(ws, |kept| {
            let regard = kept
                .steps
                .entry(key(path, text))
                .or_insert_with(|| StepRegard::planned(today));
            regard.answered = true;
            regard.done = Some(today);
            regard.asked = Some(today);
        });
    }

    /// Home showed the question about a step, or the owner said "not yet".
    pub fn step_asked(&self, path: &str, text: &str, not_yet: bool) -> Result<()> {
        let today = knowledge::today();
        self.with_ws(|ws| {
            self.attention(ws, |kept| kept.asked(path, text, not_yet, today));
            Ok(())
        })
    }

    /// The owner has the page of an idea before them.
    pub fn idea_opened(&self, path: &str) -> Result<()> {
        self.with_ws(|ws| {
            if ws.index.get(path).is_some_and(|r| r.kind_of().like_idea()) {
                self.attention(ws, |kept| kept.regard.opened(path, knowledge::today()));
            }
            Ok(())
        })
    }

    /// The owner has looked at an offered idea without opening it, or wants fewer offers like it.
    pub fn revisit_answer(&self, path: &str, less: Option<Why>) -> Result<()> {
        self.with_ws(|ws| {
            let topics: HashSet<String> = ws
                .index
                .get(path)
                .map(|rec| knowledge::topics_of(rec).cloned().collect())
                .unwrap_or_default();
            let today = knowledge::today();
            self.attention(ws, |kept| {
                kept.regard.seen(path, today);
                if let Some(why) = less {
                    kept.regard.less.push(Less {
                        path: path.to_string(),
                        topics: topics.into_iter().collect(),
                        why,
                        on: today,
                    });
                }
            });
            Ok(())
        })
    }

    /// Takes the answer to an offer back: the idea may be offered again.
    pub fn revisit_unanswer(&self, path: &str) -> Result<()> {
        self.with_ws(|ws| {
            self.attention(ws, |kept| kept.regard.unanswer(path));
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::{ItemRef, Kind};

    const TODAY: Day = 740_000;

    fn step(text: &str, state: StepState) -> ActionStep {
        ActionStep {
            text: text.into(),
            state,
            ..ActionStep::default()
        }
    }

    fn entry(text: &str, state: StepState) -> Entry {
        Entry {
            path: "Ideas/A.md".into(),
            line: 1,
            written: format!("- {text}"),
            text: text.into(),
            state: Some(state),
            origin: None,
            kind: None,
            passage: None,
            idea: ItemRef {
                path: "Ideas/A.md".into(),
                name: "A".into(),
                kind: Kind::Idea,
            },
            sources: Vec::new(),
            topics: Vec::new(),
            reasons: Vec::new(),
        }
    }

    fn words(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|e| e.text.as_str()).collect()
    }

    #[test]
    fn home_asks_what_came_of_one_step_a_day_and_leaves_an_ignored_one_alone() {
        use StepState::Planned;
        let mut kept = Attention::default();
        let home = |kept: &mut Attention, day: Day| {
            let steps = ["one", "two", "three", "four"].map(|t| entry(t, Planned));
            let (trying, ask) = kept.steps(steps.to_vec(), day);
            assert_eq!(words(&trying), ["one", "two", "three"]);
            ask.map(|a| a.text)
        };
        // Not on the day it is first seen planned.
        assert_eq!(home(&mut kept, TODAY), None);
        assert_eq!(home(&mut kept, TODAY + 1).as_deref(), Some("one"));
        kept.asked("Ideas/A.md", "one", false, TODAY + 1);
        // One a day, and then another step than the ignored one.
        assert_eq!(home(&mut kept, TODAY + 1), None);
        assert_eq!(home(&mut kept, TODAY + 2).as_deref(), Some("two"));
        for (day, text) in [(2, "two"), (3, "three"), (4, "four")] {
            kept.asked("Ideas/A.md", text, false, TODAY + day);
        }
        assert_eq!(home(&mut kept, TODAY + 5), None);
        assert_eq!(home(&mut kept, TODAY + 8).as_deref(), Some("one"));
        // Ignored often enough, it is not asked about at all; "not yet" is an answer.
        for day in [8, 15] {
            kept.asked("Ideas/A.md", "one", false, TODAY + day);
        }
        assert_eq!(home(&mut kept, TODAY + 100).as_deref(), Some("two"));
        kept.asked("Ideas/A.md", "one", true, TODAY + 100);
        assert!(kept.steps["Ideas/A.md\none"].may_be_asked(TODAY + 107));
    }

    #[test]
    fn home_follows_a_step_through_its_states_and_words() {
        use StepState::{Done, Planned, Suggested};
        let path = "Ideas/A.md";
        let mut kept = Attention::default();
        kept.step_changed(path, &step("nap", Suggested), &step("nap", Planned), TODAY);
        let said = "When it is noon, I will nap";
        kept.step_changed(path, &step("nap", Planned), &step(said, Planned), TODAY + 3);
        assert_eq!(kept.steps[&key(path, said)].planned, TODAY);
        assert_eq!(kept.steps.len(), 1);

        // Done is asked about from the next day, for a while.
        kept.step_changed(path, &step(said, Planned), &step(said, Done), TODAY + 3);
        let done = vec![entry(said, Done)];
        let (trying, ask) = kept.steps(done.clone(), TODAY + 3);
        assert!(trying.is_empty() && ask.is_none());
        assert!(kept.steps(done.clone(), TODAY + 4).1.is_some());
        assert!(kept.steps(done, TODAY + 60).1.is_none());

        // One done before anything was remembered is never asked about.
        let mut empty = Attention::default();
        assert!(empty.steps(vec![entry("old", Done)], TODAY).1.is_none());
        assert!(empty.steps.is_empty());

        // Planned again, it starts over.
        kept.steps.get_mut(&key(path, said)).unwrap().answered = true;
        let (trying, _) = kept.steps(vec![entry(said, Planned)], TODAY + 61);
        assert_eq!(trying.len(), 1);
        assert_eq!(
            kept.steps[&key(path, said)],
            StepRegard::planned(TODAY + 61)
        );
    }
}
