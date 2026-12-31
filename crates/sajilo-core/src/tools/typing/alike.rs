//! What a sentence may have been before one word of it was heard wrong.
//!
//! A listening model writes the sounds it heard, and letters that sound alike
//! change places: "गते" is written "गति". Nothing here knows a phrase, or what
//! a word means. It only knows which letters sound alike, and which words
//! are Nepali at all.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use super::words::WRITTEN;

/// Letters one of which is easily heard as the other.
const ALIKE: [(char, char); 32] = [
    ('ि', 'ी'),
    ('ु', 'ू'),
    ('े', 'ै'),
    ('ो', 'ौ'),
    ('इ', 'ई'),
    ('उ', 'ऊ'),
    ('ए', 'ऐ'),
    ('ओ', 'औ'),
    ('ि', 'े'),
    ('ी', 'े'),
    ('ु', 'ो'),
    ('इ', 'ए'),
    ('ई', 'ए'),
    ('उ', 'ओ'),
    ('क', 'ख'),
    ('ग', 'घ'),
    ('च', 'छ'),
    ('ज', 'झ'),
    ('ट', 'ठ'),
    ('ड', 'ढ'),
    ('त', 'थ'),
    ('द', 'ध'),
    ('प', 'फ'),
    ('ब', 'भ'),
    ('ब', 'व'),
    ('व', 'भ'),
    ('श', 'ष'),
    ('ष', 'स'),
    ('श', 'स'),
    ('ट', 'त'),
    ('ड', 'द'),
    ('ं', 'ँ'),
];
/// The marks for a sound through the nose, often heard where there is none and
/// missed where there is one.
const NASAL: [char; 2] = ['ं', 'ँ'];
/// No such mark goes before one of these.
const JOINED: &str = "ािीुूेैोौ्ृंँ";

/// How often each word appears in written Nepali.
static COUNTS: LazyLock<HashMap<&str, u32>> = LazyLock::new(|| {
    WRITTEN
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let mut parts = line.split('\t');
            Some((parts.next()?, parts.next()?.parse().ok()?))
        })
        .collect()
});

/// Sentences that sound like `text`, the likeliest first and `most` of them:
/// a word heard twice taken as said once, and then one letter of one word
/// changed into a word that is written more often than the others.
pub fn sounding_like(text: &str, most: usize) -> Vec<String> {
    let heard: Vec<&str> = text
        .trim_end_matches(['।', '?', '.', '!', ' '])
        .split_whitespace()
        .collect();
    let mut once = heard.clone();
    once.dedup();

    let mut words: Vec<(u32, usize, String)> = Vec::new();
    for (at, word) in once.iter().enumerate() {
        words.extend(
            one_letter_away(word)
                .into_iter()
                .filter_map(|other| Some((*COUNTS.get(other.as_str())?, at, other))),
        );
    }
    words.sort_by(|one, other| {
        (Reverse(one.0), one.1, &one.2).cmp(&(Reverse(other.0), other.1, &other.2))
    });

    let changed = words.into_iter().map(|(_, at, word)| {
        let mut sentence = once.clone();
        sentence[at] = &word;
        sentence.join(" ")
    });
    (once.len() < heard.len())
        .then(|| once.join(" "))
        .into_iter()
        .chain(changed)
        .take(most)
        .collect()
}

fn one_letter_away(word: &str) -> HashSet<String> {
    let letters: Vec<char> = word.chars().collect();
    let with = |from: usize, to: usize, put: Option<char>| -> String {
        let (before, after) = (&letters[..from], &letters[to..]);
        before
            .iter()
            .copied()
            .chain(put)
            .chain(after.iter().copied())
            .collect()
    };
    let mut found = HashSet::new();
    for (at, &letter) in letters.iter().enumerate() {
        for (one, other) in ALIKE {
            if letter == one {
                found.insert(with(at, at + 1, Some(other)));
            } else if letter == other {
                found.insert(with(at, at + 1, Some(one)));
            }
        }
        if NASAL.contains(&letter) {
            found.insert(with(at, at + 1, None));
        } else if letter != '्'
            && letters
                .get(at + 1)
                .is_none_or(|&next| !JOINED.contains(next))
        {
            found.extend(NASAL.map(|mark| with(at + 1, at + 1, Some(mark))));
        }
    }
    found.remove(word);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_heard_wrong_is_put_right() {
        assert!(sounding_like("आज कति गति हो", 6).contains(&"आज कति गते हो".to_owned()));
    }

    #[test]
    fn a_word_heard_twice_is_taken_as_said_once() {
        assert_eq!(sounding_like("आज आज कति गते हो?", 6)[0], "आज कति गते हो");
    }

    #[test]
    fn only_nepali_words_are_offered_and_never_what_was_heard() {
        for heard in ["नेप्से कति छ", "aaja kati gate ho", "", "  ।", "क्षत्रिय"]
        {
            for other in sounding_like(heard, 50) {
                assert_ne!(other, heard);
                let new = other.split(' ').find(|word| !heard.contains(*word));
                assert!(new.is_none_or(|word| COUNTS.contains_key(word)), "{other}");
            }
        }
        assert!(sounding_like("aaja kati gate ho", 6).is_empty());
    }

    #[test]
    fn the_same_is_offered_every_time_and_no_more_than_asked_for() {
        let once = sounding_like("भोलि छुटी छ", 6);
        assert!(once.len() <= 6 && !once.is_empty());
        assert_eq!(once, sounding_like("भोलि छुटी छ", 6));
    }
}
