//! Which words of a spoken sentence are English, for writing them in English
//! letters.
//!
//! The listening model writes all it hears in Nepali letters, "अफिसमा मिटिङ".
//! A small language model then writes the sentence once more, "office मा
//! meeting". It is right about three English words in four, and now and then
//! makes English of a Nepali word. So nothing it wrote is taken as it is: the
//! two sentences are laid beside each other, and a word is only changed when
//! four things hold.
//!
//! 1. It is no Nepali word that people use a lot.
//! 2. The listening model was sure of it. What was misheard sounds like
//!    anything.
//! 3. The language model was sure of the English word.
//! 4. That is a common English word.
//!
//! The limits were chosen on recordings and then tried once on 1,646 others:
//! 14 of 1,000 sentences with no English in them were changed. They belong
//! together with how words are compared here, so a change to any of it has to
//! be measured again. See `data/letters/README.md`.

use std::collections::HashSet;
use std::sync::LazyLock;

use unicode_normalization::UnicodeNormalization;

static NEPALI: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    include_str!("../../../data/letters/nepali-words.txt")
        .lines()
        .collect()
});
/// The common ones, without the rude ones: a place called "बगर" would be one.
static ENGLISH: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    let rude: HashSet<&str> = words(include_str!("../../../data/letters/rude-words.txt")).collect();
    words(include_str!("../../../data/typing/english-words.txt"))
        .chain(words(include_str!(
            "../../../data/typing/english-extra.txt"
        )))
        .filter(|word| !rude.contains(word))
        .collect()
});

fn words(list: &str) -> impl Iterator<Item = &str> {
    list.lines()
        .filter(|line| !line.starts_with('#'))
        .flat_map(str::split_whitespace)
}

/// How sure the listening model has to be of each piece of a word, from 0 to
/// 1, where its release doesn't say. Every model is sure in its own way, so
/// this is measured anew for each.
pub const HEARD: f64 = 0.902;
/// How likely each piece of a word has to be as it was written.
const WRITTEN: f64 = 0.5;

/// What attaches to the end of a word, longer ones first.
const ENDINGS: [&str; 27] = [
    "हरूलाई",
    "हरुलाई",
    "हरूबाट",
    "हरूसँग",
    "हरुसँग",
    "द्वारा",
    "हरूको",
    "हरुको",
    "हरूमा",
    "हरुमा",
    "हरूले",
    "हरुले",
    "सँगको",
    "भन्दा",
    "देखि",
    "सम्म",
    "हरू",
    "हरु",
    "सँग",
    "बाट",
    "लाई",
    "को",
    "का",
    "की",
    "मा",
    "ले",
    "कै",
];
/// The same and more, taken off before a word is looked up in [`NEPALI`], which
/// was counted without them.
const MORE_ENDINGS: [&str; 38] = [
    "हरूलाई",
    "हरुलाई",
    "हरूबाट",
    "हरूसँग",
    "हरुसँग",
    "द्वारा",
    "मार्फत",
    "हरूको",
    "हरुको",
    "हरूमा",
    "हरुमा",
    "हरूले",
    "हरुले",
    "सँगको",
    "भन्दा",
    "मात्र",
    "भित्र",
    "देखि",
    "सम्म",
    "सँगै",
    "माथि",
    "सहित",
    "हरू",
    "हरु",
    "सँग",
    "बाट",
    "लाई",
    "पछि",
    "अघि",
    "तिर",
    "को",
    "का",
    "की",
    "मा",
    "ले",
    "कै",
    "मै",
    "नै",
];

/// A word as it was heard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    /// The listening model was sure enough of every piece of it; see [`HEARD`].
    pub clear: bool,
}

/// The sentence as the language model wrote it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reply {
    pub text: String,
    /// The pieces `text` is made of: how many bytes, and how likely.
    pub pieces: Vec<(usize, f64)>,
}

/// A word that is written in English letters.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Change {
    /// The word as it was heard, without its ending.
    stem: String,
    english: String,
    ending: String,
}

/// A sentence with its English words in English letters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    line: String,
    /// Never none.
    changes: Vec<Change>,
}

impl Written {
    /// The whole sentence.
    pub fn line(&self) -> &str {
        &self.line
    }

    /// `text`, which is made of words of the sentence, with the same words
    /// written the same way. Words the sentence doesn't have stay.
    pub fn put_into(&self, text: &str) -> String {
        rewrite(text, |word| {
            stems(word).find_map(|(stem, ending)| {
                let change = self.changes.iter().find(|change| change.stem == stem)?;
                Some(with_ending(&change.english, ending))
            })
        })
    }
}

/// `heard` as the language model is given it, and each word of that with how
/// sure the listening model was of it. `None` when no word of it could be
/// changed whatever the reply is, so there is no need to ask.
pub fn to_ask(text: &str, heard: &[Word]) -> Option<String> {
    let words = with_clear(text, heard)?;
    words
        .iter()
        .any(|(word, clear)| may_change(word, *clear))
        .then(|| {
            let words: Vec<_> = words.into_iter().map(|(word, _)| word).collect();
            words.join(" ")
        })
}

/// Whether one is a word in Nepali letters and the other the English word it
/// sounds like: "मिटिङ" and "meeting". Of 39 common ones it knows 38, and it
/// takes 1 pair in 1,482 of them for the same that isn't.
pub fn same_word(one: &str, other: &str) -> bool {
    const ALIKE: f64 = 0.7;
    let (nepali, english) = if is_nepali(one) {
        (one, other)
    } else {
        (other, one)
    };
    let english = english.to_ascii_lowercase();
    is_nepali(nepali)
        && is_english(&english)
        && english.len() > 2
        && stems(nepali).any(|(stem, _)| alike(stem, &english) >= ALIKE)
}

/// What is left of `reply` to the sentence `text` once every word was checked.
/// `None` when nothing is.
pub fn checked(text: &str, heard: &[Word], reply: &Reply) -> Option<Written> {
    let heard = with_clear(text, heard)?;
    let words: Vec<&str> = heard.iter().map(|(word, _)| word.as_str()).collect();
    let sure = sure_of_english(reply);
    let mut at = 0;
    let mut changed = Vec::with_capacity(words.len());
    for ((word, clear), english) in heard.iter().zip(english_for(&words, &reply.text)) {
        if english.is_empty() || !is_nepali(word) || ENDINGS.contains(&word.as_str()) {
            changed.push(None);
            continue;
        }
        let mut least = 1.0_f64;
        for part in &english {
            // The same word in the reply, further on than the last one.
            let found = (at..sure.len()).find(|n| sure[*n].0 == *part);
            least = least.min(found.map_or(0.0, |n| sure[n].1));
            at = found.map_or(at, |n| n + 1);
        }
        let holds = may_change(word, *clear)
            && least >= WRITTEN
            && english.iter().all(|part| ENGLISH.contains(part.as_str()));
        changed.push(holds.then(|| {
            let (stem, ending) = split_for(word, &english.concat());
            Change {
                stem: stem.to_owned(),
                english: english.join(" "),
                ending: ending.to_owned(),
            }
        }));
    }
    let mut each = changed.iter();
    let line = rewrite(text, |_| {
        let change = each.next()?.as_ref()?;
        Some(with_ending(&change.english, &change.ending))
    });
    let changes: Vec<_> = changed.into_iter().flatten().collect();
    (!changes.is_empty()).then_some(Written { line, changes })
}

/// Whether the word itself and how it was heard allow a change.
fn may_change(word: &str, clear: bool) -> bool {
    clear && is_nepali(word) && !ENDINGS.contains(&word) && !NEPALI.contains(bare(word))
}

/// The words of `text` and whether each was heard clearly. `None`
/// when `heard` isn't the same sentence: then nothing is known of it.
fn with_clear(text: &str, heard: &[Word]) -> Option<Vec<(String, bool)>> {
    let clear: Vec<bool> = heard
        .iter()
        .flat_map(|word| {
            let parts = clean(&word.text)
                .split(' ')
                .filter(|w| !w.is_empty())
                .count();
            std::iter::repeat_n(word.clear, parts)
        })
        .collect();
    let text = clean(text);
    let words: Vec<_> = text.split_whitespace().map(str::to_owned).collect();
    (words.len() == clear.len()).then(|| words.into_iter().zip(clear).collect())
}

fn with_ending(english: &str, ending: &str) -> String {
    if ending.is_empty() {
        english.to_owned()
    } else {
        format!("{english} {ending}")
    }
}

/// `text` with each word that `new` has something else for in its place. What
/// isn't a word, and every word that stays, is as it was.
fn rewrite(text: &str, mut new: impl FnMut(&str) -> Option<String>) -> String {
    let written: Vec<String> = text
        .split_whitespace()
        .map(|token| {
            let cleaned = clean(token);
            let parts: Vec<(&str, Option<String>)> = cleaned
                .split_whitespace()
                .map(|part| (part, new(part)))
                .collect();
            match parts.as_slice() {
                [(was, Some(now))] if token.contains(was) => token.replace(was, now),
                parts if parts.iter().any(|(_, now)| now.is_some()) => parts
                    .iter()
                    .map(|(was, now)| now.as_deref().unwrap_or(was))
                    .collect::<Vec<_>>()
                    .join(" "),
                _ => token.to_owned(),
            }
        })
        .collect();
    written.join(" ")
}

/// Small letters, no signs, one space between words. Letters of the other
/// Indian scripts become Nepali ones.
fn clean(text: &str) -> String {
    let text: String = text
        .chars()
        .map(|c| match u32::from(c) {
            code @ 0x980..0xD80 => char::from_u32(0x900 + code % 128).unwrap_or(c),
            _ => c,
        })
        .nfc()
        .flat_map(char::to_lowercase)
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200d}' | '\u{feff}' | '\u{2060}'))
        .map(|c| if is_of_a_word(c) { c } else { ' ' })
        .collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A letter, a figure, or a mark on one.
fn is_of_a_word(c: char) -> bool {
    match c {
        '\u{900}'..='\u{97f}' => !matches!(c, '।' | '॥' | '॰'),
        '\u{300}'..='\u{36f}' => true,
        _ => c.is_alphanumeric(),
    }
}

fn is_nepali(word: &str) -> bool {
    !word.is_empty() && word.chars().all(|c| matches!(c, '\u{900}'..='\u{97f}'))
}

fn is_english(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|c| c.is_ascii_lowercase())
}

/// The word as it is, and without an ending.
fn stems(word: &str) -> impl Iterator<Item = (&str, &'static str)> {
    let without = ENDINGS.iter().filter_map(move |ending| {
        let stem = word.strip_suffix(ending)?;
        (stem.chars().count() >= 2).then_some((stem, *ending))
    });
    std::iter::once((word, "")).chain(without)
}

/// Without any of its endings, as in [`NEPALI`].
fn bare(mut word: &str) -> &str {
    while let Some(stem) = MORE_ENDINGS.iter().find_map(|ending| {
        word.strip_suffix(ending)
            .filter(|stem| stem.chars().count() >= 3)
    }) {
        word = stem;
    }
    word
}

/// Where `word` ends and its ending begins, given that it is `english`.
fn split_for<'a>(word: &'a str, english: &str) -> (&'a str, &'static str) {
    stems(word)
        .map(|(stem, ending)| (alike(stem, english), stem, ending))
        .reduce(|best, one| {
            // Of two alike the shorter ending.
            let better = one.0 > best.0
                || (one.0 >= best.0 && one.2.chars().count() < best.2.chars().count());
            if better { one } else { best }
        })
        .map_or((word, ""), |(_, stem, ending)| (stem, ending))
}

/// Each English word of the reply, with how likely the least likely piece of
/// it was.
fn sure_of_english(reply: &Reply) -> Vec<(String, f64)> {
    let mut end = 0;
    let pieces: Vec<_> = reply
        .pieces
        .iter()
        .map(|(bytes, likely)| {
            let start = end;
            end += bytes;
            (start..end, *likely)
        })
        .collect();
    let bytes = reply.text.as_bytes();
    let mut words = Vec::new();
    let mut from = 0;
    while let Some(first) = bytes[from..].iter().position(u8::is_ascii_alphabetic) {
        let start = from + first;
        let many = bytes[start..]
            .iter()
            .take_while(|byte| byte.is_ascii_alphabetic())
            .count();
        from = start + many;
        let least = pieces
            .iter()
            .filter(|(at, _)| at.start < from && at.end > start)
            .map(|(_, likely)| *likely)
            .reduce(f64::min);
        words.push((
            reply.text[start..from].to_ascii_lowercase(),
            least.unwrap_or(0.0),
        ));
    }
    words
}

/// What the reply has in the place of each word: English words, or none. Both
/// are in the same order, so this is the cheapest way to lay one beside the
/// other, where a word costs less the more it sounds like its counterpart.
fn english_for(words: &[&str], reply: &str) -> Vec<Vec<String>> {
    /// A word left out, on either side.
    const ALONE: f64 = 1.1;
    let new = clean(&apart(reply));
    let new: Vec<&str> = new.split_whitespace().collect();
    let (rows, columns) = (words.len(), new.len());
    // The cost of getting here, and from where.
    let mut best = vec![vec![(f64::INFINITY, (0, 0)); columns + 1]; rows + 1];
    best[0][0].0 = 0.0;
    for i in 0..=rows {
        for j in 0..=columns {
            let so_far = best[i][j].0;
            if so_far.is_infinite() {
                continue;
            }
            let mut step = |i_to: usize, j_to: usize, cost: f64| {
                if i_to <= rows && j_to <= columns && so_far + cost < best[i_to][j_to].0 {
                    best[i_to][j_to] = (so_far + cost, (i, j));
                }
            };
            step(i + 1, j, ALONE);
            step(i, j + 1, ALONE);
            for many in 1..=3 {
                if i < rows && j + many <= columns {
                    step(i + 1, j + many, cost(words[i], &new[j..j + many]));
                }
            }
        }
    }
    let mut out = vec![Vec::new(); rows];
    let (mut i, mut j) = (rows, columns);
    while (i, j) != (0, 0) {
        let (i_from, j_from) = best[i][j].1;
        if i_from < i {
            let english = new[j_from..j].iter().filter(|word| is_english(word));
            out[i_from] = english.map(|word| (*word).to_owned()).collect();
        }
        (i, j) = (i_from, j_from);
    }
    out
}

/// With a space wherever an English letter stands right before a Nepali one.
fn apart(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut before = ' ';
    for c in text.chars() {
        if before.is_ascii_alphabetic() && matches!(c, '\u{900}'..='\u{97f}') {
            out.push(' ');
        }
        out.push(c);
        before = c;
    }
    out
}

fn cost(word: &str, group: &[&str]) -> f64 {
    if group.concat() == word {
        return 0.0;
    }
    let english: String = group
        .iter()
        .copied()
        .filter(|part| is_english(part))
        .collect();
    if english.is_empty() {
        return 1.2;
    }
    let most = stems(word)
        .map(|(stem, _)| alike(stem, &english))
        .fold(0.0, f64::max);
    #[allow(clippy::cast_precision_loss)] // at most three
    let many = group.len() as f64;
    1.0 - most + 0.05 * many
}

/// How alike a word in Nepali letters sounds to an English one, from 0 to 1.
/// By sounds and not by a list, so it also knows words nobody listed.
fn alike(nepali: &str, english: &str) -> f64 {
    let (a, b) = (nepali_sounds(nepali), english_sounds(english));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let left_out = |c: char| match c {
        'A' | 'I' | 'U' => 0.35,
        'r' | 'h' | 'y' | 'v' => 0.5,
        _ => 1.0,
    };
    let instead = |x: char, y: char| {
        if x == y {
            0.0
        } else if is_vowel(x) && is_vowel(y) {
            0.2
        } else if NEAR.contains(&(x, y)) || NEAR.contains(&(y, x)) {
            0.3
        } else {
            1.0
        }
    };
    let mut row = vec![0.0_f64];
    for y in &b {
        row.push(row[row.len() - 1] + left_out(*y));
    }
    for x in &a {
        let mut next = vec![row[0] + left_out(*x)];
        for (j, y) in b.iter().enumerate() {
            next.push(
                (next[j] + left_out(*y))
                    .min(row[j + 1] + left_out(*x))
                    .min(row[j] + instead(*x, *y)),
            );
        }
        row = next;
    }
    let all = |sounds: &[char]| sounds.iter().map(|c| left_out(*c)).sum::<f64>();
    (1.0 - row[row.len() - 1] / all(&a).max(all(&b))).max(0.0)
}

/// Sounds that are often taken for each other.
const NEAR: [(char, char); 20] = [
    ('k', 's'),
    ('k', 'C'),
    ('g', 'j'),
    ('g', 'G'),
    ('j', 'G'),
    ('s', 'S'),
    ('s', 'j'),
    ('s', 'C'),
    ('S', 'C'),
    ('p', 'f'),
    ('b', 'v'),
    ('t', 'd'),
    ('j', 'C'),
    ('y', 'I'),
    ('v', 'U'),
    ('y', 'j'),
    ('t', 'C'),
    ('d', 'j'),
    ('k', 'g'),
    ('S', 'j'),
];

const fn is_vowel(sound: char) -> bool {
    matches!(sound, 'A' | 'I' | 'U')
}

/// Of vowels in a row only the first, and of any sound in a row only one.
fn tidy(sounds: impl IntoIterator<Item = char>) -> Vec<char> {
    let mut out: Vec<char> = Vec::new();
    for sound in sounds {
        let again = out
            .last()
            .is_some_and(|last| *last == sound || (is_vowel(*last) && is_vowel(sound)));
        if !again {
            out.push(sound);
        }
    }
    out
}

/// The sounds of a word in Nepali letters: capitals for vowels, and for sounds
/// that English writes with two letters.
fn nepali_sounds(word: &str) -> Vec<char> {
    // These two are none of the letters below: the vowel after them isn't
    // heard, and the second has no sound of its own here. That is how the
    // limits were measured.
    let word: Vec<char> = word
        .replace("ज\u{93c}", "z")
        .replace("फ\u{93c}", "f")
        .chars()
        .filter(|c| *c != NUKTA)
        .collect();
    let mut out = Vec::with_capacity(word.len() * 2);
    for (i, c) in word.iter().enumerate() {
        let next = word.get(i + 1).copied();
        if let Some(vowel) = nepali_vowel(*c) {
            out.push(vowel);
        } else if let Some(consonant) = nepali_consonant(*c) {
            out.push(consonant);
            // The vowel that is not written.
            if next.is_some_and(|n| nepali_consonant(n).is_some() || "ंँअआइईउऊएऐओऔ".contains(n))
            {
                out.push('A');
            }
        } else if matches!(c, 'ं' | 'ँ') {
            let closed = next.is_some_and(|n| "पफबभम".contains(n));
            out.push(if closed { 'm' } else { 'n' });
        } else if *c == 'z' {
            out.push('j');
        } else if *c == 'ः' {
            out.push('h');
        }
    }
    tidy(out)
}

/// The dot under a letter, as in "फ़".
const NUKTA: char = '\u{93c}';

const fn nepali_vowel(c: char) -> Option<char> {
    Some(match c {
        'अ' | 'आ' | 'ा' | 'ऍ' | 'ॅ' => 'A',
        'इ' | 'ई' | 'ि' | 'ी' | 'ए' | 'े' | 'ऐ' | 'ै' | 'य' | 'ऋ' | 'ृ' => {
            'I'
        }
        'उ' | 'ऊ' | 'ु' | 'ू' | 'ओ' | 'औ' | 'ो' | 'ौ' | 'ऑ' | 'ॉ' => 'U',
        _ => return None,
    })
}

const fn nepali_consonant(c: char) -> Option<char> {
    Some(match c {
        'क' | 'ख' => 'k',
        'ग' | 'घ' => 'g',
        'च' | 'छ' => 'C',
        'ज' | 'झ' => 'j',
        'ट' | 'ठ' | 'त' | 'थ' => 't',
        'ड' | 'ढ' | 'द' | 'ध' => 'd',
        'ण' | 'न' | 'ञ' | 'ङ' => 'n',
        'प' => 'p',
        'फ' => 'f',
        'ब' | 'भ' => 'b',
        'म' => 'm',
        'य' => 'y',
        'र' => 'r',
        'ल' => 'l',
        'व' => 'v',
        'श' | 'ष' => 'S',
        'स' => 's',
        'ह' => 'h',
        _ => return None,
    })
}

/// The sounds of an English word, in the same letters. In the order they are
/// looked for.
fn english_sounds(word: &str) -> Vec<char> {
    const SPELLINGS: [(&str, &str); 16] = [
        ("tion", "Sn"),
        ("sion", "Sn"),
        ("cian", "Sn"),
        ("ture", "Cr"),
        ("tch", "C"),
        ("sch", "sk"),
        ("ph", "f"),
        ("ck", "k"),
        ("dge", "j"),
        ("ch", "C"),
        ("sh", "S"),
        ("th", "t"),
        ("ght", "t"),
        ("gh", ""),
        ("qu", "kv"),
        ("x", "ks"),
    ];
    let mut word = word.to_owned();
    for (spelling, sound) in SPELLINGS {
        word = word.replace(spelling, sound);
    }
    let vowel = |c: Option<&char>| c.is_some_and(|c| "aeiou".contains(*c));
    // "sing" ends in one sound, "finger" does not.
    let letters: Vec<char> = word.chars().collect();
    let mut heard = Vec::with_capacity(letters.len());
    for (i, c) in letters.iter().enumerate() {
        let after_n = *c == 'g' && i > 0 && letters[i - 1] == 'n';
        if !after_n || vowel(letters.get(i + 1)) {
            heard.push(*c);
        }
    }
    for (silent, sound) in [(['k', 'n'], 'n'), (['w', 'r'], 'r'), (['p', 's'], 's')] {
        if heard.starts_with(&silent) {
            heard.splice(..2, [sound]);
        }
    }
    let soft = |c: Option<&char>| matches!(c, Some('e' | 'i' | 'y'));
    let silent_e =
        heard.len() > 1 && heard.last() == Some(&'e') && !vowel(heard.get(heard.len() - 2));
    let sounds = heard.iter().enumerate().map(|(i, c)| match c {
        'c' if soft(heard.get(i + 1)) => 's',
        'g' if soft(heard.get(i + 1)) => 'G',
        'c' | 'q' => 'k',
        'z' => 'j',
        'w' => 'v',
        'y' if i == 0 => 'y',
        'a' => 'A',
        'e' | 'i' | 'y' => 'I',
        'o' | 'u' => 'U',
        c => *c,
    });
    let many = heard.len() - usize::from(silent_e);
    tidy(sounds.take(many))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All of it heard clearly, and written without a doubt.
    fn sentence(text: &str, reply: &str) -> (Vec<Word>, Reply) {
        let heard = text.split_whitespace().map(|word| Word {
            text: word.to_owned(),
            clear: true,
        });
        let pieces = reply.split_inclusive(' ').map(|piece| (piece.len(), 0.99));
        (
            heard.collect(),
            Reply {
                text: reply.to_owned(),
                pieces: pieces.collect(),
            },
        )
    }

    fn line(text: &str, reply: &str) -> Option<String> {
        let (heard, reply) = sentence(text, reply);
        checked(text, &heard, &reply).map(|written| written.line().to_owned())
    }

    /// As the code the limits were measured with gives them.
    #[test]
    fn english_words_get_english_letters_and_the_rest_stays() {
        for (text, reply, now) in [
            (
                "भोलि तीन बजे अफिसमा मिटिङ छ",
                "भोलि तीन बजे office मा meeting छ",
                "भोलि तीन बजे office मा meeting छ",
            ),
            (
                "डेन्टिस्टलाई फोन गर्नु छ, रिमाइन्डर राख।",
                "Dentist लाई phone गर्नु छ reminder राख",
                "dentist लाई phone गर्नु छ, reminder राख।",
            ),
            (
                "वाइफाइको पासवर्ड नोट गर",
                "wifi को password note गर",
                "wifi को password note गर",
            ),
            // One word that English writes as two.
            ("टुथपेस्ट किन", "tooth paste किन", "tooth paste किन"),
            // The end is missing.
            (
                "प्रेजेन्टेसन तयार गर्नु छ",
                "presentation तयार",
                "presentation तयार गर्नु छ",
            ),
            // The first is no English word.
            (
                "सब्स्क्रिप्सन क्यान्सल गर",
                "subscriptionn cancel गर",
                "सब्स्क्रिप्सन cancel गर",
            ),
        ] {
            assert_eq!(line(text, reply).as_deref(), Some(now), "{text}");
        }
    }

    /// Sentences with what the models really made of them, and what the code
    /// the limits were measured with showed: `t` was heard, each word as
    /// surely as `h`, `r` is the reply, `p` its pieces, and `f` was shown.
    /// Not all of it is right: "crews" was a name.
    #[test]
    fn it_shows_what_was_measured() {
        let cases = include_str!("../../../fixtures/assistant/letters.jsonl");
        assert_eq!(cases.lines().count(), 68);
        for case in cases.lines() {
            let case: serde_json::Value = serde_json::from_str(case).unwrap();
            let text = case["t"].as_str().unwrap();
            let words = clean(text);
            let words = words.split(' ').filter(|word| !word.is_empty());
            let heard: Vec<Word> = words
                .enumerate()
                .map(|(at, word)| Word {
                    text: word.to_owned(),
                    clear: case["h"]
                        .get(at)
                        .is_none_or(|sure| sure.as_f64().unwrap() >= HEARD),
                })
                .collect();
            let pieces = case["p"].as_str().unwrap_or_default().split(' ');
            let pieces = pieces.filter(|piece| !piece.is_empty()).map(|piece| {
                let (bytes, likely) = piece.split_once(':').unwrap_or((piece, "1"));
                (bytes.parse().unwrap(), likely.parse().unwrap())
            });
            let reply = Reply {
                text: case["r"].as_str().unwrap_or_default().to_owned(),
                pieces: pieces.collect(),
            };
            let shown = checked(text, &heard, &reply);
            let shown = shown.as_ref().map_or(text, Written::line);
            assert_eq!(shown, case["f"].as_str().unwrap_or(text));
        }
    }

    #[test]
    fn a_word_only_changes_when_all_four_hold() {
        let text = "डेडलाइन कहिले हो";
        let (heard, reply) = sentence(text, "deadline कहिले हो");
        assert!(checked(text, &heard, &reply).is_some());

        let mut unclear = heard.clone();
        unclear[0].clear = false;
        assert_eq!(checked(text, &unclear, &reply), None);
        assert_eq!(to_ask(text, &unclear), None, "no need to ask");

        let mut unsure = reply;
        unsure.pieces[0].1 = 0.49;
        assert_eq!(checked(text, &heard, &unsure), None);

        assert_eq!(line(text, "dedlain कहिले हो"), None, "no English word");
        assert_eq!(line("काम कहिले हो", "come कहिले हो"), None, "Nepali");
        assert_eq!(line("बगर कहाँ हो", "bugger कहाँ हो"), None, "rude");
    }

    /// Nothing is known then of how well any word was heard.
    #[test]
    fn it_leaves_a_sentence_it_does_not_know_the_words_of() {
        let (mut heard, reply) = sentence("डेडलाइन कहिले हो", "deadline कहिले हो");
        heard.pop();
        assert_eq!(to_ask("डेडलाइन कहिले हो", &heard), None);
        assert_eq!(checked("डेडलाइन कहिले हो", &heard, &reply), None);
        assert_eq!(to_ask("", &[]), None);
    }

    #[test]
    fn it_asks_with_nothing_but_the_words() {
        let (heard, _) = sentence("अफिस<turn|>मा, मिटिङ।", "");
        assert_eq!(
            to_ask("अफिस<turn|>मा, मिटिङ।", &heard).as_deref(),
            Some("अफिस turn मा मिटिङ")
        );
    }

    #[test]
    fn a_reply_about_something_else_changes_nothing_it_should_not() {
        for reply in ["", "।", "अफिसमा मिटिङ", "🙂🙂", "मा मा मा"]
        {
            assert_eq!(line("अफिसमा मिटिङ", reply), None, "{reply}");
        }
    }

    /// A title is a part of the sentence, often without the endings.
    #[test]
    fn the_same_words_are_written_the_same_way_elsewhere() {
        let text = "भोलि अफिसमा मिटिङको रिमाइन्डर राख";
        let (heard, reply) = sentence(text, "भोलि office मा meeting को reminder राख");
        let written = checked(text, &heard, &reply).unwrap();
        for (title, now) in [
            ("अफिसमा मिटिङ", "office मा meeting"),
            ("मिटिङ, अफिस", "meeting, office"),
            ("मिटिङलाई", "meeting लाई"),
            ("भोलिको काम", "भोलिको काम"),
            ("Office meeting", "Office meeting"),
        ] {
            assert_eq!(written.put_into(title), now);
        }
    }
}
