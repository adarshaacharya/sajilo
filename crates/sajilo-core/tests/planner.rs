//! Day-plan recurrence and ordering. Derived from `DayPlan.swift`.

use chrono::{TimeZone, Utc};
use sajilo_core::NepaliDate;
use sajilo_core::calendar::bikram_sambat::days_in_month;
use sajilo_core::planner::{
    DayPlan, PlanTime, Recurrence, Reminder, ordered, plan_days_in_month, plans_on, upcoming_plans,
};

fn plan(id: &str, date: NepaliDate, time: Option<(u32, u32)>, created: i64) -> DayPlan {
    DayPlan {
        id: id.to_owned(),
        date,
        title: id.to_owned(),
        time: time.map(|(hour, minute)| PlanTime { hour, minute }),
        reminder: None,
        note: String::new(),
        recurrence: Recurrence::None,
        created_at: Utc.timestamp_opt(created, 0).unwrap(),
        done: std::collections::BTreeSet::new(),
    }
}

#[test]
fn a_one_time_plan_occurs_only_on_its_own_date() {
    let date = NepaliDate::new(2083, 4, 15);
    let plan = plan("a", date, None, 0);

    assert!(plan.occurs_on(date));
    assert!(!plan.occurs_on(NepaliDate::new(2084, 4, 15)));
    assert!(plan.occurrences_in(2084, 4).is_empty());
}

/// A yearly date keeps its BS month and day and is resolved per year, rather
/// than pre-creating duplicate plans.
#[test]
fn a_yearly_plan_recurs_on_the_same_bikram_sambat_day() {
    let mut plan = plan("birthday", NepaliDate::new(2080, 4, 15), None, 0);
    plan.recurrence = Recurrence::YearlyBikramSambat;

    assert!(plan.occurs_on(NepaliDate::new(2080, 4, 15)));
    assert!(plan.occurs_on(NepaliDate::new(2083, 4, 15)));
    assert!(!plan.occurs_on(NepaliDate::new(2083, 4, 16)));
    // Never before the year it was created in.
    assert!(plan.occurrences_in(2079, 4).is_empty());
}

/// BS months vary between 29 and 32 days. A plan on the 32nd must still fire in
/// a year where that month is shorter, rather than silently vanishing.
#[test]
fn a_yearly_plan_is_clamped_to_a_shorter_month() {
    // BS 2083-03 has 32 days; find a later year where month 3 is shorter.
    assert_eq!(days_in_month(2083, 3), Some(32));
    let mut plan = plan("long", NepaliDate::new(2083, 3, 32), None, 0);
    plan.recurrence = Recurrence::YearlyBikramSambat;

    let shorter = (2084..=2090)
        .find(|year| days_in_month(*year, 3).is_some_and(|days| days < 32))
        .expect("some later year has a shorter month 3");
    let length = days_in_month(shorter, 3).unwrap() as u32;

    let occurrence = plan
        .occurrences_in(shorter, 3)
        .pop()
        .expect("it still occurs");
    assert_eq!(occurrence.day, length, "clamped to the last real day");
    assert!(plan.occurs_on(occurrence));
}

/// A monthly plan keeps its BS day in every BS month from its own onward, not
/// the AD day it started on — BS and AD months do not line up.
#[test]
fn a_monthly_plan_recurs_on_the_same_bikram_sambat_day() {
    let mut plan = plan("report", NepaliDate::new(2083, 4, 15), None, 0);
    plan.recurrence = Recurrence::MonthlyBikramSambat;

    assert!(plan.occurs_on(NepaliDate::new(2083, 4, 15)));
    assert!(plan.occurs_on(NepaliDate::new(2083, 5, 15)));
    assert!(
        plan.occurs_on(NepaliDate::new(2084, 1, 15)),
        "across the year"
    );
    assert!(!plan.occurs_on(NepaliDate::new(2083, 5, 16)));
    // Never before the month it was created in.
    assert!(plan.occurrences_in(2083, 3).is_empty());
    assert!(plan.occurrences_in(2082, 12).is_empty());
}

/// "The 30th of every month" must still fire in a 29-day month, on its last
/// day, and go back to the 30th once the months are long enough again.
#[test]
fn a_monthly_plan_is_clamped_to_each_shorter_month() {
    let mut plan = plan("report", NepaliDate::new(2083, 1, 30), None, 0);
    plan.recurrence = Recurrence::MonthlyBikramSambat;

    let (short_year, short_month) = (2083..=2084)
        .flat_map(|year| (1..=12).map(move |month| (year, month)))
        .find(|(year, month)| days_in_month(*year, *month) == Some(29))
        .expect("a 29-day month within two years");
    let occurrence = plan.occurrences_in(short_year, short_month)[0];
    assert_eq!(occurrence.day, 29, "clamped to the last real day");
    assert!(plan.occurs_on(occurrence));

    let after = if short_month == 12 {
        (short_year + 1, 1)
    } else {
        (short_year, short_month + 1)
    };
    let (year, month) = (after.0..=after.0 + 1)
        .flat_map(|year| (1..=12).map(move |month| (year, month)))
        .filter(|ym| *ym >= after)
        .find(|(year, month)| days_in_month(*year, *month).is_some_and(|days| days >= 30))
        .unwrap();
    assert_eq!(
        plan.occurrences_in(year, month)[0].day,
        30,
        "the anchor day is kept"
    );
}

/// The month grid marks repeats too, not only the day a plan was created on.
#[test]
fn month_days_include_repeating_plans() {
    let mut monthly = plan("monthly", NepaliDate::new(2083, 1, 30), None, 0);
    monthly.recurrence = Recurrence::MonthlyBikramSambat;
    let mut yearly = plan("yearly", NepaliDate::new(2080, 6, 3), None, 0);
    yearly.recurrence = Recurrence::YearlyBikramSambat;
    let plans = vec![
        monthly,
        yearly,
        plan("once", NepaliDate::new(2083, 6, 10), None, 0),
        plan("same-day", NepaliDate::new(2083, 6, 10), None, 1),
        plan("elsewhere", NepaliDate::new(2083, 7, 10), None, 0),
    ];

    assert_eq!(plan_days_in_month(&plans, 2083, 6), [3, 10, 30]);
    assert_eq!(
        plan_days_in_month(&plans, 2082, 6),
        [3],
        "monthly not yet started"
    );
}

/// Timed plans lead in clock order; untimed ones follow, oldest first.
#[test]
fn orders_timed_plans_before_untimed_ones() {
    let date = NepaliDate::new(2083, 4, 15);
    let mut plans = vec![
        plan("untimed-late", date, None, 200),
        plan("nine", date, Some((9, 0)), 10),
        plan("untimed-early", date, None, 100),
        plan("seven-thirty", date, Some((7, 30)), 20),
    ];
    ordered(&mut plans);

    assert_eq!(
        plans.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
        ["seven-thirty", "nine", "untimed-early", "untimed-late"]
    );
}

/// Equal times fall back to creation order, so a re-render cannot reshuffle.
#[test]
fn the_order_is_stable_on_equal_times() {
    let date = NepaliDate::new(2083, 4, 15);
    let mut plans = vec![
        plan("second", date, Some((9, 0)), 200),
        plan("first", date, Some((9, 0)), 100),
    ];
    ordered(&mut plans);
    assert_eq!(
        plans.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
        ["first", "second"]
    );
}

#[test]
fn collects_only_the_plans_falling_on_a_day() {
    let target = NepaliDate::new(2083, 4, 15);
    let mut yearly = plan("yearly", NepaliDate::new(2080, 4, 15), Some((8, 0)), 0);
    yearly.recurrence = Recurrence::YearlyBikramSambat;

    let plans = vec![
        plan("today", target, None, 50),
        plan("other-day", NepaliDate::new(2083, 4, 16), None, 60),
        yearly,
    ];

    let matching = plans_on(&plans, target);
    assert_eq!(
        matching.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
        ["yearly", "today"],
        "timed plan leads, and the wrong day is excluded"
    );
}

/// A reminder with no time has nothing to count back from.
#[test]
fn a_reminder_without_a_time_is_dropped() {
    let mut untimed = plan("a", NepaliDate::new(2083, 4, 15), None, 0);
    untimed.reminder = Some(Reminder(15));
    assert_eq!(untimed.normalised().reminder, None);

    let mut timed = plan("b", NepaliDate::new(2083, 4, 15), Some((9, 0)), 0);
    timed.reminder = Some(Reminder(15));
    assert_eq!(timed.normalised().reminder, Some(Reminder(15)));
}

/// Plans written before recurrence existed have no such field, and must decode
/// as one-time rather than failing to load at all.
#[test]
fn older_stored_plans_decode_as_one_time() {
    let raw = r#"{
        "id": "legacy",
        "date": { "year": 2083, "month": 4, "day": 15 },
        "title": "Old plan",
        "time": null,
        "reminder": null,
        "note": "",
        "createdAt": "2026-08-17T00:00:00Z"
    }"#;
    let plan: DayPlan = serde_json::from_str(raw).expect("legacy plans still load");
    assert_eq!(plan.recurrence, Recurrence::None);
    assert_eq!(plan.title, "Old plan");
}

/// "My plans" lists what's left: soonest first, repeats on each day they
/// fall, ticked-off occurrences gone, forgotten one-time plans as overdue.
#[test]
fn upcoming_plans_list_what_is_left_soonest_first() {
    let today = NepaliDate::new(2083, 6, 25);
    let later = plan("later", NepaliDate::new(2083, 7, 2), None, 0);
    let soon = plan("soon", NepaliDate::new(2083, 6, 26), Some((9, 0)), 0);
    let forgotten = plan("forgotten", NepaliDate::new(2083, 6, 20), None, 0);
    let mut finished = plan("finished", NepaliDate::new(2083, 6, 27), None, 0);
    finished.set_done_on(finished.date, true);
    let mut rent = plan("rent", NepaliDate::new(2083, 5, 1), None, 0);
    rent.recurrence = Recurrence::MonthlyBikramSambat;

    let list = upcoming_plans(&[later, soon, forgotten, finished, rent], today, 60);
    let shown: Vec<(&str, i64)> = list
        .iter()
        .map(|item| (item.plan.id.as_str(), item.days_away))
        .collect();

    assert_eq!(shown[0], ("forgotten", -5));
    assert_eq!(shown[1], ("soon", 1));
    assert!(shown.iter().all(|(id, _)| *id != "finished"));
    // Rent on the 1st of Kartik and of Mangsir, never its past months.
    let rent_days: Vec<NepaliDate> = list
        .iter()
        .filter(|item| item.plan.id == "rent")
        .map(|item| item.date)
        .collect();
    assert_eq!(
        rent_days,
        [NepaliDate::new(2083, 7, 1), NepaliDate::new(2083, 8, 1)]
    );
    assert!(shown.windows(2).all(|pair| pair[0].1 <= pair[1].1));
}

fn repeating(id: &str, date: NepaliDate, recurrence: Recurrence) -> DayPlan {
    DayPlan {
        recurrence,
        ..plan(id, date, None, 0)
    }
}

#[test]
fn a_daily_plan_falls_on_every_day_from_its_own() {
    let plan = repeating("pills", NepaliDate::new(2083, 4, 30), Recurrence::Daily);
    let length = days_in_month(2083, 4).unwrap() as u32;

    let first: Vec<u32> = plan.occurrences_in(2083, 4).iter().map(|d| d.day).collect();
    assert_eq!(first, (30..=length).collect::<Vec<_>>());
    assert_eq!(
        plan.occurrences_in(2084, 1).len(),
        days_in_month(2084, 1).unwrap() as usize
    );
    assert!(!plan.occurs_on(NepaliDate::new(2083, 4, 29)));
}

/// 2083 Asoj 16 is Friday, 2 October 2026.
#[test]
fn a_weekly_plan_keeps_its_weekday_across_months() {
    let plan = repeating("gym", NepaliDate::new(2083, 6, 16), Recurrence::Weekly);
    let days = |month| -> Vec<u32> {
        plan.occurrences_in(2083, month)
            .iter()
            .map(|d| d.day)
            .collect()
    };
    assert!(days(5).is_empty());
    assert_eq!(days(6), [16, 23, 30]);
    // Asoj has 31 days, so the next Friday is Kartik 6.
    assert_eq!(days_in_month(2083, 6), Some(31));
    assert_eq!(days(7), [6, 13, 20, 27]);
}

/// The grid marks days worth a look; a daily plan says that of none of them.
#[test]
fn the_grid_marks_weekly_plans_but_not_daily_ones() {
    let start = NepaliDate::new(2083, 6, 16);
    let plans = [
        repeating("pills", start, Recurrence::Daily),
        repeating("gym", start, Recurrence::Weekly),
    ];
    assert_eq!(plan_days_in_month(&plans, 2083, 6), [16, 23, 30]);
    assert_eq!(plans_on(&plans, NepaliDate::new(2083, 6, 17)).len(), 1);
}

/// "My plans" would be sixty rows of the same pills otherwise.
#[test]
fn a_daily_plan_is_listed_once_on_the_next_day_to_do() {
    let start = NepaliDate::new(2083, 6, 16);
    let mut pills = repeating("pills", start, Recurrence::Daily);
    let gym = repeating("gym", start, Recurrence::Weekly);
    let listed = |plans: &[DayPlan]| -> Vec<(String, i64)> {
        upcoming_plans(plans, start, 60)
            .into_iter()
            .map(|entry| (entry.plan.id, entry.days_away))
            .collect()
    };
    let expected = |days: i64| vec![("gym".to_owned(), 0), ("pills".to_owned(), days)];
    let mut both = listed(&[pills.clone(), gym.clone()]);
    both.sort();
    assert_eq!(both, expected(0));
    pills.set_done_on(start, true);
    assert_eq!(listed(&[pills, gym]), expected(1));
}
