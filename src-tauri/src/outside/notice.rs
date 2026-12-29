//! Which finished requests Windows tells of, and in what words: added sources and requests that
//! took long, several that finish together as one.

use crate::requests::State;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// A request that is no source is told of when it ran at least this long.
const LONG: Duration = Duration::from_secs(30);
/// Those that finish within this time of each other are told of together.
pub const TOGETHER: Duration = Duration::from_secs(5);

const SHOWN_CHARS: usize = 180;

#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    Review,
    Done,
    Failed,
}

#[derive(Debug, PartialEq)]
pub struct Notice {
    pub title: String,
    pub body: String,
}

#[derive(Default)]
pub struct Notices {
    running: HashMap<i64, Instant>,
    finished: Vec<(i64, End, String)>,
}

impl Notices {
    /// Takes note of a request as it is now. True when it has just finished and will be told of.
    /// `away`: Engram is not in front.
    pub fn saw(
        &mut self,
        id: i64,
        state: State,
        source: bool,
        away: bool,
        says: &str,
        now: Instant,
    ) -> bool {
        let end = match state {
            State::Running => {
                self.running.entry(id).or_insert(now);
                return false;
            }
            State::NeedsReview => End::Review,
            State::Done => End::Done,
            State::Failed => End::Failed,
            State::Waiting | State::NeedsAnswer | State::Cancelled => {
                self.running.remove(&id);
                return false;
            }
        };
        // One that was not seen running finished before, or by the owner's own hand.
        let Some(since) = self.running.remove(&id) else {
            return false;
        };
        let told = away && (source || now.duration_since(since) >= LONG);
        if told {
            self.finished.retain(|(other, ..)| *other != id);
            self.finished.push((id, end, says.trim().to_string()));
        }
        told
    }

    /// The one notice for all that finished since the last.
    pub fn take(&mut self) -> Option<Notice> {
        let finished = std::mem::take(&mut self.finished);
        if let [(_, end, says)] = finished.as_slice() {
            let title = match end {
                End::Review => "Ready for your review",
                End::Done => "Finished",
                End::Failed => "Could not finish",
            };
            return Some(Notice {
                title: title.into(),
                body: short(says),
            });
        }
        if finished.is_empty() {
            return None;
        }
        let count = |wanted: End| finished.iter().filter(|(_, end, _)| *end == wanted).count();
        let body = [
            (count(End::Review), "ready for your review"),
            (count(End::Done), "done"),
            (count(End::Failed), "could not finish"),
        ]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, what)| format!("{n} {what}"))
        .collect::<Vec<_>>()
        .join(", ");
        Some(Notice {
            title: format!("{} requests have finished", finished.len()),
            body: format!("{body}."),
        })
    }
}

fn short(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match text.char_indices().nth(SHOWN_CHARS) {
        Some((end, _)) => format!("{}...", text[..end].trim_end()),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notice_tells_of_a_source_and_of_long_work_only() {
        let mut notices = Notices::default();
        let start = Instant::now();
        let (soon, late) = (start + Duration::from_secs(3), start + LONG);
        for id in 1..=5 {
            assert!(!notices.saw(id, State::Running, id == 1, true, "", start));
        }
        // Progress lines come while it runs; the start counts.
        notices.saw(3, State::Running, false, true, "", soon);
        assert!(notices.saw(
            1,
            State::NeedsReview,
            true,
            true,
            "12 ideas from \"Focus\"",
            soon
        ));
        let notice = notices.take().unwrap();
        assert_eq!(notice.title, "Ready for your review");
        assert_eq!(notice.body, "12 ideas from \"Focus\"");
        assert!(!notices.saw(2, State::Done, false, true, "Quick", soon));
        assert!(notices.saw(3, State::Done, false, true, "Slow", late));
        // The owner is looking, asked or stopped it.
        assert!(!notices.saw(4, State::Done, false, false, "Seen", late));
        assert!(!notices.saw(5, State::Cancelled, false, true, "Stopped", late));
        assert!(notices.take().is_some());
        // A review the owner saves was not running.
        assert!(!notices.saw(1, State::Done, true, true, "Saved", late));
        assert_eq!(notices.take(), None);
    }

    #[test]
    fn notice_is_one_for_several() {
        let mut notices = Notices::default();
        let now = Instant::now();
        for (id, state) in [
            (1, State::NeedsReview),
            (2, State::NeedsReview),
            (3, State::Failed),
        ] {
            notices.saw(id, State::Running, true, true, "", now);
            assert!(notices.saw(id, state, true, true, "x", now));
        }
        assert_eq!(
            notices.take().unwrap(),
            Notice {
                title: "3 requests have finished".into(),
                body: "2 ready for your review, 1 could not finish.".into(),
            }
        );
        assert_eq!(notices.take(), None);
        assert!(short(&"é ".repeat(400)).ends_with("..."));
    }
}
