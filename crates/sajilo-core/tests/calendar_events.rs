//! Ported from `CalendarEventStoreTests.swift`.

use sajilo_core::calendar::bikram_sambat::days_in_month;
use sajilo_core::calendar::events::{FIRST_EVENT_YEAR, LAST_EVENT_YEAR, events};

#[test]
fn reads_bundled_festival_data_for_shrawan_2083() {
    let month = events(2083, 4);
    assert_eq!(
        month[&1].name.as_deref(),
        Some("साउन संक्रान्ती, लुतो फाल्ने एवं राँको बाल्ने")
    );
    assert_eq!(month[&1].tithi.as_deref(), Some("तृतीया"));
    assert!(month[&2].is_public_holiday);
}

/// Festival and tithi data only exists for BS 2066–2083. The app must report no
/// data outside that range rather than "no events today".
#[test]
fn returns_no_data_outside_the_festival_range() {
    for year in [1992, 2000, 2065, 2084, 2085] {
        assert!(events(year, 1).is_empty(), "BS {year} should have no data");
    }
}

#[test]
fn covers_the_full_declared_range() {
    for year in FIRST_EVENT_YEAR..=LAST_EVENT_YEAR {
        assert!(
            !events(year, 1).is_empty(),
            "BS {year} is declared supported but has no data"
        );
    }
}

/// The source prints each month as a five-row grid, so the days that don't fit
/// wrap round to its first cells: Shrawan 2083 opens with its own 31st. That
/// day belongs to this month, and must not disturb day 1.
#[test]
fn reads_the_last_day_wrapped_to_the_first_cell() {
    let month = events(2083, 4);
    assert_eq!(month[&1].tithi.as_deref(), Some("तृतीया"));
    assert_eq!(month[&31].tithi.as_deref(), Some("चतुर्थी"));

    let jestha = events(2083, 2);
    assert_eq!(jestha[&31].name.as_deref(), Some("दर्शश्राद्ध"));
}

/// A holiday on a wrapped day counts: Vijaya Dashami 2067 was on Asoj 31.
#[test]
fn keeps_a_holiday_on_a_wrapped_last_day() {
    let tika = &events(2067, 6)[&31];
    assert_eq!(tika.name.as_deref(), Some("बिजयादशमी टिका"));
    assert!(tika.is_public_holiday);
}

/// Every day of every bundled month has data, up to and including the last.
#[test]
fn every_day_of_every_bundled_month_has_data() {
    for year in FIRST_EVENT_YEAR..=LAST_EVENT_YEAR {
        for month in 1..=12 {
            let length = days_in_month(year, month).unwrap() as u32;
            let present: Vec<u32> = events(year, month).into_keys().collect();
            let expected: Vec<u32> = (1..=length).collect();
            assert_eq!(present, expected, "BS {year}-{month} has a gap");
        }
    }
}

/// Prithvi Jayanti is a public holiday in the 2083 Gazette list; the bundled
/// almanac leaves it unmarked, so `data/config/calendar.json` corrects it.
#[test]
fn prithvi_jayanti_2083_is_a_public_holiday() {
    let day = &events(2083, 9)[&27];
    assert!(day.is_public_holiday);
    assert_eq!(day.name.as_deref(), Some("पृथ्वी जयन्ती, राष्ट्रिय एकता दिवस"));
}

/// Data is never claimed for a day the calendar says does not exist.
#[test]
fn never_reports_a_day_past_the_end_of_the_month() {
    for year in FIRST_EVENT_YEAR..=LAST_EVENT_YEAR {
        for month in 1..=12 {
            let length = days_in_month(year, month).unwrap() as u32;
            for day in events(year, month).keys() {
                assert!(
                    *day <= length,
                    "BS {year}-{month} claims day {day} of {length}"
                );
            }
        }
    }
}
