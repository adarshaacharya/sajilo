//! Moving a saved plan to another day or time, or by a number of days, from
//! words like "चार दिन पछि सार".
//!
//! "Four days later" can count from today or from the day the plan is on, and
//! people mean both. Where the two come to different days, both are offered.

use chrono::Duration;
use serde::{Deserialize, Serialize};

use crate::calendar::bikram_sambat::{gregorian_date_from, nepali_date_from};
use crate::calendar::nepali_date::NepaliDate;
use crate::called::titled;
use crate::planner::{DayPlan, PlanTime, Recurrence};
use crate::said_day::months_on;

/// Further than this is a misheard number, not a plan being put off.
const MOST_DAYS: u32 = 366;
const MOST_MONTHS: u32 = 12;

/// What a day was counted from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub enum CountedFrom {
    Today,
    /// The day the plan is on.
    Plan,
    /// Nothing: the day itself was named.
    Named,
}

/// A day and time a plan could be moved to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub struct MovedDay {
    pub date: NepaliDate,
    /// Its own when no other was said.
    pub time: Option<PlanTime>,
    pub counted_from: CountedFrom,
}

/// Where a plan is to be put, as it was said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Put {
    /// `None` leaves it on its day.
    pub to: Option<MoveTo>,
    /// None leaves it at its time. Two where morning or evening wasn't said.
    pub times: Vec<PlanTime>,
    pub asked_at: PlanTime,
}

impl Put {
    pub const fn on(to: MoveTo, asked_at: PlanTime) -> Self {
        Self {
            to: Some(to),
            times: Vec::new(),
            asked_at,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveTo {
    /// So much later, or earlier: from today or from its own day.
    By(Length),
    /// A day that was named.
    On(NepaliDate),
}

/// How far a plan is moved: later, or earlier when below zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Length {
    Days(i32),
    /// Months of Bikram Sambat, as people in Nepal count them.
    Months(i32),
}

impl Length {
    fn after(self, start: NepaliDate) -> Option<NepaliDate> {
        let start = gregorian_date_from(start).ok()?;
        let day = match self {
            Self::Days(days) => start.checked_add_signed(Duration::days(days.into())),
            Self::Months(months) => months_on(start, months),
        };
        nepali_date_from(day?).ok()
    }

    /// `None` for nothing, or too much of it.
    fn is_later(self) -> Option<bool> {
        let (amount, most) = match self {
            Self::Days(days) => (days, MOST_DAYS),
            Self::Months(months) => (months, MOST_MONTHS),
        };
        (amount != 0 && amount.unsigned_abs() <= most).then_some(amount > 0)
    }
}

/// Where `put` can mean for `plan`. Empty when it is there already, or when
/// that is over or no day at all.
pub fn moved(plan: &DayPlan, put: &Put, today: NepaliDate) -> Vec<MovedDay> {
    let own = |from| vec![(plan.date, from)];
    let days = match put.to {
        None => own(CountedFrom::Plan),
        Some(MoveTo::On(date)) if date == plan.date && !put.times.is_empty() => {
            own(CountedFrom::Named)
        }
        Some(MoveTo::On(date)) => moved_to(plan.date, today, date),
        Some(MoveTo::By(length)) => moved_by(plan.date, today, length),
    };
    let times: Vec<Option<PlanTime>> = if put.times.is_empty() {
        vec![plan.time]
    } else {
        put.times.iter().copied().map(Some).collect()
    };
    let is_over = |moved: &MovedDay| {
        let at = (!put.times.is_empty()).then_some(moved.time).flatten();
        moved.date < today || moved.date == today && at.is_some_and(|at| at <= put.asked_at)
    };
    days.into_iter()
        .flat_map(|(date, counted_from)| {
            times.iter().map(move |time| MovedDay {
                date,
                time: *time,
                counted_from,
            })
        })
        .filter(|moved| (moved.date, moved.time) != (plan.date, plan.time) && !is_over(moved))
        .collect()
}

/// The days "that much later" can mean for a plan on `plan`, soonest first.
/// Only days after the one it is on and not in the past, since "later" is
/// neither. "Earlier" only ever counts from the plan: nothing is moved to
/// before today. Empty when it comes to nothing, or too much.
fn moved_by(plan: NepaliDate, today: NepaliDate, length: Length) -> Vec<(NepaliDate, CountedFrom)> {
    let starts: &[(NepaliDate, CountedFrom)] = match length.is_later() {
        None => &[],
        Some(true) => &[(today, CountedFrom::Today), (plan, CountedFrom::Plan)],
        Some(false) => &[(plan, CountedFrom::Plan)],
    };
    let mut found: Vec<_> = starts
        .iter()
        .filter_map(|&(start, from)| length.after(start).map(|date| (date, from)))
        .filter(|(date, _)| *date >= today && length.is_later() == Some(*date > plan))
        .collect();
    found.sort_by_key(|(date, _)| *date);
    found.dedup_by_key(|(date, _)| *date);
    found
}

/// The one day that was named, unless the plan is on it already or it has
/// gone by.
fn moved_to(
    plan: NepaliDate,
    today: NepaliDate,
    date: NepaliDate,
) -> Vec<(NepaliDate, CountedFrom)> {
    (date != plan && date >= today && gregorian_date_from(date).is_ok())
        .then_some((date, CountedFrom::Named))
        .into_iter()
        .collect()
}

/// The unfinished one-time plans called `title`, soonest first. A repeating
/// plan has no single day to move, so it isn't among them.
pub fn plans_called<'a>(plans: &'a [DayPlan], title: &str) -> Vec<&'a DayPlan> {
    let open = plans
        .iter()
        .filter(|plan| plan.recurrence == Recurrence::None && !plan.is_done_on(plan.date));
    named(open, title)
}

/// Every plan called `title`, repeating and finished ones too.
pub fn any_called<'a>(plans: &'a [DayPlan], title: &str) -> Vec<&'a DayPlan> {
    named(plans.iter(), title)
}

fn named<'a>(plans: impl Iterator<Item = &'a DayPlan>, title: &str) -> Vec<&'a DayPlan> {
    let mut found = titled(plans, |plan| &plan.title, title);
    found.sort_by_key(|plan| plan.date);
    found
}

#[cfg(test)]
mod tests {
    use chrono::DateTime;

    use super::*;

    const fn poush(day: u32) -> NepaliDate {
        NepaliDate {
            year: 2083,
            month: 9,
            day,
        }
    }

    fn meant(plan: NepaliDate, today: NepaliDate, days: i32) -> Vec<(u32, CountedFrom)> {
        moved_by(plan, today, Length::Days(days))
            .into_iter()
            .map(|(date, from)| (date.day, from))
            .collect()
    }

    #[test]
    fn four_days_later_can_be_two_days() {
        assert_eq!(
            meant(poush(13), poush(12), 4),
            [(16, CountedFrom::Today), (17, CountedFrom::Plan)]
        );
    }

    #[test]
    fn a_plan_for_today_leaves_nothing_to_ask() {
        assert_eq!(meant(poush(12), poush(12), 4), [(16, CountedFrom::Today)]);
    }

    #[test]
    fn a_day_before_the_plans_own_is_not_later() {
        assert_eq!(meant(poush(20), poush(12), 4), [(24, CountedFrom::Plan)]);
    }

    #[test]
    fn an_overdue_plan_is_never_moved_into_the_past() {
        assert_eq!(meant(poush(5), poush(12), 4), [(16, CountedFrom::Today)]);
    }

    #[test]
    fn days_run_on_into_the_next_month() {
        let last = moved_by(poush(29), poush(12), Length::Days(4))[0].0;
        assert_eq!((last.month, last.day), (10, 3));
    }

    #[test]
    fn no_days_or_too_many_move_nothing() {
        for days in [0, 367, -367, i32::MIN, i32::MAX] {
            assert_eq!(meant(poush(13), poush(12), days), [], "{days}");
        }
        let months = Length::Months(i32::MAX);
        assert!(moved_by(poush(13), poush(12), months).is_empty());
    }

    #[test]
    fn earlier_counts_from_the_plan_and_never_into_the_past() {
        assert_eq!(meant(poush(20), poush(12), -2), [(18, CountedFrom::Plan)]);
        assert_eq!(meant(poush(13), poush(12), -2), []);
    }

    #[test]
    fn a_month_later_is_the_same_day_of_the_next_one() {
        let moved = moved_by(poush(13), poush(12), Length::Months(1));
        let days: Vec<_> = moved
            .iter()
            .map(|(date, _)| (date.month, date.day))
            .collect();
        assert_eq!(days, [(10, 12), (10, 13)]);
    }

    #[test]
    fn a_named_day_is_the_only_one_unless_it_moves_nothing() {
        let to = |day| moved_to(poush(13), poush(12), poush(day)).len();
        assert_eq!((to(20), to(12)), (1, 1));
        assert_eq!((to(13), to(11), to(40)), (0, 0, 0));
    }

    fn plan(id: &str, title: &str, day: u32) -> DayPlan {
        DayPlan {
            id: id.to_owned(),
            date: poush(day),
            title: title.to_owned(),
            time: None,
            reminder: None,
            note: String::new(),
            recurrence: Recurrence::None,
            created_at: DateTime::UNIX_EPOCH,
            done: std::collections::BTreeSet::default(),
        }
    }

    #[test]
    fn a_plan_is_put_at_a_time_that_is_new_and_not_over() {
        let at = |hour| PlanTime { hour, minute: 0 };
        let put = |day, to: Option<u32>, times: &[u32]| -> Vec<(u32, u32)> {
            let plan = DayPlan {
                time: Some(at(10)),
                ..plan("a", "Doctor", day)
            };
            let put = Put {
                to: to.map(|day| MoveTo::On(poush(day))),
                times: times.iter().copied().map(at).collect(),
                asked_at: at(9),
            };
            moved(&plan, &put, poush(12))
                .iter()
                .map(|moved| (moved.date.day, moved.time.unwrap().hour))
                .collect()
        };
        assert_eq!(put(13, None, &[18]), [(13, 18)]);
        assert_eq!(put(13, Some(14), &[18]), [(14, 18)]);
        assert_eq!(put(13, Some(13), &[18]), [(13, 18)], "the day it is on");
        assert_eq!(put(13, Some(14), &[]), [(14, 10)], "keeps its time");
        assert_eq!(put(13, None, &[6, 18]), [(13, 6), (13, 18)]);
        assert_eq!(
            put(12, None, &[6, 18]),
            [(12, 18)],
            "six this morning is over"
        );
        assert_eq!(put(13, None, &[10]), [], "it is there already");
        assert_eq!(put(5, None, &[18]), [], "its day is over");
        assert_eq!(put(5, Some(12), &[]), [(12, 10)], "only the day was said");
        assert_eq!(put(13, None, &[]), []);
    }

    fn ids(plans: &[DayPlan], title: &str) -> Vec<String> {
        plans_called(plans, title)
            .iter()
            .map(|plan| plan.id.clone())
            .collect()
    }

    #[test]
    fn the_exact_name_wins_over_one_that_has_it() {
        let plans = [
            plan("a", "Doctor visit for aama", 13),
            plan("b", "Doctor Visit", 20),
        ];
        assert_eq!(ids(&plans, "doctor visit "), ["b"]);
        assert_eq!(ids(&plans, "doctor"), ["a", "b"]);
        assert!(ids(&plans, "dentist").is_empty());
        assert!(ids(&plans, " ").is_empty());
    }

    #[test]
    fn a_name_is_found_by_its_words_in_either_script() {
        let plans = [
            plan("a", "Dentist ko appointment", 13),
            plan("b", "पोखरा टिकट", 20),
        ];
        assert_eq!(ids(&plans, "appointment dentist"), ["a"]);
        assert_eq!(ids(&plans, "dentist appointment"), ["a"]);
        assert_eq!(ids(&plans, "Pokhara"), ["b"]);
        assert!(ids(&plans, "doctor ko appointment").is_empty());
        assert!(ids(&plans, "?!").is_empty());
    }

    #[test]
    fn finished_and_repeating_plans_are_left_out() {
        let mut done = plan("a", "डाक्टरको भेट", 13);
        done.set_done_on(poush(13), true);
        let mut weekly = plan("b", "डाक्टरको भेट", 14);
        weekly.recurrence = Recurrence::Weekly;
        assert_eq!(
            ids(
                &[done.clone(), weekly.clone(), plan("c", "डाक्टरको भेट", 15)],
                "डाक्टरको भेट"
            ),
            ["c"]
        );
        assert_eq!(any_called(&[done, weekly], "डाक्टरको भेट").len(), 2);
    }
}
