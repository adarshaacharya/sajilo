//! Records what the assistant's page on the site needs from the calendar, for
//! every day it may be opened on: there the dates are today's, not the
//! recording's. The same engine as the app's, like the rest of the recording.
//!
//! ```sh
//! cargo run -p sajilo-showcase-data --bin ask
//! ```

use std::collections::BTreeMap;
use std::path::PathBuf;

use chrono::{Datelike, Duration, NaiveDate};
use sajilo_core::NepaliDate;
use sajilo_core::calendar::weekly_holiday::weekly_holiday;
use sajilo_core::calendar::{bikram_sambat as bs, events, festivals, panchanga, upcoming};
use sajilo_core::world_places::places_called;
use serde_json::{Value, json};

const FROM: NepaliDate = NepaliDate {
    year: 2083,
    month: 9,
    day: 1,
};
const UNTIL: NepaliDate = NepaliDate {
    year: 2084,
    month: 12,
    day: 30,
};
fn day(date: NaiveDate) -> Value {
    let nepali = bs::nepali_date_from(date).expect("inside the table");
    let event = events::events(nepali.year, nepali.month).remove(&nepali.day);
    let tithi = event
        .is_some()
        .then(|| panchanga::panchanga_for(date))
        .flatten()
        .and_then(|day| serde_json::to_value(day).ok())
        .map(|day| day["almanac"]["tithi"].clone());
    json!({
        "conversion": {
            "nepali": nepali,
            "gregorian": date.to_string(),
            "nepaliMonthName": nepali.nepali_month_name(),
            "englishMonthName": nepali.english_month_name(),
            "weekday": date.weekday().num_days_from_sunday(),
            "weeklyHoliday": weekly_holiday(date),
        },
        "event": event,
        "tithi": tithi,
    })
}

/// Every count of the days to go, set to nothing.
fn still(held: &mut Value) {
    match held {
        Value::Array(each) => each.iter_mut().for_each(still),
        Value::Object(each) => {
            for (name, value) in each {
                if name == "days_away" {
                    *value = json!(0);
                } else {
                    still(value);
                }
            }
        }
        _ => {}
    }
}

/// What `answer` says from each day on, written down only where it changes.
/// How many days away something is always changes, and is counted again by the
/// page.
fn changes(days: &[NaiveDate], answer: impl Fn(NepaliDate) -> Value) -> Vec<Value> {
    let mut all: Vec<Value> = Vec::new();
    for date in days {
        let mut now = answer(bs::nepali_date_from(*date).expect("inside the table"));
        still(&mut now);
        if all.last().is_none_or(|last| last["answer"] != now) {
            all.push(json!({ "from": date.to_string(), "answer": now }));
        }
    }
    all
}

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = root.join("apps/showcase/src/ask/data");
    let replies: BTreeMap<String, Value> =
        serde_json::from_str(&std::fs::read_to_string(data.join("replies.json")).unwrap()).unwrap();
    let mut names: Vec<String> = Vec::new();
    for reply in replies.values().flat_map(|each| each.as_array().unwrap()) {
        let look = &reply["action"]["look"];
        if look["kind"] == "festival" {
            names.push(look["name"].as_str().unwrap().to_owned());
        }
    }
    names.sort();
    names.dedup();

    let first = bs::gregorian_date_from(FROM).unwrap();
    let last = bs::gregorian_date_from(UNTIL).unwrap();
    let days: Vec<NaiveDate> = (0..=(last - first).num_days())
        .map(|on| first + Duration::days(on))
        .collect();
    let to_value = |value| serde_json::to_value(value).unwrap();
    let named: BTreeMap<&String, Vec<Value>> = names
        .iter()
        .map(|name| {
            let found = |today| to_value(festivals::find_festival(name, today));
            (name, changes(&days, found))
        })
        .collect();
    let mut called = BTreeMap::new();
    for date in &days {
        let on = bs::nepali_date_from(*date).unwrap();
        let entry = events::events(on.year, on.month).remove(&on.day);
        if let Some(name) = entry.and_then(|entry| entry.name)
            && let Some(festival) = festivals::festival_of(&name)
        {
            called.insert(name, festival.name.clone());
        }
    }
    let document = json!({
        "days": days.iter().map(|date| day(*date)).collect::<Vec<_>>(),
        "festivals": named,
        "festivalOf": called,
        "nextHoliday": changes(&days, |today| {
            serde_json::to_value(upcoming::next_holiday(today)).unwrap()
        }),
        "places": { "Qatar": places_called("Qatar") },
    });
    let text = serde_json::to_string(&document).unwrap() + "\n";
    println!("{} days, {} bytes", days.len(), text.len());
    std::fs::write(data.join("days.json"), text).unwrap();
}
