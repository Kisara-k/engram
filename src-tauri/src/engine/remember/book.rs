//! What is kept about the ideas in mind, in the app's own folder for the second brain
//! (`remember.json`): their questions, when each may come up, and what was asked today. Losing it
//! only starts the waits again. Pure but for the file.

use super::spacing::{self, Memory};
use crate::error::{AppError, Result};
use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

/// Questions a day, whatever became of them.
pub const A_DAY: usize = 3;
/// "Not now" leaves the idea alone for this long, so that it is not the first thing tomorrow.
const NOT_NOW: Days = Days::new(3);
/// Refused questions kept to steer the next one.
const REFUSED: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Recalled {
    HadIt,
    NotQuite,
    NotNow,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub text: String,
    /// The second idea it asks about.
    #[serde(default)]
    pub with: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    /// The note's fingerprint when last seen, by which a renamed note is known again.
    pub hash: u64,
    pub due: NaiveDate,
    /// When it last came up.
    #[serde(default)]
    pub offered: Option<NaiveDate>,
    #[serde(default)]
    pub memory: Option<Memory>,
    /// The written question; without one a plain one is made from the title.
    #[serde(default)]
    pub question: Option<Question>,
    #[serde(default)]
    pub refused: Vec<String>,
}

/// The question that is up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    pub path: String,
    pub question: Question,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Day {
    pub date: Option<NaiveDate>,
    /// The ideas already asked about.
    pub asked: Vec<String>,
    pub now: Option<Asked>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub ideas: BTreeMap<String, Kept>,
    pub day: Day,
}

/// An idea with the property, as the second brain holds it now.
#[derive(Debug, Clone)]
pub struct InMind {
    pub path: String,
    pub hash: u64,
    pub topics: Vec<String>,
    /// False for one that a newer idea replaces.
    pub askable: bool,
}

impl Book {
    /// A missing or damaged file gives an empty book.
    pub fn load(file: &Path) -> Result<Book> {
        match std::fs::read(file) {
            Ok(data) => Ok(serde_json::from_slice(&data).unwrap_or_default()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Book::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(&self, file: &Path) -> Result<()> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let data =
            serde_json::to_vec_pretty(self).map_err(|e| AppError::new("io", e.to_string()))?;
        let temp = file.with_extension("json.tmp");
        std::fs::write(&temp, data)?;
        std::fs::rename(&temp, file)?;
        Ok(())
    }

    /// Takes in what is kept in mind now. An idea new to the book comes up tomorrow at the earliest;
    /// one that was let go keeps its place here, so that taking it back changes nothing.
    pub fn sync(&mut self, kept: &[InMind], exists: impl Fn(&str) -> bool, today: NaiveDate) {
        if self.day.date != Some(today) {
            self.day = Day {
                date: Some(today),
                ..Day::default()
            };
        }
        for idea in kept {
            if let Some(entry) = self.ideas.get_mut(&idea.path) {
                entry.hash = idea.hash;
                continue;
            }
            let renamed = self
                .ideas
                .iter()
                .find(|(path, entry)| entry.hash == idea.hash && !exists(path))
                .map(|(path, _)| path.clone());
            let earlier = renamed.and_then(|old| {
                for path in self.day.asked.iter_mut().filter(|p| **p == old) {
                    *path = idea.path.clone();
                }
                if let Some(now) = self.day.now.as_mut().filter(|now| now.path == old) {
                    now.path = idea.path.clone();
                }
                self.ideas.remove(&old)
            });
            let entry = earlier.unwrap_or_else(|| Kept {
                hash: idea.hash,
                due: today + Days::new(1),
                offered: None,
                memory: None,
                question: None,
                refused: Vec::new(),
            });
            self.ideas.insert(idea.path.clone(), entry);
        }
    }

    /// The idea to ask about now: the one already up, else one that may come up again. Ideas of
    /// other topics than today's go first, then those not seen for longest.
    pub fn pick(&mut self, kept: &[InMind], today: NaiveDate) -> Option<String> {
        let askable: Vec<&InMind> = kept.iter().filter(|i| i.askable).collect();
        if let Some(now) = &self.day.now {
            if askable.iter().any(|i| i.path == now.path) {
                return Some(now.path.clone());
            }
            self.day.now = None;
        }
        if self.day.asked.len() >= A_DAY {
            return None;
        }
        let area = |topic: &str| topic.split('/').next().unwrap_or_default().to_string();
        let seen: HashSet<&str> = kept
            .iter()
            .filter(|i| self.day.asked.contains(&i.path))
            .flat_map(|i| i.topics.iter().map(String::as_str))
            .collect();
        let areas: HashSet<String> = seen.iter().map(|t| area(t)).collect();
        askable
            .into_iter()
            .filter(|i| !self.day.asked.contains(&i.path))
            .filter_map(|i| Some((i, self.ideas.get(&i.path)?)))
            .filter(|(_, entry)| entry.due <= today)
            .min_by_key(|(i, entry)| {
                (
                    i.topics.iter().any(|t| seen.contains(t.as_str())),
                    i.topics.iter().any(|t| areas.contains(&area(t))),
                    entry.offered,
                    entry.due,
                    i.path.as_str(),
                )
            })
            .map(|(i, _)| i.path.clone())
    }

    /// Puts a question up.
    pub fn put_up(&mut self, path: &str, question: Question, today: NaiveDate) {
        if let Some(entry) = self.ideas.get_mut(path) {
            entry.offered = Some(today);
        }
        self.day.now = Some(Asked {
            path: path.to_string(),
            question,
        });
    }

    /// Whether the question about this idea is the one that is up.
    pub fn is_up(&self, path: &str) -> bool {
        self.day.now.as_ref().is_some_and(|now| now.path == path)
    }

    /// Takes an answer to the question that is up; one to any other, as a key pressed twice, does
    /// nothing.
    pub fn answer(&mut self, path: &str, outcome: Recalled, today: NaiveDate) {
        if !self.is_up(path) {
            return;
        }
        self.day.now = None;
        self.day.asked.push(path.to_string());
        let Some(entry) = self.ideas.get_mut(path) else {
            return;
        };
        entry.due = match outcome {
            Recalled::NotNow => today + NOT_NOW,
            _ => {
                let had_it = outcome == Recalled::HadIt;
                let (memory, due) = spacing::after(entry.memory.as_ref(), had_it, today);
                entry.memory = Some(memory);
                due
            }
        };
    }

    /// Drops the question that is up as a bad one.
    pub fn refuse(&mut self, path: &str) {
        let up = self.day.now.as_ref().filter(|now| now.path == path);
        if let (Some(now), Some(entry)) = (up, self.ideas.get_mut(path)) {
            entry.refused.push(now.question.text.clone());
            let over = entry.refused.len().saturating_sub(REFUSED);
            entry.refused.drain(..over);
            entry.question = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(n: u64) -> NaiveDate {
        "2026-12-01".parse::<NaiveDate>().unwrap() + Days::new(n)
    }

    fn idea(name: &str, topic: &str) -> InMind {
        InMind {
            path: format!("Ideas/{name}.md"),
            hash: name.bytes().map(u64::from).sum(),
            topics: vec![topic.to_string()],
            askable: true,
        }
    }

    /// The next question on a day; the path of its idea.
    fn next(book: &mut Book, kept: &[InMind], today: NaiveDate) -> Option<String> {
        book.sync(kept, |path| kept.iter().any(|i| i.path == path), today);
        let path = book.pick(kept, today)?;
        let question = Question {
            text: "Why?".into(),
            with: None,
        };
        book.put_up(&path, question, today);
        Some(path)
    }

    #[test]
    fn three_a_day_and_the_rest_simply_wait() {
        let kept: Vec<InMind> = ["A", "B", "C", "D", "E"].map(|n| idea(n, "x")).into();
        let mut book = Book::default();
        // Not on the day it was kept.
        assert_eq!(next(&mut book, &kept, day(0)), None);
        let mut first = Vec::new();
        for outcome in [Recalled::HadIt, Recalled::NotNow, Recalled::NotQuite] {
            let path = next(&mut book, &kept, day(1)).unwrap();
            // It stays up until it is answered.
            assert_eq!(next(&mut book, &kept, day(1)).as_ref(), Some(&path));
            book.answer(&path, outcome, day(1));
            // The same key pressed twice counts once.
            book.answer(&path, outcome, day(1));
            first.push(path);
        }
        assert_eq!(next(&mut book, &kept, day(1)), None);
        assert_eq!(first, ["Ideas/A.md", "Ideas/B.md", "Ideas/C.md"]);
        // The next day starts with those not seen yet.
        for name in ["Ideas/D.md", "Ideas/E.md", "Ideas/C.md"] {
            let path = next(&mut book, &kept, day(2)).unwrap();
            assert_eq!(path, name);
            book.answer(&path, Recalled::HadIt, day(2));
        }
        assert_eq!(next(&mut book, &kept, day(2)), None);
    }

    #[test]
    fn an_ignored_question_makes_way_the_next_day() {
        let kept = [idea("A", "x"), idea("B", "x")];
        let mut book = Book::default();
        next(&mut book, &kept, day(0));
        let one = next(&mut book, &kept, day(1)).unwrap();
        assert_ne!(next(&mut book, &kept, day(2)).unwrap(), one);
        assert_eq!(next(&mut book, &kept, day(3)).unwrap(), one);
    }

    #[test]
    fn topics_are_mixed_and_replaced_ideas_left_out() {
        let mut kept = vec![
            idea("A", "learning/memory"),
            idea("B", "learning/memory"),
            idea("C", "learning/practice"),
            idea("D", "sleep"),
            idea("E", "food"),
        ];
        kept[4].askable = false;
        let mut book = Book::default();
        next(&mut book, &kept, day(0));
        let mut order = Vec::new();
        while let Some(path) = next(&mut book, &kept, day(1)) {
            book.answer(&path, Recalled::HadIt, day(1));
            order.push(path);
        }
        assert_eq!(order, ["Ideas/A.md", "Ideas/D.md", "Ideas/C.md"]);
    }

    #[test]
    fn a_renamed_idea_keeps_its_place_and_one_let_go_is_not_asked() {
        let kept = [idea("A", "x")];
        let mut book = Book::default();
        next(&mut book, &kept, day(0));
        next(&mut book, &kept, day(1)).unwrap();
        book.answer("Ideas/A.md", Recalled::HadIt, day(1));
        let held = book.ideas["Ideas/A.md"].clone();

        let mut renamed = kept.clone();
        renamed[0].path = "Ideas/A better name.md".into();
        assert_eq!(next(&mut book, &renamed, day(2)), None);
        assert_eq!(book.ideas["Ideas/A better name.md"], held);
        assert_eq!(book.ideas.len(), 1);

        // Let go when its day comes, and taken back.
        assert_eq!(next(&mut book, &[], held.due), None);
        assert!(next(&mut book, &renamed, held.due).is_some());
    }

    #[test]
    fn a_damaged_file_only_starts_again() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("deep/remember.json");
        assert_eq!(Book::load(&file).unwrap(), Book::default());
        let mut book = Book::default();
        next(&mut book, &[idea("A", "x")], day(0));
        next(&mut book, &[idea("A", "x")], day(1)).unwrap();
        book.answer("Ideas/A.md", Recalled::NotQuite, day(1));
        book.save(&file).unwrap();
        assert_eq!(Book::load(&file).unwrap(), book);
        std::fs::write(&file, "{").unwrap();
        assert_eq!(Book::load(&file).unwrap(), Book::default());
    }
}
