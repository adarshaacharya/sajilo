//! Typing Nepali the way people chat: `ma office janchu` → `म office जान्छु`.
//!
//! [`super::nepali`] turns letters into letters, which is right only for
//! someone who knows its scheme. This reads whole words: it looks for listed
//! Nepali words that sound like what was typed and takes the likeliest,
//! falling back to the letters when no word fits. Offline, no model.

mod alike;
mod sound;
mod verbs;
mod words;

use std::collections::{BTreeMap, HashMap, HashSet};

pub use alike::sounding_like;

use super::nepali::word_to_devanagari;

/// How a run of text is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    /// Leave English words, capitals (`ATM`) and web addresses as typed.
    pub keep_english: bool,
    /// Turn the last word too, though nothing follows it yet.
    pub finished: bool,
}

/// Spellings the user chose over the engine's own.
#[derive(Debug, Clone, Default)]
pub struct Picks {
    /// Remembered for good: the typed word in small letters → its reading.
    pub learned: HashMap<String, String>,
    /// Chosen for one place in this text: a [`Word::key`] → its reading.
    pub here: BTreeMap<String, String>,
}

/// A stretch of the text read: a word that was typed, or what stands between.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub text: String,
    pub word: Option<Word>,
}

/// Where a piece came from, for choosing another spelling of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub typed: String,
    /// The typed word and which one of its kind it is (`pani#2`), so a choice
    /// stays with its word while the text around it is edited.
    pub key: String,
}

/// `text` with the words typed in English letters read as Nepali. `before` is
/// what stands ahead of it on the line, for the few words that depend on it.
pub fn read(text: &str, before: &str, reading: Reading, picks: &Picks) -> String {
    pieces(text, before, reading, picks)
        .into_iter()
        .map(|piece| piece.text)
        .collect()
}

/// The same, piece by piece.
pub fn pieces(text: &str, before: &str, reading: Reading, picks: &Picks) -> Vec<Piece> {
    let mut out = Reader::default();
    let mut seen: HashMap<String, u32> = HashMap::new();
    for chunk in text.split_inclusive(char::is_whitespace) {
        if reading.keep_english && is_address(chunk) {
            out.between(chunk);
            continue;
        }
        let mut rest = chunk;
        while let Some(start) = rest.find(is_typed) {
            out.between(&rest[..start]);
            rest = &rest[start..];
            let end = rest.find(|c| !is_typed(c)).unwrap_or(rest.len());
            let (typed, after) = rest.split_at(end);
            rest = after;
            // Only the last chunk can end without a space after it.
            if after.is_empty() && !reading.finished && !chunk.ends_with(char::is_whitespace) {
                out.between(typed);
                continue;
            }
            let small = typed.to_ascii_lowercase();
            let nth = seen.entry(small.clone()).or_default();
            *nth += 1;
            let key = format!("{small}#{nth}");
            let read = if let Some(chosen) = picks.here.get(&key) {
                chosen.clone()
            } else if let Some(placed) = by_place(typed, before, &out.so_far) {
                placed.to_owned()
            } else if let Some(learned) = picks.learned.get(&small).filter(|_| can_learn(typed)) {
                learned.clone()
            } else {
                suggestions(typed, reading.keep_english).swap_remove(0)
            };
            out.word(
                read,
                Word {
                    typed: typed.to_owned(),
                    key,
                },
            );
        }
        out.between(rest);
    }
    out.pieces
}

/// Collects pieces, running the text between words together.
#[derive(Default)]
struct Reader {
    pieces: Vec<Piece>,
    so_far: String,
}

impl Reader {
    fn between(&mut self, text: &str) {
        self.so_far.push_str(text);
        match self.pieces.last_mut() {
            _ if text.is_empty() => {}
            Some(Piece {
                text: last,
                word: None,
            }) => last.push_str(text),
            _ => self.pieces.push(Piece {
                text: text.to_owned(),
                word: None,
            }),
        }
    }

    fn word(&mut self, text: String, word: Word) {
        self.so_far.push_str(&text);
        self.pieces.push(Piece {
            text,
            word: Some(word),
        });
    }
}

/// Whether `word`, in small letters, is an English word on the lists.
pub fn is_english(word: &str) -> bool {
    words::all().is_english(word)
}

/// The words on the lists that `typed`, in small letters, could be, the
/// likeliest first.
pub fn listed(typed: &str) -> Vec<String> {
    let words = words::all();
    let mut found = words.find(typed);
    found.retain(|word| words.is_written(word));
    found
}

/// Whether `word`, in small letters of either script, is on the lists or
/// close to one that is.
pub fn is_known(word: &str) -> bool {
    let words = words::all();
    words.is_english(word) || words.is_written(word) || !words.find(word).is_empty()
}

/// Whether a choice for `typed` should be remembered. Not for a word its
/// place decides (`ma`, `pani`): one sentence's choice is wrong in the next.
/// Nor for one spelled out letter by letter, which already says what it is.
pub fn can_learn(typed: &str) -> bool {
    !by_place_applies(typed) && !spells_it_out(typed)
}

/// What `typed` can be changed to, likeliest first, with the English letters
/// as typed at the end.
pub fn choices(typed: &str, keep_english: bool) -> Vec<String> {
    /// As many as a small menu shows without scrolling.
    const MOST: usize = 5;
    let mut out = suggestions(typed, keep_english);
    out.retain(|word| word != typed);
    out.truncate(MOST);
    out.push(typed.to_owned());
    out
}

/// Words spelled alike in English letters that their place in the sentence
/// tells apart: `ma` is म opening a sentence and मा after a noun, and `pani`
/// is पानी where पनि cannot stand.
fn by_place(word: &str, before: &str, out: &str) -> Option<&'static str> {
    /// After these a new subject starts, as at the start of a sentence.
    const LEAD_IN: [&str; 22] = [
        "र",
        "अनि",
        "तर",
        "कि",
        "भने",
        "अब",
        "आज",
        "भोलि",
        "हिजो",
        "अहिले",
        "किन",
        "कसरी",
        "यदि",
        "त",
        "हो",
        "हैन",
        "पनि",
        "फेरि",
        "दाइ",
        "दिदी",
        "ra",
        "and",
    ];
    const BEFORE_WATER: [&str; 7] = ["तातो", "चिसो", "खाने", "धेरै", "अलिकति", "सफा", "एकछिन"];
    if !by_place_applies(word) {
        return None;
    }
    let so_far = if out.trim().is_empty() { before } else { out };
    let so_far = so_far.trim_end();
    let last = so_far.split_whitespace().next_back().unwrap_or("");
    let opens =
        !last.ends_with(|c: char| c.is_alphanumeric() || ('\u{0900}'..='\u{0963}').contains(&c));
    Some(if word.eq_ignore_ascii_case("ma") {
        if opens || LEAD_IN.contains(&last) {
            "म"
        } else {
            "मा"
        }
    } else if opens || BEFORE_WATER.contains(&last) {
        "पानी"
    } else {
        "पनि"
    })
}

fn by_place_applies(word: &str) -> bool {
    word.eq_ignore_ascii_case("ma") || word.eq_ignore_ascii_case("pani")
}

/// Every reading of `word`, likeliest first; never empty.
pub fn suggestions(word: &str, keep_english: bool) -> Vec<String> {
    // Chat's `x` is छ, which the letter scheme has no key for.
    let by_letter = word_to_devanagari(&word.replace(['x', 'X'], "chh"));
    if spells_it_out(word) {
        return vec![by_letter];
    }
    let words = words::all();
    let typed = word.to_ascii_lowercase();
    let mut out = Vec::new();
    if keep_english && (is_capitals(word) || words.is_english(&typed)) {
        out.push(word.to_owned());
    }
    out.extend(words.find(&typed));
    out.push(by_letter);
    let mut seen = HashSet::new();
    out.retain(|reading| seen.insert(reading.clone()));
    out
}

fn is_typed(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '~'
}

/// A capital inside a word, or `~`, is someone using the letter scheme
/// (`paTak`, `chaa~d`), so the letters are taken at their word.
fn spells_it_out(word: &str) -> bool {
    word.contains('~')
        || (!is_capitals(word) && word.chars().skip(1).any(|c| c.is_ascii_uppercase()))
}

fn is_capitals(word: &str) -> bool {
    word.len() > 1 && word.chars().all(|c| c.is_ascii_uppercase())
}

fn is_address(chunk: &str) -> bool {
    chunk.contains("://") || chunk.starts_with("www.") || chunk.trim_matches('@').contains('@')
}

#[cfg(test)]
mod tests;
