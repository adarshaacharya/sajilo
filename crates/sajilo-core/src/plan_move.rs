//! Moving a saved plan by a number of days, from words like "चार दिन पछि सार".
//!
//! "Four days later" can count from today or from the day the plan is on, and
//! people mean both. Where the two come to different days, both are offered.

use chrono::Days;
use serde::{Deserialize, Serialize};

use crate::calendar::bikram_sambat::{gregorian_date_from, nepali_date_from};
use crate::calendar::nepali_date::NepaliDate;
use crate::planner::{DayPlan, Recurrence};

/// Further than this is a misheard number, not a plan being put off.
pub const MOST_DAYS: u32 = 366;

/// What the days were counted from.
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
}

/// A day a plan could be moved to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub struct MovedDay {
    pub date: NepaliDate,
    pub counted_from: CountedFrom,
}

/// The days "`days` later" can mean for a plan on `plan`, soonest first. Only
/// days after the one it is on and not in the past, since "later" is neither;
/// empty when `days` is nothing or too many.
pub fn days_later(plan: NepaliDate, today: NepaliDate, days: u32) -> Vec<MovedDay> {
    if days == 0 || days > MOST_DAYS {
        return Vec::new();
    }
    let after = |start: NepaliDate| {
        gregorian_date_from(start)
            .ok()
            .and_then(|day| day.checked_add_days(Days::new(days.into())))
            .and_then(|day| nepali_date_from(day).ok())
    };
    let mut found: Vec<MovedDay> = [(today, CountedFrom::Today), (plan, CountedFrom::Plan)]
        .into_iter()
        .filter_map(|(start, counted_from)| {
            after(start).map(|date| MovedDay { date, counted_from })
        })
        .filter(|moved| moved.date > plan && moved.date >= today)
        .collect();
    found.sort_by_key(|moved| moved.date);
    found.dedup_by_key(|moved| moved.date);
    found
}

/// The unfinished one-time plans called `title`, soonest first: those named
/// exactly that, or else those that have it in their name. A repeating plan
/// has no single day to move, so it isn't among them.
pub fn plans_called<'a>(plans: &'a [DayPlan], title: &str) -> Vec<&'a DayPlan> {
    let asked = title.trim().to_lowercase();
    if asked.is_empty() {
        return Vec::new();
    }
    let open: Vec<(&DayPlan, String)> = plans
        .iter()
        .filter(|plan| plan.recurrence == Recurrence::None && !plan.is_done_on(plan.date))
        .map(|plan| (plan, plan.title.trim().to_lowercase()))
        .collect();
    let having = |fits: &dyn Fn(&str) -> bool| -> Vec<&'a DayPlan> {
        open.iter()
            .filter(|(_, name)| fits(name))
            .map(|(plan, _)| *plan)
            .collect()
    };
    let mut found = having(&|name| name == asked);
    if found.is_empty() {
        found = having(&|name| name.contains(&asked));
    }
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

    fn meant(plan: NepaliDate, today: NepaliDate, days: u32) -> Vec<(u32, CountedFrom)> {
        days_later(plan, today, days)
            .into_iter()
            .map(|moved| (moved.date.day, moved.counted_from))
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
        let last = days_later(poush(29), poush(12), 4)[0].date;
        assert_eq!((last.month, last.day), (10, 3));
    }

    #[test]
    fn no_days_or_too_many_move_nothing() {
        assert!(days_later(poush(13), poush(12), 0).is_empty());
        assert!(days_later(poush(13), poush(12), MOST_DAYS + 1).is_empty());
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
    fn finished_and_repeating_plans_are_left_out() {
        let mut done = plan("a", "डाक्टरको भेट", 13);
        done.set_done_on(poush(13), true);
        let mut weekly = plan("b", "डाक्टरको भेट", 14);
        weekly.recurrence = Recurrence::Weekly;
        assert_eq!(
            ids(&[done, weekly, plan("c", "डाक्टरको भेट", 15)], "डाक्टरको भेट"),
            ["c"]
        );
    }
}
