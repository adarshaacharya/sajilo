//! Which station a request means, and which price it wants to be told of.

use sajilo_api::alerts::{AlertDirection, AlertItem};
use sajilo_api::assistant::{
    AssistantAction, AssistantAlert, AssistantChange, AssistantDeed, AssistantList, AssistantLook,
};
use sajilo_api::bazar::Metal;
use sajilo_core::sound::sound_words;
use sajilo_providers::sharehub_chart::valid_symbol;

use super::own::{Named, Own};

/// What every station is, in the ways it is written. It tells none from
/// another.
const A_STATION: [&str; 9] = [
    "radio",
    "रेडियो",
    "fm",
    "f",
    "m",
    "एफएम",
    "एफ",
    "एम",
    "अनलाइन",
];
/// Where nobody said which and there is no favourite, the first few are
/// offered: the directory begins with the ones most people know.
const TO_PICK_FROM: usize = 4;
/// A name shorter than this has to stand alone: "C FM" isn't in "kati".
const SHORT: usize = 3;

/// Plays the station that was named, or the user's own; several to pick from
/// where it can be any of them; the page of stations where there is no such.
pub fn play(own: Option<&Own>, named: Option<&str>, said: &str) -> Vec<AssistantAction> {
    let found: Vec<(String, String)> = own
        .map(|own| stations(own, named, said))
        .unwrap_or_default();
    if found.is_empty() {
        return page("/radio");
    }
    found
        .into_iter()
        .map(|(slug, name)| AssistantAction::Do {
            deed: AssistantDeed::PlayRadio { slug, name },
        })
        .collect()
}

fn page(route: &str) -> Vec<AssistantAction> {
    vec![AssistantAction::Look {
        look: AssistantLook::OpenScreen {
            route: route.to_owned(),
            asked: false,
            to_change: true,
        },
    }]
}

/// The engine names a station even where none was said: asked to play the
/// radio, it says "Radio Audio", and there is one of that name. So the name
/// has to be in the request too.
fn stations(own: &Own, named: Option<&str>, said: &str) -> Vec<(String, String)> {
    let sounds = sound_words(said);
    let listed = |id: &String| own.stations.iter().find(|station| station.id == *id);
    let mut nowhere = false;
    if let Some(named) = named {
        let bare = own_words(named);
        if !bare.is_empty() {
            let mut found = own.called(AssistantList::Stations, named);
            if found.is_empty() {
                // "Kantipur FM" is Radio Kantipur.
                found = own.called(AssistantList::Stations, &bare.join(" "));
            }
            nowhere = found.is_empty();
            found.retain(|(id, _)| listed(id).is_some_and(|station| sounds_like(station, &sounds)));
            if !found.is_empty() {
                return found;
            }
        }
    }
    // By the request alone, the one with most of its words in it.
    let written: Vec<String> = words(said).map(str::to_lowercase).collect();
    let in_full: Vec<(&Named, usize)> = own
        .stations
        .iter()
        .filter_map(|station| Some((station, written_out(station, &written)?)))
        .collect();
    let most = in_full.iter().map(|(_, words)| *words).max();
    let shown = |station: &Named| {
        let name = station.names.first().unwrap_or(&station.id);
        (station.id.clone(), name.clone())
    };
    if most.is_some() {
        return in_full
            .into_iter()
            .filter(|(_, words)| Some(*words) == most)
            .map(|(station, _)| shown(station))
            .collect();
    }
    if nowhere {
        return Vec::new();
    }
    let favourite = own
        .list(AssistantList::Stations)
        .into_iter()
        .chain(own.last_station())
        .find_map(|id| listed(&id));
    favourite.map_or_else(
        || own.stations.iter().take(TO_PICK_FROM).map(shown).collect(),
        |station| vec![shown(station)],
    )
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || c.is_ascii_punctuation() || c == '।')
        .filter(|word| !word.is_empty())
}

/// The words of a name that are only its own.
fn own_words(name: &str) -> Vec<&str> {
    let common: Vec<String> = A_STATION
        .iter()
        .flat_map(|word| sound_words(word))
        .collect();
    words(name)
        .filter(|word| {
            let sound = sound_words(word);
            !sound.is_empty() && sound.iter().all(|sound| !common.contains(sound))
        })
        .collect()
}

/// `said` is the word, or the word with an ending written onto it.
fn is_word(said: &str, word: &str) -> bool {
    said == word || word.chars().count() >= SHORT && said.starts_with(word)
}

/// Whether any word of its name was said, as far as that can be heard: enough
/// where the engine named it too.
fn sounds_like(station: &Named, said: &[String]) -> bool {
    let names = station.names.iter().flat_map(|name| own_words(name));
    names
        .flat_map(sound_words)
        .any(|word| said.iter().any(|said| is_word(said, &word)))
}

/// How many words its name has, if every one of them is there, letter by
/// letter: among so many stations some name always sounds like "gaana".
fn written_out(station: &Named, said: &[String]) -> Option<usize> {
    let there = station.names.iter().filter_map(|name| {
        let words = own_words(name);
        let all = words.iter().all(|word| {
            let word = word.to_lowercase();
            said.iter().any(|said| is_word(said, &word))
        });
        (all && !words.is_empty()).then_some(words.len())
    });
    there.max()
}

/// A card for the alert, or for each share it can be; the page of prices
/// where it is nothing with a price here.
pub fn alert(
    own: Option<&Own>,
    item: &str,
    direction: AlertDirection,
    price: f64,
    check: bool,
) -> Vec<AssistantAction> {
    let metal = |metal| vec![(AlertItem::Metal { metal }, None)];
    let found: Vec<(AlertItem, Option<String>)> = match item.to_lowercase().as_str() {
        "gold" => metal(Metal::FineGold),
        "silver" => metal(Metal::Silver),
        _ => shares(own, item),
    };
    if found.is_empty() {
        return page("/bazar?tab=stocks&view=nepse&section=market");
    }
    found
        .into_iter()
        .map(|(item, name)| AssistantAction::Change {
            change: AssistantChange::SetPriceAlert {
                alert: AssistantAlert {
                    item,
                    name,
                    direction,
                    price,
                    now: None,
                },
                check,
            },
        })
        .collect()
}

fn shares(own: Option<&Own>, item: &str) -> Vec<(AlertItem, Option<String>)> {
    let Some(own) = own else { return Vec::new() };
    let symbol = item.trim().to_uppercase();
    // The list of them wasn't fetched yet.
    if own.shares.is_empty() && valid_symbol(&symbol) {
        return vec![(AlertItem::Stock { symbol }, None)];
    }
    own.called(AssistantList::Shares, item)
        .into_iter()
        .map(|(symbol, _)| {
            let share = own.shares.iter().find(|share| share.id == symbol);
            let company = share.and_then(|share| share.names.get(1).cloned());
            (AlertItem::Stock { symbol }, company)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::assistant::own::LAST_STATION;
    use crate::prefs::RADIO_FAVOURITES;

    fn own() -> Own {
        let named = |slug: &str, name: &str| Named {
            id: slug.to_owned(),
            names: vec![name.to_owned(), slug.replace('-', " ")],
        };
        Own {
            stations: vec![
                named("radio-kantipur", "रेडियो कान्तिपुर"),
                named("ujyaalo-radio-network", "उज्यालो रेडियो नेटवर्क"),
                named("radio-nepal", "रेडियो नेपाल"),
                named("bbc-nepali-radio", "बीबीसी नेपाली रेडियो"),
                named("kalika-fm", "कालिका एफएम"),
                named("hits-fm", "हिट्स एफएम"),
                named("radio-annapurna-nepal", "रेडियो अन्नपूर्ण नेपाल"),
                named("annapurna-fm", "अन्नपूर्ण एफएम"),
                named("radio-audio", "रेडियो अडियो"),
                named("c-fm", "सी एफएम"),
                named("radio-naya-nepal-fm", "रेडियो नयाँ नेपाल एफ.एम"),
                named("aagan-fm", "आगन एफ एम"),
            ],
            ..Own::default()
        }
    }

    fn plays(own: &Own, named: &str, said: &str) -> Vec<String> {
        stations(own, Some(named), said)
            .into_iter()
            .map(|(slug, _)| slug)
            .collect()
    }

    #[test]
    fn a_station_goes_by_its_name_in_either_script() {
        let own = own();
        for (named, said, slug) in [
            ("Radio Kantipur", "radio kantipur bajau", "radio-kantipur"),
            ("Kantipur FM", "kantipur fm lagau na", "radio-kantipur"),
            ("Kantipur", "कान्तिपुर रेडियो बजाऊ", "radio-kantipur"),
            ("Ujyaalo", "उज्यालोमा समाचार सुनाऊ", "ujyaalo-radio-network"),
            ("Ujyalo FM", "ujyalo fm play gara", "ujyaalo-radio-network"),
            ("Radio Nepal", "रेडियो नेपाल लगाऊ", "radio-nepal"),
            ("BBC Nepali", "play bbc nepali", "bbc-nepali-radio"),
            ("Hits FM", "हिट्स एफएम बजाऊ", "hits-fm"),
        ] {
            assert_eq!(plays(&own, named, said), [slug], "{said}");
        }
    }

    #[test]
    fn a_name_nobody_said_plays_nothing_of_that_name() {
        let mut own = own();
        let first_four = [
            "radio-kantipur",
            "ujyaalo-radio-network",
            "radio-nepal",
            "bbc-nepali-radio",
        ];
        assert_eq!(plays(&own, "Radio Audio", "radio bajau"), first_four);
        assert_eq!(plays(&own, "FM", "fm sunna man lagyo"), first_four);
        assert_eq!(plays(&own, "Radio", "gaana bajau radio ma"), first_four);
        // The station said, where the engine heard another.
        assert_eq!(
            plays(&own, "Radio Audio", "kalika fm kati bajau"),
            ["kalika-fm"]
        );
        // The user's own comes before the one that played last.
        own.kept.insert(LAST_STATION.into(), json!("hits-fm"));
        assert_eq!(plays(&own, "Radio Audio", "radio bajau"), ["hits-fm"]);
        own.kept
            .insert(RADIO_FAVOURITES.into(), json!(["gone", "radio-nepal"]));
        assert_eq!(plays(&own, "Radio Audio", "radio bajau"), ["radio-nepal"]);
    }

    #[test]
    fn one_that_is_not_there_is_not_replaced_by_another() {
        let mut own = own();
        own.kept
            .insert(RADIO_FAVOURITES.into(), json!(["radio-nepal"]));
        assert!(plays(&own, "Image FM", "image fm bajau").is_empty());
        assert_eq!(play(Some(&own), Some("Image FM"), "x"), page("/radio"));
    }

    #[test]
    fn several_by_a_name_are_offered() {
        assert_eq!(
            plays(&own(), "Annapurna", "annapurna bajau"),
            ["radio-annapurna-nepal", "annapurna-fm"]
        );
    }

    #[test]
    fn an_alert_is_for_something_with_a_price() {
        let mut own = own();
        own.shares = vec![Named {
            id: "NABIL".to_owned(),
            names: vec!["NABIL".to_owned(), "Nabil Bank Limited".to_owned()],
        }];
        let item = |own: &Own, item: &str| match alert(
            Some(own),
            item,
            AlertDirection::Below,
            500.0,
            false,
        )
        .remove(0)
        {
            AssistantAction::Change {
                change: AssistantChange::SetPriceAlert { alert, .. },
            } => Some((alert.item.key(), alert.name)),
            _ => None,
        };
        let nabil = Some(("stock.NABIL".into(), Some("Nabil Bank Limited".into())));
        assert_eq!(item(&own, "gold"), Some(("metal.fineGold".into(), None)));
        assert_eq!(item(&own, "nabil"), nabil);
        assert_eq!(item(&own, "Nabil Bank"), nabil);
        assert_eq!(item(&own, "petrol"), None);
        own.shares.clear();
        assert_eq!(item(&own, "nabil"), Some(("stock.NABIL".into(), None)));
    }
}
