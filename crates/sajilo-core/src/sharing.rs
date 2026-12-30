//! Whether a question to the assistant may be sent to teach its model, and
//! what of it. Nothing here sends anything.
//!
//! Private details can't all be found, least of all in Nepali typed as people
//! type it. So a question isn't repaired: whatever looks private holds the
//! whole of it back, and only kinds of question that aren't about the person
//! are looked at to begin with. A question held back by mistake costs almost
//! nothing.
//!
//! The one repair is a word nobody has heard of. It may be a name the lists
//! lack, or only an odd spelling, so it is left out and a [`GAP`] put there.

use std::collections::HashSet;
use std::sync::LazyLock;

use crate::numerals::to_ascii_digits;
use crate::sound::sound_key;
use crate::tools::typing;
use crate::{places, world_places};

const PEOPLE: &str = include_str!("../../../data/sharing/people.txt");
const PRIVATE: &str = include_str!("../../../data/sharing/private.txt");
const SELF: &str = include_str!("../../../data/sharing/self.txt");
const OWN: &str = include_str!("../../../data/sharing/own.txt");
const WORDS: &str = include_str!("../../../data/sharing/words.txt");

/// The actions whose questions may be sent: what is the same for everyone, and
/// Sajilo's own controls. Any other is private, one added later too until it
/// is put here.
const OPEN: [&str; 32] = [
    "festival_date",
    "day_info",
    "convert_date",
    "get_price",
    "get_forex",
    "get_weather",
    "get_rashifal",
    "play_radio",
    "convert_land",
    "calc_interest",
    "add_vat",
    "list_ipos",
    "latest_news",
    "search_news",
    "next_holiday",
    "log_water",
    "water_today",
    "world_time",
    "share_price",
    "nepse_index",
    "stop_radio",
    "open_screen",
    "get_dividend",
    "fund_nav",
    "list_jobs",
    "convert_weight",
    "stopwatch",
    "radio_volume",
    "pause_reminders",
    "change_setting",
    "help",
    "arrange_screen",
];

/// Stands where an unknown word was.
pub const GAP: &str = "[?]";
/// More unknown words than this and too little is left to learn from.
const MOST_GAPS: usize = 1;
/// Longer than a request; whatever it is, someone is telling something.
const LONGEST: usize = 160;
/// This many figures in a row are a number of something: a phone, an account.
/// A year or a price has fewer.
const LONG_NUMBER: usize = 5;
/// Said one by one, even a short one is a code.
const SAID_NUMBER: usize = 4;
/// Names shorter than this by their sound are only matched as they are
/// written, or half the language would be a name.
const SHORTEST_SOUND: usize = 4;

/// A figure said as a word, by its sound: `paanch`, `panch` and `पाँच` alike.
const FIGURES: [&str; 24] = [
    "sunya", "ek", "dui", "tin", "teen", "char", "panch", "paanch", "chha", "chhau", "sat", "saat",
    "aath", "nau", "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
];

/// What attaches to the end of a word in Nepali letters, longer ones first.
const ENDINGS: [&str; 19] = [
    "हरूलाई",
    "हरुलाई",
    "हरूको",
    "हरुको",
    "हरूले",
    "हरू",
    "हरु",
    "सँग",
    "देखि",
    "कहाँ",
    "सम्म",
    "लाई",
    "बाट",
    "को",
    "का",
    "की",
    "ले",
    "मा",
    "नै",
];
/// The same in English letters. The rest of the word has to be longer than
/// two letters, so `kati` stays whole.
const ENDINGS_TYPED: [&str; 12] = [
    "harulai", "haruko", "harule", "haru", "sanga", "samma", "bata", "lai", "ko", "ka", "le", "ma",
];

/// Why a question stays on the computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// What it was about is the person's own: a plan, a note, a bill.
    Kind,
    /// About the family, the home or work.
    Own,
    /// Nothing was understood, and it is about the person or isn't plain.
    NotUnderstood,
    Empty,
    Long,
    Address,
    Number,
    PrivateWord,
    Name,
    Unknown,
}

/// What may be sent of `question`. `actions` is everything it came to, none
/// when it wasn't understood. `saved` is what the person named things in
/// Sajilo.
pub fn shareable(question: &str, actions: &[&str], saved: &[&str]) -> Result<String, Held> {
    if actions.iter().any(|action| !OPEN.contains(action)) {
        return Err(Held::Kind);
    }
    let question = question.trim();
    if question.is_empty() {
        return Err(Held::Empty);
    }
    if question.chars().count() > LONGEST {
        return Err(Held::Long);
    }
    let plain = to_ascii_digits(question).to_lowercase();
    if is_address(&plain) {
        return Err(Held::Address);
    }
    if has_long_number(&plain) || has_said_number(&plain) {
        return Err(Held::Number);
    }
    let lists = lists();
    let words: Vec<&str> = words_of(&plain).collect();
    if words.iter().any(|word| lists.private.sounds_like(word)) {
        return Err(Held::PrivateWord);
    }
    if words.iter().any(|word| lists.is_name(word)) || names_any(&words, saved) {
        return Err(Held::Name);
    }
    if words.iter().any(|word| lists.own.sounds_like(word)) {
        return Err(Held::Own);
    }
    if actions.is_empty() && words.iter().any(|word| lists.oneself.has(word)) {
        return Err(Held::NotUnderstood);
    }
    let gaps = words.iter().filter(|word| !is_heard_of(word)).count();
    if gaps > 0 && actions.is_empty() {
        return Err(Held::NotUnderstood);
    }
    if gaps > MOST_GAPS {
        return Err(Held::Unknown);
    }
    Ok(with_gaps(question))
}

/// Words by how they are written and how they sound.
struct List {
    written: HashSet<&'static str>,
    sounds: HashSet<String>,
}

impl List {
    fn read(text: &'static str) -> Self {
        let written: HashSet<&str> = text
            .lines()
            .filter(|line| !line.starts_with('#'))
            .flat_map(str::split_whitespace)
            .collect();
        let sounds = written
            .iter()
            .map(|word| sound_key(word))
            .filter(|key| key.chars().count() >= SHORTEST_SOUND)
            .collect();
        Self { written, sounds }
    }

    fn has(&self, word: &str) -> bool {
        forms(word).any(|form| self.written.contains(form))
    }

    /// Also when it is only spelled in another way. An English word isn't
    /// another spelling of anything.
    fn sounds_like(&self, word: &str) -> bool {
        self.has(word)
            || !typing::is_english(word)
                && forms(word).any(|form| self.sounds.contains(&sound_key(form)))
    }
}

struct Lists {
    people: List,
    private: List,
    /// Family, home and work.
    own: List,
    oneself: List,
    words: List,
}

impl Lists {
    /// `parsi`, the day after tomorrow, sounds like more than one name.
    fn is_name(&self, word: &str) -> bool {
        self.people.has(word) || !self.words.has(word) && self.people.sounds_like(word)
    }
}

fn lists() -> &'static Lists {
    static LISTS: LazyLock<Lists> = LazyLock::new(|| Lists {
        people: List::read(PEOPLE),
        private: List::read(PRIVATE),
        own: List::read(OWN),
        oneself: List::read(SELF),
        words: List::read(WORDS),
    });
    &LISTS
}

/// Vowel signs and the virama are part of a word though not letters.
fn in_word(c: char) -> bool {
    c.is_alphanumeric() || ('\u{0900}'..='\u{0963}').contains(&c) || c == '\u{200d}'
}

fn words_of(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c| !in_word(c)).filter(|word| !word.is_empty())
}

/// A word as it is, and without an ending.
fn forms(word: &str) -> impl Iterator<Item = &str> {
    let typed = word.is_ascii();
    let endings: &[&str] = if typed { &ENDINGS_TYPED } else { &ENDINGS };
    let stem = endings
        .iter()
        .find_map(|ending| word.strip_suffix(ending))
        .filter(|stem| !stem.is_empty() && (!typed || stem.len() > 2));
    std::iter::once(word).chain(stem)
}

fn is_address(text: &str) -> bool {
    text.contains('@')
        || text.contains("://")
        || text.contains("www.")
        || text.split_whitespace().any(|part| {
            part.split('/').next().is_some_and(|host| {
                host.rsplit_once('.').is_some_and(|(name, ending)| {
                    name.chars().any(|c| c.is_ascii_alphabetic())
                        && ending.len() > 1
                        && ending.chars().all(|c| c.is_ascii_alphabetic())
                })
            })
        })
}

/// Figures with only spaces and the like between them are one number.
fn has_long_number(text: &str) -> bool {
    let mut figures = 0;
    for c in text.chars() {
        if c.is_ascii_digit() {
            figures += 1;
            if figures >= LONG_NUMBER {
                return true;
            }
        } else if !matches!(c, ' ' | '-' | '.' | ',' | '/') {
            figures = 0;
        }
    }
    false
}

fn has_said_number(text: &str) -> bool {
    static FIGURE: LazyLock<HashSet<String>> =
        LazyLock::new(|| FIGURES.iter().map(|figure| sound_key(figure)).collect());
    let mut said = 0;
    words_of(text).any(|word| {
        let figure = word.len() == 1 && word.as_bytes()[0].is_ascii_digit()
            || FIGURE.contains(&sound_key(word));
        said = if figure { said + 1 } else { 0 };
        said >= SAID_NUMBER
    })
}

/// Whether one of the words is in a name the person gave something. Its
/// everyday words count too: they chose them.
fn names_any(words: &[&str], saved: &[&str]) -> bool {
    saved.iter().any(|name| {
        let name = name.to_lowercase();
        words_of(&name)
            .filter(|part| part.chars().count() > 2)
            .any(|part| {
                let key = sound_key(part);
                words.iter().any(|word| {
                    forms(word)
                        .any(|form| form == part || !key.is_empty() && sound_key(form) == key)
                })
            })
    })
}

fn is_heard_of(word: &str) -> bool {
    word.chars().all(|c| c.is_ascii_digit())
        || lists().words.sounds_like(word)
        || typing::is_known(word)
        || forms(word).any(|form| {
            typing::is_known(form)
                || places::called(form).is_some()
                || !world_places::places_called(form).is_empty()
        })
}

fn with_gaps(question: &str) -> String {
    let mut out = String::with_capacity(question.len());
    let mut rest = question;
    while let Some(first) = rest.chars().next() {
        let inside = in_word(first);
        let end = rest.find(|c| in_word(c) != inside).unwrap_or(rest.len());
        let (part, after) = rest.split_at(end);
        if inside && !is_heard_of(&to_ascii_digits(part).to_lowercase()) {
            out.push_str(GAP);
        } else {
            out.push_str(part);
        }
        rest = after;
    }
    out
}

#[cfg(test)]
mod tests;
