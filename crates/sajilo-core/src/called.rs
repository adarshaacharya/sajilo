//! Finding what the user saved by the name they give it, typed or spoken.

use crate::sound::{sound_key, sound_words};

/// Those `asked` is exactly the name of; or else those that have it in their
/// name; or else those where one holds every word of the other, in any order
/// and in either script: "dentist" is "Dentist ko appointment".
pub fn called<'a, T>(
    all: impl IntoIterator<Item = &'a T>,
    name_of: impl Fn(&T) -> &str,
    asked: &str,
) -> Vec<&'a T> {
    let asked = asked.trim().to_lowercase();
    if asked.is_empty() {
        return Vec::new();
    }
    let (key, words) = (sound_key(&asked), sound_words(&asked));
    let all: Vec<(&T, String)> = all
        .into_iter()
        .map(|each| (each, name_of(each).trim().to_lowercase()))
        .collect();
    let same_words = |name: &str| {
        let has = sound_words(name);
        let all_in = |some: &[String], of: &[String]| {
            some.iter().any(|word| word.chars().count() > 1)
                && some.iter().all(|word| of.contains(word))
        };
        !key.is_empty() && sound_key(name) == key || all_in(&words, &has) || all_in(&has, &words)
    };
    let ways: [&dyn Fn(&str) -> bool; 3] = [
        &|name| name == asked,
        &|name| name.contains(&asked),
        &same_words,
    ];
    ways.iter()
        .map(|fits| -> Vec<&T> {
            all.iter()
                .filter(|(_, name)| fits(name))
                .map(|(each, _)| *each)
                .collect()
        })
        .find(|found| !found.is_empty())
        .unwrap_or_default()
}
