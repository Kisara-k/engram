//! When an idea comes up again, by FSRS. The only code that knows the scheduler crate; `rs-fsrs` is
//! the one without the training part. It keeps whole days: an idea is asked about once a day at most.

use chrono::{Days, NaiveDate, NaiveTime};
use rs_fsrs::{Card, FSRS, Parameters, Rating, State};
use serde::{Deserialize, Serialize};

/// The chance of still having an idea when it comes up again.
const RETENTION: f64 = 0.85;
/// No idea kept in mind is left alone for longer than a year.
const LONGEST: i32 = 365;

/// How well one idea is held.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    pub stability: f64,
    pub difficulty: f64,
    pub reviewed: NaiveDate,
}

/// What one answer does to it, and the day the idea may come up again.
pub fn after(memory: Option<&Memory>, had_it: bool, today: NaiveDate) -> (Memory, NaiveDate) {
    let at = |day: NaiveDate| day.and_time(NaiveTime::MIN).and_utc();
    let card = match memory {
        Some(memory) => Card {
            stability: memory.stability,
            difficulty: memory.difficulty,
            // A clock that was set back gives no negative wait.
            last_review: at(memory.reviewed.min(today)),
            state: State::Review,
            ..Card::default()
        },
        None => Card::default(),
    };
    let scheduler = FSRS::new(Parameters {
        request_retention: RETENTION,
        maximum_interval: LONGEST,
        enable_short_term: false,
        ..Parameters::default()
    });
    let rating = if had_it { Rating::Good } else { Rating::Again };
    let next = scheduler.next(card, at(today), rating).card;
    let wait = next.scheduled_days.clamp(1, LONGEST.into()).unsigned_abs();
    let memory = Memory {
        stability: next.stability,
        difficulty: next.difficulty,
        reviewed: today,
    };
    (memory, today + Days::new(wait))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_grow_while_it_is_had_and_shrink_when_it_is_not() {
        let mut today: NaiveDate = "2026-12-29".parse().unwrap();
        let mut memory = None;
        let mut waits = Vec::new();
        for _ in 0..12 {
            let (next, due) = after(memory.as_ref(), true, today);
            waits.push((due - today).num_days());
            memory = Some(next);
            today = due;
        }
        assert!((3..=8).contains(&waits[0]), "{waits:?}");
        assert!(waits.windows(2).all(|w| w[0] <= w[1]), "{waits:?}");
        assert!(waits[2] > 3 * waits[0], "{waits:?}");
        assert_eq!(*waits.last().unwrap(), i64::from(LONGEST));

        let (missed, soon) = after(memory.as_ref(), false, today);
        let soon = (soon - today).num_days();
        assert!((1..=60).contains(&soon), "{soon}");
        let (_, later) = after(memory.as_ref(), true, today);
        assert!((later - today).num_days() > soon);
        assert!(missed.stability < memory.unwrap().stability);
    }

    #[test]
    fn a_first_miss_comes_back_the_next_day() {
        let today: NaiveDate = "2026-12-29".parse().unwrap();
        let (memory, due) = after(None, false, today);
        assert_eq!((due - today).num_days(), 1);
        // Answered again on the same day, or with the clock set back: still later than today.
        assert!(after(Some(&memory), true, today).1 > today);
        let before = today - Days::new(5);
        assert!(after(Some(&memory), true, before).1 > before);
    }
}
