//! The lists the engine reads from `data/typing/`, indexed by sound once, on
//! the first word typed.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use super::sound::{Sounds, typed_skeletons};
use super::verbs;

/// Common words of written Nepali with how often each appears.
pub(super) const WRITTEN: &str = include_str!("../../../../../data/typing/nepali-words.tsv");
/// Everyday spoken words, which the written list is short of.
const EVERYDAY: &str = include_str!("../../../../../data/typing/everyday-words.txt");
const VERBS: &str = include_str!("../../../../../data/typing/verbs.txt");
/// Spellings that sound alone would read wrongly.
const CHAT: &str = include_str!("../../../../../data/typing/chat-spellings.tsv");
const ENGLISH: &str = include_str!("../../../../../data/typing/english-words.txt");
const ENGLISH_EXTRA: &str = include_str!("../../../../../data/typing/english-extra.txt");
/// Words of both languages, read as Nepali.
const BOTH: &str = include_str!("../../../../../data/typing/both-languages.txt");

/// How often an everyday word, and a made verb form, is taken to appear at
/// least, on the written list's scale.
const EVERYDAY_COUNT: u32 = 3_000;
const VERB_COUNT: u32 = 120;

/// How much being common counts against being an unnatural spelling.
const COMMON: f32 = 0.22;
/// A word further than this from what was typed is not offered.
const TOO_FAR: f32 = 2.6;
/// The most readings offered from the lists.
const MOST: usize = 6;

/// What attaches to the end of a Nepali word, longest first.
const ENDINGS: [(&str, &str); 26] = [
    ("harulai", "हरूलाई"),
    ("harubata", "हरूबाट"),
    ("harusanga", "हरूसँग"),
    ("haruko", "हरूको"),
    ("haruma", "हरूमा"),
    ("harule", "हरूले"),
    ("samma", "सम्म"),
    ("sanga", "सँग"),
    ("baata", "बाट"),
    ("bata", "बाट"),
    ("haroo", "हरू"),
    ("haru", "हरू"),
    ("laai", "लाई"),
    ("lai", "लाई"),
    ("maa", "मा"),
    ("nai", "नै"),
    ("chai", "चाहिँ"),
    ("jasto", "जस्तो"),
    ("wala", "वाला"),
    ("ko", "को"),
    ("ka", "का"),
    ("ki", "की"),
    ("le", "ले"),
    ("ma", "मा"),
    ("ta", "त"),
    ("ni", "नि"),
];

struct Entry {
    word: String,
    count: u32,
    sounds: Sounds,
}

pub struct Words {
    entries: Vec<Entry>,
    /// Skeleton → the entries that may be typed that way.
    by_skeleton: HashMap<String, Vec<u32>>,
    /// The listed words as written, without joiners.
    written: HashSet<String>,
    chat: HashMap<&'static str, Vec<&'static str>>,
    english: HashSet<&'static str>,
}

pub fn all() -> &'static Words {
    static WORDS: LazyLock<Words> = LazyLock::new(Words::load);
    &WORDS
}

/// A list's lines, without its comments.
fn lines(list: &'static str) -> impl Iterator<Item = &'static str> {
    list.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

impl Words {
    fn load() -> Self {
        // Keyed without joiners, so गर्यो and गर्‍यो are one word and the
        // properly joined spelling is the one shown.
        let mut counts: HashMap<String, (String, u32)> = HashMap::new();
        let mut add = |word: &str, count: u32| {
            let key = word.replace('\u{200d}', "");
            let entry = counts.entry(key).or_insert_with(|| (word.to_owned(), 0));
            entry.1 = entry.1.max(count);
            if word.contains('\u{200d}') {
                word.clone_into(&mut entry.0);
            }
        };
        for line in lines(WRITTEN) {
            if let Some((word, count)) = line.split_once('\t') {
                add(word, count.parse().unwrap_or(0));
            }
        }
        for word in lines(EVERYDAY).flat_map(str::split_whitespace) {
            add(word, EVERYDAY_COUNT);
        }
        let mut class = "";
        for line in lines(VERBS) {
            if let Some(name) = line
                .strip_prefix('[')
                .and_then(|rest| rest.strip_suffix(']'))
            {
                class = name;
                continue;
            }
            for form in line
                .split_whitespace()
                .flat_map(|stem| verbs::forms(stem, class))
            {
                add(&form, VERB_COUNT);
            }
        }

        let written = counts.keys().cloned().collect();
        let mut entries = Vec::with_capacity(counts.len());
        let mut by_skeleton: HashMap<String, Vec<u32>> = HashMap::new();
        for (word, count) in counts.into_values() {
            let Some(sounds) = Sounds::of(&word) else {
                continue;
            };
            let at = u32::try_from(entries.len()).unwrap_or(u32::MAX);
            for skeleton in sounds.skeletons() {
                by_skeleton.entry(skeleton).or_default().push(at);
            }
            entries.push(Entry {
                word,
                count,
                sounds,
            });
        }
        let chat = lines(CHAT)
            .filter_map(|line| line.split_once('\t'))
            .map(|(typed, words)| (typed, words.split('/').collect()))
            .collect();
        let mut english: HashSet<&str> = lines(ENGLISH)
            .chain(lines(ENGLISH_EXTRA).flat_map(str::split_whitespace))
            .collect();
        for word in lines(BOTH).flat_map(str::split_whitespace) {
            english.remove(word);
        }
        Self {
            entries,
            by_skeleton,
            written,
            chat,
            english,
        }
    }

    pub fn is_english(&self, typed: &str) -> bool {
        self.english.contains(typed)
    }

    /// Whether a word in Nepali letters is listed, with or without joiners.
    pub fn is_written(&self, word: &str) -> bool {
        self.written.contains(&word.replace('\u{200d}', ""))
    }

    /// The listed words `typed` may mean, likeliest first.
    pub fn find(&self, typed: &str) -> Vec<String> {
        let mut out: Vec<String> = self
            .chat
            .get(typed)
            .map(|words| words.iter().map(|word| (*word).to_owned()).collect())
            .unwrap_or_default();
        let whole = self.by_sound(typed);
        let certain = !out.is_empty() || whole.first().is_some_and(|(_, distance)| *distance < 1.0);
        out.extend(whole.into_iter().map(|(word, _)| word.to_owned()));
        if !certain {
            // `sathiko`: a known word with its ending typed on. Ahead of a
            // whole word that only loosely fits.
            if let Some(joined) = self.with_ending(typed) {
                out.insert(0, joined);
            }
        }
        out
    }

    fn by_sound(&self, typed: &str) -> Vec<(&str, f32)> {
        let mut found: Vec<u32> = typed_skeletons(typed)
            .iter()
            .filter_map(|skeleton| self.by_skeleton.get(skeleton))
            .flatten()
            .copied()
            .collect();
        found.sort_unstable();
        found.dedup();
        let mut ranked: Vec<(f32, f32, &Entry)> = found
            .iter()
            .filter_map(|at| self.entries.get(*at as usize))
            .filter_map(|entry| {
                let distance = entry.sounds.distance(typed)?;
                #[allow(clippy::cast_precision_loss)]
                let common = (entry.count.max(1) as f32).ln() * COMMON;
                (distance <= TOO_FAR).then_some((distance - common, distance, entry))
            })
            .collect();
        ranked.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.2.word.cmp(&b.2.word)));
        ranked.truncate(MOST);
        ranked
            .into_iter()
            .map(|(_, distance, entry)| (entry.word.as_str(), distance))
            .collect()
    }

    fn with_ending(&self, typed: &str) -> Option<String> {
        ENDINGS.iter().find_map(|(ending, nepali)| {
            let stem = typed.strip_suffix(ending).filter(|stem| stem.len() > 1)?;
            if let Some(word) = self.chat.get(stem).and_then(|words| words.first()) {
                return Some(format!("{word}{nepali}"));
            }
            let (word, distance) = *self.by_sound(stem).first()?;
            (distance < 1.0).then(|| format!("{word}{nepali}"))
        })
    }
}
