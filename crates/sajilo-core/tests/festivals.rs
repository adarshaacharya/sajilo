//! Festivals by name, against the bundled almanac.

use std::collections::HashSet;

use sajilo_core::NepaliDate;
use sajilo_core::calendar::festivals::{FestivalStatus, all, festival_of, find, find_festival};
use sajilo_core::calendar::upcoming::next_holiday;

/// Before every festival of 2083.
const NEW_YEAR: NepaliDate = NepaliDate {
    year: 2083,
    month: 1,
    day: 1,
};

fn next(name: &str, today: NepaliDate) -> Option<(u32, u32)> {
    let answer = find_festival(name, today);
    assert_eq!(answer.status, FestivalStatus::Found, "{name}");
    answer.date.map(|event| (event.date.month, event.date.day))
}

#[test]
fn ids_and_names_belong_to_one_festival() {
    let mut ids = HashSet::new();
    for festival in all() {
        assert!(ids.insert(&festival.id), "duplicate id {}", festival.id);
        assert!(!festival.main.is_empty(), "{}", festival.id);
        for name in [&festival.name, &festival.name_ne]
            .into_iter()
            .chain(&festival.other_names)
        {
            assert_eq!(
                find(name).map(|found| &found.id),
                Some(&festival.id),
                "{name} is claimed twice"
            );
        }
        for start in festival.main.iter().chain(&festival.days) {
            assert!(!start.contains(char::is_whitespace), "{start}");
        }
    }
}

/// The dates are the bundled almanac's own, whichever way the name is typed.
#[test]
fn finds_a_festival_in_either_script() {
    for (names, day) in [
        (["Dashain", "दशैं"], (7, 4)),
        (["Tihar", "तिहार"], (7, 21)),
        (["bhai tika", "भाइटीका"], (7, 25)),
        (["Chhath", "छठ पर्व"], (7, 29)),
        (["Teej", "तीज"], (5, 29)),
        (["Janai Purnima", "रक्षा बन्धन"], (5, 12)),
        (["Shiva Ratri", "महा शिवरात्रि"], (11, 22)),
        (["Holi", "होली"], (12, 7)),
        (["Constitution Day", "संविधान दिवस"], (6, 3)),
        (["Saraswati Pooja", "सरस्वती पूजा"], (10, 28)),
    ] {
        for name in names {
            assert_eq!(next(name, NEW_YEAR), Some(day), "{name}");
        }
    }
}

/// Every festival is found in 2083 but the ones its almanac doesn't name:
/// Ram Navami, which 2082's does, falls in 2084; the others are left out.
#[test]
fn every_festival_is_in_the_bundled_year() {
    let missing: Vec<_> = all()
        .iter()
        .filter(|festival| find_festival(&festival.name, NEW_YEAR).status != FestivalStatus::Found)
        .map(|festival| festival.id.as_str())
        .collect();
    assert_eq!(missing, ["laxmi-puja", "ram-navami", "udhauli", "ubhauli"]);
}

/// Dashain is asked about as one thing and lasts ten days.
#[test]
fn lists_every_day_of_a_long_festival() {
    let answer = find_festival("Dashain", NEW_YEAR);
    let days: Vec<_> = answer
        .days
        .iter()
        .map(|event| (event.date.month, event.date.day))
        .collect();
    assert_eq!(days, [(6, 25), (6, 31), (7, 1), (7, 3), (7, 4)]);

    let midway = find_festival("Dashain", NepaliDate::new(2083, 7, 2));
    assert_eq!(midway.days.len(), 2, "days gone by are left out");
}

/// Tihar's first day has passed on its third, but Tihar hasn't.
#[test]
fn a_festival_going_on_is_not_over() {
    let on = |day| find_festival("Tihar", NepaliDate::new(2083, 7, day));
    let third = on(23);
    assert_eq!(third.status, FestivalStatus::Found);
    assert_eq!(third.date.map(|event| event.days_away), Some(0));
    assert_eq!(third.days.len(), 3);
    assert_eq!(on(25).status, FestivalStatus::Found);
    assert_eq!(on(26).status, FestivalStatus::NotPublished);
}

/// Dashain 2083 is over by Poush and 2084's almanac isn't out: no date is
/// made up, and the last one says which year is known.
#[test]
fn says_when_the_next_date_is_not_published() {
    let answer = find_festival("Dashain", NepaliDate::new(2083, 9, 12));
    assert_eq!(answer.status, FestivalStatus::NotPublished);
    let last = answer.date.expect("the last one");
    assert_eq!(last.date, NepaliDate::new(2083, 7, 4));
    assert!(last.days_away < 0);
    assert!(answer.days.is_empty());
}

#[test]
fn an_unknown_name_has_no_date() {
    for name in ["Eid", "Oktoberfest", "", "—"] {
        let answer = find_festival(name, NEW_YEAR);
        assert_eq!(answer.status, FestivalStatus::NotInCalendar, "{name}");
        assert_eq!(answer.date, None);
    }
}

/// A day the almanac names but the list doesn't is still found by that name.
#[test]
fn finds_a_day_by_the_almanacs_own_name() {
    assert_eq!(next("घण्टाकर्ण चतुर्दशी", NEW_YEAR), Some((4, 26)));
    assert_eq!(next("Bala Chaturdashi", NEW_YEAR), Some((8, 21)));
}

/// From Poush 12, the first named holiday in the almanac's list that isn't a
/// Saturday is Tamu Lhosar on the 15th; the next Saturday with a name isn't
/// one.
#[test]
fn the_next_holiday_is_not_just_a_saturday() {
    let holiday = |month, day| {
        next_holiday(NepaliDate::new(2083, month, day)).map(|e| (e.date.month, e.date.day))
    };
    assert_eq!(holiday(9, 12), Some((9, 15)));
    // Magh 2, 16 and 23 are Saturdays with a name.
    assert_eq!(holiday(10, 2), Some((10, 24)));
    // Today counts while it lasts.
    assert_eq!(holiday(9, 15), Some((9, 15)));
}

#[test]
fn a_day_in_the_almanac_has_its_festivals_english_name() {
    let called = |entry| festival_of(entry).map(|festival| festival.name.as_str());
    assert_eq!(called("तमुल्होछार"), Some("Tamu Lhosar"));
    assert_eq!(called("सोनाम ल्होसार"), Some("Sonam Lhosar"));
    assert_eq!(called("विजया दशमी, दशैको टिका"), Some("Dashain"));
    assert_eq!(called("अष्टमीव्रत"), None);
    assert_eq!(called(""), None);
}
