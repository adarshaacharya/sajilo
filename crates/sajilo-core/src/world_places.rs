//! Which clock a place goes by, from its name in English: "Doha", "Mecca" or
//! "Japan". Works offline, and never answers with somewhere else: a name that
//! isn't here is not found.
//!
//! `data/places/world-cities.tsv` has every city of 100,000 people or more and
//! every capital, by country and time zone, largest first;
//! `world-countries.tsv` has the names of the countries. See their README.

use serde::{Deserialize, Serialize};

const CITIES: &str = include_str!("../../../data/places/world-cities.tsv");
const COUNTRIES: &str = include_str!("../../../data/places/world-countries.tsv");

/// A place in the world with a clock of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub struct WorldPlace {
    /// As it was asked for, "Mecca" for Makkah, or a country where that was
    /// asked for and has one time.
    pub name: String,
    pub country: String,
    /// Such as `Asia/Qatar`.
    pub time_zone: String,
}

/// The places called `name`, larger ones first: a city, or else a country, by
/// the largest city of each of its time zones. Empty when there is none.
pub fn places_called(name: &str) -> Vec<WorldPlace> {
    let asked = key(name);
    if asked.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<WorldPlace> = Vec::new();
    for (code, time_zone, cities) in cities() {
        let called = cities
            .split(';')
            .flat_map(|city| city.split('|'))
            .find(|city| key(city) == asked);
        if let Some(city) = called {
            found.push(WorldPlace {
                name: city.to_owned(),
                country: country(code).to_owned(),
                time_zone: time_zone.to_owned(),
            });
        }
    }
    if !found.is_empty() {
        return found;
    }
    let Some((code, _)) =
        countries().find(|(_, names)| names.split('|').any(|name| key(name) == asked))
    else {
        return Vec::new();
    };
    let clocks: Vec<_> = cities().filter(|(of, ..)| *of == code).collect();
    clocks
        .iter()
        .map(|(_, time_zone, cities)| WorldPlace {
            name: if clocks.len() == 1 {
                country(code).to_owned()
            } else {
                first(first(cities, ';'), '|').to_owned()
            },
            country: country(code).to_owned(),
            time_zone: (*time_zone).to_owned(),
        })
        .collect()
}

fn cities() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    CITIES.lines().filter_map(|line| {
        let mut parts = line.split('\t');
        Some((parts.next()?, parts.next()?, parts.next()?))
    })
}

fn countries() -> impl Iterator<Item = (&'static str, &'static str)> {
    COUNTRIES.lines().filter_map(|line| line.split_once('\t'))
}

fn country(code: &str) -> &'static str {
    countries()
        .find(|(of, _)| *of == code)
        .map_or("", |(_, names)| first(names, '|'))
}

fn first(text: &'static str, separator: char) -> &'static str {
    text.split(separator).next().unwrap_or_default()
}

/// "Washington, D.C." and "washington dc" are one name.
fn key(name: &str) -> String {
    name.chars()
        .filter(|letter| letter.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zones(name: &str) -> Vec<String> {
        places_called(name)
            .into_iter()
            .map(|place| place.time_zone)
            .collect()
    }

    #[test]
    fn a_city_has_the_clock_of_its_zone() {
        for (name, zone) in [
            ("Doha", "Asia/Qatar"),
            ("doha", "Asia/Qatar"),
            ("Kathmandu", "Asia/Kathmandu"),
            ("Geneva", "Europe/Zurich"),
            ("Dallas", "America/Chicago"),
            ("Mecca", "Asia/Riyadh"),
            ("New York", "America/New_York"),
            ("kuala lumpur", "Asia/Kuala_Lumpur"),
            ("London", "Europe/London"),
            ("Kolkata", "Asia/Kolkata"),
        ] {
            assert_eq!(zones(name), [zone], "{name}");
        }
        assert_eq!(places_called("mecca")[0].name, "Mecca");
        assert_eq!(places_called("mecca")[0].country, "Saudi Arabia");
    }

    #[test]
    fn a_country_with_one_time_answers_for_itself() {
        for (name, shown, zone) in [
            ("Japan", "Japan", "Asia/Tokyo"),
            ("qatar", "Qatar", "Asia/Qatar"),
            ("UAE", "United Arab Emirates", "Asia/Dubai"),
            ("U.K.", "United Kingdom", "Europe/London"),
            ("South Korea", "South Korea", "Asia/Seoul"),
            ("nepal", "Nepal", "Asia/Kathmandu"),
        ] {
            let found = places_called(name);
            assert_eq!(found.len(), 1, "{name}");
            assert_eq!(
                (found[0].name.as_str(), found[0].time_zone.as_str()),
                (shown, zone)
            );
        }
    }

    #[test]
    fn a_wide_country_is_its_largest_city_in_each_zone() {
        let found = places_called("USA");
        let names: Vec<_> = found.iter().map(|place| place.name.as_str()).collect();
        assert_eq!(names[..2], ["New York City", "Los Angeles"]);
        assert!(names.contains(&"Chicago"));
        assert!(zones("Australia").len() > 3);
    }

    #[test]
    fn what_is_not_there_is_not_found() {
        for name in ["", "  ", "?", "Atlantis", "Doh", "दोहा"] {
            assert_eq!(places_called(name), [], "{name}");
        }
    }

    #[test]
    fn the_lists_are_sound() {
        let codes: Vec<_> = countries().map(|(code, _)| code).collect();
        for (code, zone, cities) in cities() {
            assert!(codes.contains(&code), "{code}");
            assert!(zone.contains('/'), "{zone}");
            assert!(
                cities.split([';', '|']).all(|city| !key(city).is_empty()),
                "{zone}"
            );
        }
        assert_eq!(cities().count(), CITIES.lines().count());
        assert_eq!(countries().count(), COUNTRIES.lines().count());
    }
}
