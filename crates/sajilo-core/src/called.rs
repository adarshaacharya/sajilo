//! Finding what the user saved by the name they give it, typed or spoken.

use crate::letters::same_word;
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

/// The same for what the user worded: a title is found too when it has an
/// English word as English writes it and `asked` has it in Nepali letters, or
/// the other way round. "मिटिङ" is "office मा meeting". Not for names, where a
/// near thing is another thing.
pub fn titled<'a, T>(
    all: impl IntoIterator<Item = &'a T>,
    title_of: impl Fn(&T) -> &str,
    asked: &str,
) -> Vec<&'a T> {
    let all: Vec<&T> = all.into_iter().collect();
    let found = called(all.iter().copied(), &title_of, asked);
    let asked: Vec<&str> = asked.split_whitespace().collect();
    if !found.is_empty() || asked.is_empty() {
        return found;
    }
    let same = |one: &str, other: &str| {
        let (key, english) = (sound_key(one), same_word(one, other));
        english || key.chars().count() > 1 && key == sound_key(other)
    };
    all.into_iter()
        .filter(|each| {
            let has: Vec<&str> = title_of(each).split_whitespace().collect();
            asked
                .iter()
                .all(|word| has.iter().any(|other| same(word, other)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVED: [&str; 5] = [
        "office मा meeting",
        "dentist appointment",
        "Project deadline",
        "बिजुलीको बिल",
        "आमालाई फोन",
    ];

    #[test]
    fn a_title_is_found_whichever_letters_its_english_words_are_in() {
        for (asked, title) in [
            ("मिटिङ", SAVED[0]),
            ("अफिसको मिटिङ", SAVED[0]),
            ("डेन्टिस्ट अपोइन्टमेन्ट", SAVED[1]),
            ("प्रोजेक्टको डेडलाइन", SAVED[2]),
            ("bijuli ko bill", SAVED[3]),
            ("phone", SAVED[4]),
        ] {
            assert_eq!(titled(&SAVED, |title| title, asked), [&title], "{asked}");
        }
        for asked in ["", "डाक्टर", "अफिसको पार्टी", "party"] {
            assert!(titled(&SAVED, |title| title, asked).is_empty(), "{asked}");
        }
    }

    #[test]
    fn a_name_stays_the_name() {
        assert!(called(&SAVED, |name| name, "डेडलाइन").is_empty());
    }
}
