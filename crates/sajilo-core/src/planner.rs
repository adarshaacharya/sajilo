//! Day plans: small personal commitments attached to a Bikram Sambat day.
//! Ported from `DayPlan.swift`.
//!
//! Deliberately not a general note document — no folders, rich text,
//! attachments or arbitrary recurrence. It answers one question well: what do I
//! need to remember on this date?

use std::collections::BTreeSet;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::calendar::bikram_sambat::{days_in_month, gregorian_date_from, nepali_date_from};
use crate::calendar::nepali_date::NepaliDate;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub enum Recurrence {
    #[default]
    None,
    Daily,
    /// The same weekday as the plan's own date.
    Weekly,
    /// A monthly commitment (a report due on the 30th, rent on the 1st) keeps
    /// its Bikram Sambat day and is resolved again for each BS month. English
    /// months do not line up with BS ones, so an AD monthly repeat would land
    /// on a different BS day every time.
    MonthlyBikramSambat,
    /// A yearly important date keeps its Bikram Sambat month and day, and is
    /// resolved again for each year rather than pre-creating duplicate plans.
    YearlyBikramSambat,
}

impl Recurrence {
    /// Comes round so often that listing every time would bury the rest.
    fn is_frequent(self) -> bool {
        matches!(self, Self::Daily | Self::Weekly)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub struct PlanTime {
    pub hour: u32,
    pub minute: u32,
}

/// How long before the plan's time to notify. Minutes, so `0` is "at the time".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Reminder(pub u32);

impl Reminder {
    /// The offsets offered in the editor: up to an hour for the day itself,
    /// then two hours and the day before, for anything that needs getting
    /// ready for.
    pub const CHOICES: [u32; 8] = [0, 5, 10, 15, 30, 60, 120, 1440];
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayPlan {
    pub id: String,
    pub date: NepaliDate,
    pub title: String,
    pub time: Option<PlanTime>,
    pub reminder: Option<Reminder>,
    #[serde(default)]
    pub note: String,
    /// Absent in plans written before recurrence existed, so decoding defaults
    /// it to `None` and every existing plan stays one-time.
    #[serde(default)]
    pub recurrence: Recurrence,
    pub created_at: DateTime<Utc>,
    /// The days it was ticked off. One day for a one-time plan; for a
    /// repeating one each occurrence is ticked on its own, so this month's
    /// rent done doesn't mark next month's. Absent in plans written before
    /// ticking existed, so they load as not done.
    #[serde(default)]
    pub done: BTreeSet<NepaliDate>,
}

impl DayPlan {
    /// The days this plan falls on in the BS month `year`/`month`, in order.
    ///
    /// A repeating plan never occurs before it starts. A monthly or yearly
    /// one's day is clamped to the month's real length: a plan on the 30th
    /// must still fire in a 29-day month, and one on the 32nd of a 32-day
    /// month in a year where that month has 30.
    pub fn occurrences_in(&self, year: i32, month: u32) -> Vec<NepaliDate> {
        if (year, month) < (self.date.year, self.date.month) {
            return Vec::new();
        }
        let Some(length) = days_in_month(year, month).map(|days| days as u32) else {
            return Vec::new();
        };
        let on = |day: u32| NepaliDate::new(year, month, day);
        match self.recurrence {
            Recurrence::None if (year, month) == (self.date.year, self.date.month) => {
                vec![self.date]
            }
            Recurrence::YearlyBikramSambat if month == self.date.month => {
                vec![on(self.date.day.min(length))]
            }
            Recurrence::MonthlyBikramSambat => vec![on(self.date.day.min(length))],
            Recurrence::Daily => (1..=length)
                .map(on)
                .filter(|day| *day >= self.date)
                .collect(),
            Recurrence::Weekly => {
                let (Ok(start), Ok(first)) =
                    (gregorian_date_from(self.date), gregorian_date_from(on(1)))
                else {
                    return Vec::new();
                };
                // Days from the 1st to the first such weekday on or after it.
                let offset = (start - first).num_days().rem_euclid(7) as usize;
                (1..=length)
                    .skip(offset)
                    .step_by(7)
                    .map(on)
                    .filter(|day| *day >= self.date)
                    .collect()
            }
            Recurrence::None | Recurrence::YearlyBikramSambat => Vec::new(),
        }
    }

    /// Whether the occurrence on `date` was ticked off.
    pub fn is_done_on(&self, date: NepaliDate) -> bool {
        self.done.contains(&date)
    }

    /// Ticks the occurrence on `date` off, or back on.
    pub fn set_done_on(&mut self, date: NepaliDate, done: bool) {
        if done {
            self.done.insert(date);
        } else {
            self.done.remove(&date);
        }
    }

    pub fn occurs_on(&self, candidate: NepaliDate) -> bool {
        self.occurrences_in(candidate.year, candidate.month)
            .contains(&candidate)
    }

    /// The last day it was on, up to `today`: the one that "it's done" is
    /// about. `None` when it hasn't been on yet, or not for a year.
    pub fn last_on(&self, today: NepaliDate) -> Option<NepaliDate> {
        let (mut year, mut month) = (today.year, today.month);
        for _ in 0..=12 {
            let last = self
                .occurrences_in(year, month)
                .into_iter()
                .filter(|day| *day <= today)
                .max();
            if last.is_some() {
                return last;
            }
            (year, month) = if month == 1 {
                (year - 1, 12)
            } else {
                (year, month - 1)
            };
        }
        None
    }

    /// A reminder without a time has nothing to count back from, so the two are
    /// kept consistent at the one place plans are built.
    pub fn normalised(mut self) -> Self {
        self.title = crate::limits::clip(&self.title, crate::limits::TITLE);
        self.note = crate::limits::clip(&self.note, crate::limits::NOTE);
        if self.time.is_none() {
            self.reminder = None;
        }
        self
    }
}

/// Timed plans first in clock order, then untimed ones, oldest first within a
/// tie. Stable so a re-render cannot reshuffle the list.
pub fn ordered(plans: &mut [DayPlan]) {
    plans.sort_by(|left, right| match (left.time, right.time) {
        (Some(a), Some(b)) => a.cmp(&b).then(left.created_at.cmp(&right.created_at)),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => left.created_at.cmp(&right.created_at),
    });
}

/// Every plan falling on `date`, ordered for display.
pub fn plans_on(plans: &[DayPlan], date: NepaliDate) -> Vec<DayPlan> {
    let mut matching: Vec<DayPlan> = plans
        .iter()
        .filter(|plan| plan.occurs_on(date))
        .cloned()
        .collect();
    ordered(&mut matching);
    matching
}

/// The days of the BS month `year`/`month` that have at least one plan,
/// ascending — what the month grid marks, repeats included. All but daily
/// ones: a mark on every day would hide the days that have something else.
pub fn plan_days_in_month(plans: &[DayPlan], year: i32, month: u32) -> Vec<u32> {
    let mut days: Vec<u32> = plans
        .iter()
        .filter(|plan| plan.recurrence != Recurrence::Daily)
        .flat_map(|plan| plan.occurrences_in(year, month))
        .map(|date| date.day)
        .collect();
    days.sort_unstable();
    days.dedup();
    days
}

/// How far ahead "My plans" looks: two months covers rent and the next
/// monthly report without turning into a yearly agenda.
pub const UPCOMING_PLAN_DAYS: i64 = 60;
/// How far back an unfinished one-time plan stays listed as overdue.
pub const OVERDUE_PLAN_DAYS: i64 = 30;

/// One occurrence of a plan in "My plans".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UpcomingPlan {
    pub plan: DayPlan,
    /// The day this occurrence falls on; for a repeat, not the plan's own date.
    pub date: NepaliDate,
    pub gregorian: NaiveDate,
    /// Whole days from today: negative is overdue, 0 today, 1 tomorrow.
    pub days_away: i64,
}

/// Every unfinished plan from `today` to `horizon_days` ahead, repeats
/// resolved to each day they fall on, soonest first. One-time plans left
/// unticked in the last [`OVERDUE_PLAN_DAYS`] come first, as overdue; a
/// repeat's past occurrences don't, since the next one is already listed.
/// A daily or weekly plan is listed once, on the next day it is still to do.
pub fn upcoming_plans(
    plans: &[DayPlan],
    today: NepaliDate,
    horizon_days: i64,
) -> Vec<UpcomingPlan> {
    let Ok(start) = gregorian_date_from(today) else {
        return Vec::new();
    };
    let mut upcoming: Vec<UpcomingPlan> = Vec::new();
    for days_away in -OVERDUE_PLAN_DAYS..=horizon_days {
        let gregorian = start + Duration::days(days_away);
        let Ok(date) = nepali_date_from(gregorian) else {
            continue;
        };
        let mut on_day: Vec<DayPlan> = plans
            .iter()
            .filter(|plan| plan.occurs_on(date) && !plan.is_done_on(date))
            .filter(|plan| days_away >= 0 || plan.recurrence == Recurrence::None)
            .filter(|plan| {
                !plan.recurrence.is_frequent()
                    || upcoming.iter().all(|listed| listed.plan.id != plan.id)
            })
            .cloned()
            .collect();
        ordered(&mut on_day);
        upcoming.extend(on_day.into_iter().map(|plan| UpcomingPlan {
            plan,
            date,
            gregorian,
            days_away,
        }));
    }
    upcoming
}
