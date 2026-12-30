//! "When is Dashain?": a festival found by its name.
//!
//! The almanac names days in its own words and only in Nepali: Dashain's main
//! day is `विजया दशमी, दशैको टिका`, and no day at all is called `दशैं`.
//! `data/festivals/festivals.json` holds the everyday name of each festival in
//! English and Nepali and how the almanac starts the name of its days. It
//! never holds a date; those come from the calendar alone, so a festival whose
//! year isn't published yet has none, and says so.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::calendar::events::{events, last_event_year};
use crate::calendar::nepali_date::NepaliDate;
use crate::calendar::upcoming::{UpcomingEvent, upcoming_event};
use crate::sound::sound_key;

/// How far a festival's other days are from its main one: Ghatasthapana is
/// nine or ten days before the Dashain tika.
const SPREAD_DAYS: i64 = 12;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Festival {
    pub id: String,
    pub name: String,
    pub name_ne: String,
    #[serde(default)]
    pub other_names: Vec<String>,
    /// How the almanac starts the name of the day people mean, without spaces.
    pub main: Vec<String>,
    /// The festival's other days, for one that lasts several.
    #[serde(default)]
    pub days: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FestivalStatus {
    /// `date` is its next main day, or its next day while it is going on.
    Found,
    /// It has passed, and the calendar for the next one isn't out yet.
    NotPublished,
    /// The calendar has no day by this name.
    NotInCalendar,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FestivalAnswer {
    pub status: FestivalStatus,
    /// The festival's own names, or what was asked for when it isn't one we
    /// know.
    pub name: String,
    pub name_ne: Option<String>,
    /// When it is next; for `NotPublished`, the last one there was, with
    /// `days_away` below zero.
    pub date: Option<UpcomingEvent>,
    /// Every day of it that is still to come, the main one included, in order.
    pub days: Vec<UpcomingEvent>,
}

/// Every festival, in the order the data file lists them.
pub fn all() -> &'static [Festival] {
    static FESTIVALS: OnceLock<Vec<Festival>> = OnceLock::new();
    FESTIVALS.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../data/festivals/festivals.json"))
            .expect("data/festivals/festivals.json is checked by the festival tests")
    })
}

impl Festival {
    fn names(&self) -> impl Iterator<Item = &str> {
        [self.name.as_str(), self.name_ne.as_str()]
            .into_iter()
            .chain(self.other_names.iter().map(String::as_str))
    }
}

/// The festival `name` means, by any of its names in either script.
pub fn find(name: &str) -> Option<&'static Festival> {
    let key = sound_key(name);
    if key.is_empty() {
        return None;
    }
    all()
        .iter()
        .find(|festival| festival.names().any(|known| sound_key(known) == key))
}

/// The parts of an almanac entry, each without spaces: one day often carries
/// several names, and notes on who gets the day off in brackets.
fn parts(entry: &str) -> impl Iterator<Item = String> + '_ {
    entry
        .split([',', '(', ')'])
        .map(|part| part.split_whitespace().collect::<String>())
        .filter(|part| !part.is_empty())
}

fn is_named(entry: &str, starts: &[String]) -> bool {
    parts(entry).any(|part| starts.iter().any(|start| part.starts_with(start.as_str())))
}

/// The festival a day's almanac entry is of, for a screen in English: the
/// almanac's own names are only in Nepali. One of the Lhosars is a Lhosar as
/// well, so the festival with the fewest main days is the one meant.
pub fn festival_of(entry: &str) -> Option<&'static Festival> {
    let of = |starts: fn(&Festival) -> &[String]| {
        all()
            .iter()
            .filter(|festival| is_named(entry, starts(festival)))
            .min_by_key(|festival| festival.main.len())
    };
    of(|festival| &festival.main).or_else(|| of(|festival| &festival.days))
}

/// Named days from the start of the year `from` to the end of the festival data.
fn named_days(from: i32, today: NepaliDate) -> Vec<UpcomingEvent> {
    let mut named = Vec::new();
    for year in from..=last_event_year() {
        for month in 1..=12 {
            for (day, event) in events(year, month) {
                named.extend(upcoming_event(
                    NepaliDate::new(year, month, day),
                    &event,
                    today,
                ));
            }
        }
    }
    named
}

/// When the festival called `name` next falls, counting from `today`.
pub fn find_festival(name: &str, today: NepaliDate) -> FestivalAnswer {
    let festival = find(name);
    let key = sound_key(name);
    let is_main = |event: &UpcomingEvent| {
        festival.map_or_else(
            // Not one of ours, but the almanac may call a day exactly that.
            || !key.is_empty() && parts(&event.name).any(|part| sound_key(&part) == key),
            |found| is_named(&event.name, &found.main),
        )
    };
    // From last year on, to tell "passed, and next year's isn't out"
    // from "this calendar doesn't mark it".
    let named = named_days(today.year - 1, today);
    let is_day =
        |event: &UpcomingEvent| festival.is_some_and(|found| is_named(&event.name, &found.days));
    let last = named
        .iter()
        .rev()
        .find(|event| event.days_away < 0 && is_main(event));
    let near = |event: &UpcomingEvent, main: &UpcomingEvent| {
        (event.days_away - main.days_away).abs() <= SPREAD_DAYS
    };
    let mut ahead = named.iter().filter(|event| event.days_away >= 0);
    // In the middle of Tihar its first day has gone by, but Tihar hasn't.
    let next = ahead
        .clone()
        .find(|event| is_day(event) && last.is_some_and(|last| near(event, last)))
        .or_else(|| ahead.find(|event| is_main(event)));
    let days = next.map_or_else(Vec::new, |next| {
        named
            .iter()
            .filter(|event| event.days_away >= 0 && near(event, next))
            .filter(|event| event.date == next.date || is_main(event) || is_day(event))
            .cloned()
            .collect()
    });
    let (status, date) = match (next, last) {
        (Some(event), _) => (FestivalStatus::Found, Some(event.clone())),
        (None, Some(event)) => (FestivalStatus::NotPublished, Some(event.clone())),
        (None, None) => (FestivalStatus::NotInCalendar, None),
    };
    FestivalAnswer {
        status,
        name: festival.map_or_else(|| name.trim().to_owned(), |found| found.name.clone()),
        name_ne: festival.map(|found| found.name_ne.clone()),
        date,
        days,
    }
}
