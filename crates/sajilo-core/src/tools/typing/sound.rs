//! How a Nepali word sounds to someone typing it in English letters.
//!
//! Two jobs. A **skeleton** is a word's consonants with the differences people
//! ignore folded away (`chh`/`ch`, `T`/`t`, `sh`/`s`, `b`/`v`), so a typed
//! word finds every listed word it could be. The **distance** then says how
//! naturally that typed word spells a listed one, so `khana` prefers खाना to
//! खान and `pani` reaches both पनि and पानी.

/// What a sound may be typed as, each with how unusual that is.
type Spellings = &'static [(&'static str, f32)];

const VIRAMA: char = '्';

/// One sound of a Nepali word.
#[derive(Debug, Clone, Copy)]
struct Sound {
    spellings: Spellings,
    /// The skeleton letter, for consonants.
    class: Option<u8>,
    /// ँ and ं, which people type as `n` or leave out.
    nasal: bool,
    /// A vowel follows, so an identical next consonant is a new syllable.
    voiced: bool,
}

fn consonant(c: char) -> Option<(u8, Spellings)> {
    Some(match c {
        'क' => (b'k', &[("k", 0.0), ("q", 0.5), ("c", 0.9), ("kh", 1.5)]),
        'ख' => (b'k', &[("kh", 0.0), ("k", 1.4)]),
        'ग' => (b'g', &[("g", 0.0), ("gh", 1.5)]),
        'घ' => (b'g', &[("gh", 0.0), ("g", 1.0)]),
        'ङ' => (b'n', &[("ng", 0.0), ("n", 0.4)]),
        'च' => (b'c', &[("ch", 0.0), ("c", 0.5), ("chh", 1.2)]),
        'छ' => (
            b'c',
            &[
                ("chh", 0.0),
                ("ch", 0.2),
                ("x", 0.1),
                ("6", 0.5),
                ("c", 0.8),
            ],
        ),
        'ज' => (b'j', &[("j", 0.0), ("z", 0.3), ("jh", 1.2)]),
        'झ' => (b'j', &[("jh", 0.0), ("j", 1.0), ("z", 1.0)]),
        'ञ' => (b'n', &[("ny", 0.0), ("n", 0.3)]),
        'ट' => (b't', &[("t", 0.2), ("tt", 0.4), ("th", 1.7)]),
        'ठ' => (b't', &[("th", 0.2), ("t", 0.9)]),
        'ड' => (b'd', &[("d", 0.2), ("dh", 1.5)]),
        'ढ' => (b'd', &[("dh", 0.2), ("d", 0.8)]),
        'ण' => (b'n', &[("n", 0.2)]),
        'त' => (b't', &[("t", 0.0), ("th", 1.5)]),
        'थ' => (b't', &[("th", 0.0), ("t", 1.4)]),
        'द' => (b'd', &[("d", 0.0), ("dh", 1.4)]),
        'ध' => (b'd', &[("dh", 0.0), ("d", 0.9)]),
        'न' => (b'n', &[("n", 0.0)]),
        'प' => (b'p', &[("p", 0.0), ("ph", 1.7)]),
        'फ' => (b'p', &[("ph", 0.0), ("f", 0.0), ("p", 1.5)]),
        'ब' => (b'b', &[("b", 0.0), ("v", 0.8), ("w", 0.8), ("bh", 1.5)]),
        'भ' => (b'b', &[("bh", 0.0), ("b", 1.0), ("v", 0.6)]),
        'म' => (b'm', &[("m", 0.0), ("n", 0.6)]),
        'र' => (b'r', &[("r", 0.0)]),
        'ल' => (b'l', &[("l", 0.0)]),
        'व' => (b'b', &[("v", 0.0), ("w", 0.0), ("b", 0.3), ("bh", 1.8)]),
        'श' => (b's', &[("sh", 0.0), ("s", 0.3)]),
        'ष' => (b's', &[("sh", 0.1), ("s", 0.4)]),
        'स' => (b's', &[("s", 0.0), ("sh", 0.9)]),
        'ह' => (b'h', &[("h", 0.0)]),
        _ => return None,
    })
}

const YA: Spellings = &[("y", 0.0), ("i", 0.3), ("e", 0.5), ("", 1.4)];
const GYA: Spellings = &[
    ("gy", 0.0),
    ("gny", 0.2),
    ("gn", 0.5),
    ("jny", 0.2),
    ("g", 1.4),
];

/// The vowel every consonant carries, by where it falls.
const INNER_A: Spellings = &[
    ("a", 0.0),
    ("", 0.4),
    ("o", 1.0),
    ("aa", 1.2),
    ("u", 1.5),
    ("e", 1.5),
];
/// Ending a word after one consonant: घर is `ghar`, seldom `ghara`.
const LAST_A: Spellings = &[("", 0.0), ("a", 0.7), ("aa", 2.0)];
/// Ending a word after joined consonants: गर्न is `garna`, बन्द also `band`.
const LAST_A_JOINED: Spellings = &[("a", 0.0), ("", 0.4), ("aa", 1.8), ("o", 1.2)];
const SILENT: Spellings = &[("", 0.0), ("a", 1.3)];

/// A vowel sign or letter; `None` for anything else.
fn vowel(c: char) -> Option<Spellings> {
    Some(match c {
        'अ' => &[("a", 0.0), ("aa", 1.0), ("u", 1.5)],
        'आ' | 'ा' => &[("aa", 0.0), ("a", 0.1), ("ah", 0.8)],
        'इ' | 'ि' => &[
            ("i", 0.0),
            ("ee", 0.8),
            ("yi", 0.6),
            ("y", 0.6),
            ("e", 1.0),
            ("", 2.0),
        ],
        'ई' | 'ी' => &[
            ("i", 0.1),
            ("ee", 0.0),
            ("ii", 0.0),
            ("y", 0.5),
            ("e", 1.0),
            ("ie", 0.8),
        ],
        'उ' | 'ु' => &[("u", 0.0), ("oo", 0.8), ("w", 0.8), ("o", 1.0), ("", 2.0)],
        'ऊ' | 'ू' => &[("u", 0.1), ("oo", 0.0), ("uu", 0.0), ("w", 0.8), ("o", 1.0)],
        'ए' | 'े' => &[
            ("e", 0.0),
            ("ye", 0.3),
            ("ey", 0.6),
            ("ay", 0.8),
            ("a", 1.6),
            ("i", 1.4),
        ],
        'ऐ' | 'ै' => &[
            ("ai", 0.0),
            ("ei", 0.4),
            ("ae", 0.5),
            ("ay", 0.4),
            ("e", 0.8),
            ("aai", 0.9),
        ],
        'ओ' | 'ो' => &[
            ("o", 0.0),
            ("oo", 0.9),
            ("au", 1.2),
            ("ow", 0.7),
            ("wo", 0.5),
        ],
        'औ' | 'ौ' => &[
            ("au", 0.0),
            ("ou", 0.1),
            ("aau", 0.4),
            ("ao", 0.5),
            ("aw", 0.6),
            ("o", 0.9),
        ],
        'ऋ' | 'ृ' => &[("ri", 0.0), ("ree", 0.4), ("ru", 0.8), ("r", 0.9)],
        _ => return None,
    })
}

/// A listed word, ready to be compared with typed ones.
#[derive(Debug)]
pub struct Sounds(Vec<Sound>);

impl Sounds {
    /// `None` when `word` has anything but Nepali letters.
    pub fn of(word: &str) -> Option<Self> {
        let chars: Vec<char> = word.chars().filter(|c| *c != '\u{200d}').collect();
        let mut sounds: Vec<Sound> = Vec::with_capacity(chars.len() * 2);
        let mut at = 0;
        let mut joined = false;
        let mark = |spellings, nasal| Sound {
            spellings,
            class: None,
            nasal,
            voiced: true,
        };
        while let Some(&c) = chars.get(at) {
            at += 1;
            match c {
                'ँ' => sounds.push(mark(&[("", 0.1), ("n", 0.1), ("m", 0.6)], true)),
                'ं' => sounds.push(mark(
                    &[("n", 0.0), ("m", 0.1), ("ng", 0.2), ("", 0.2)],
                    true,
                )),
                'ः' => sounds.push(mark(&[("", 0.1), ("h", 0.0)], false)),
                '़' => {}
                _ => {
                    if let Some(spellings) = vowel(c) {
                        // ृ is an r to the skeleton, however it is written.
                        let class = matches!(c, 'ऋ' | 'ृ').then_some(b'r');
                        sounds.push(Sound {
                            spellings,
                            class,
                            nasal: false,
                            voiced: true,
                        });
                        joined = false;
                        continue;
                    }
                    let gya = c == 'ज'
                        && chars.get(at) == Some(&VIRAMA)
                        && chars.get(at + 1) == Some(&'ञ');
                    let (class, spellings) = if gya {
                        at += 2;
                        (Some(b'g'), GYA)
                    } else if c == 'य' {
                        (None, YA)
                    } else {
                        let (class, spellings) = consonant(c)?;
                        (Some(class), spellings)
                    };
                    let next = chars.get(at).copied();
                    let silent = next == Some(VIRAMA);
                    sounds.push(Sound {
                        spellings,
                        class,
                        nasal: false,
                        voiced: !silent,
                    });
                    if silent {
                        at += 1;
                        if at == chars.len() {
                            sounds.push(mark(SILENT, false));
                        }
                        joined = true;
                        continue;
                    }
                    if !next.is_some_and(|n| matches!(n, 'ा'..='ौ')) {
                        let carried = match (next.is_none(), joined) {
                            (false, _) => INNER_A,
                            (true, true) => LAST_A_JOINED,
                            // A word of one letter (छ, र, म) needs its vowel.
                            (true, false) if sounds.len() == 1 => LAST_A_JOINED,
                            (true, false) => LAST_A,
                        };
                        sounds.push(mark(carried, false));
                    }
                    joined = false;
                }
            }
        }
        Some(Self(sounds))
    }

    /// Every skeleton the word may be typed under: with its nasals and
    /// without, and with रहे said as `ra` (गरिरहेको, `garirako`).
    pub fn skeletons(&self) -> Vec<String> {
        let mut out = vec![self.skeleton(true, true), self.skeleton(false, true)];
        if (1..self.0.len()).any(|at| self.is_raha(at)) {
            out.extend([self.skeleton(true, false), self.skeleton(false, false)]);
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    fn skeleton(&self, nasals: bool, raha: bool) -> String {
        let mut out = Skeleton::default();
        for (at, sound) in self.0.iter().enumerate() {
            if sound.nasal {
                if nasals {
                    out.push(b'n', false);
                }
            } else if let Some(class) = sound.class {
                if raha || !self.is_raha(at) {
                    out.push(class, sound.voiced);
                }
            } else {
                out.vowel();
            }
        }
        out.finish()
    }

    /// Whether the sound at `at` is the ह of रहे.
    fn is_raha(&self, at: usize) -> bool {
        at >= 2
            && self.0[at].class == Some(b'h')
            && self.0[at - 2].class == Some(b'r')
            && self
                .0
                .get(at + 1)
                .is_some_and(|next| next.spellings[0].0 == "e")
    }

    /// How far `typed` (small letters) is from a natural spelling of this
    /// word: 0 is exactly it. `None` when it cannot be read as this word.
    pub fn distance(&self, typed: &str) -> Option<f32> {
        const FAR: f32 = f32::INFINITY;
        let typed = typed.as_bytes();
        let width = typed.len() + 1;
        let mut row = vec![FAR; width];
        row[0] = 0.0;
        for (at, sound) in self.0.iter().enumerate() {
            let mut next = vec![FAR; width];
            for from in 0..width {
                let so_far = row[from];
                if so_far == FAR {
                    continue;
                }
                let mut reach = |to: usize, cost: f32| {
                    if cost < next[to] {
                        next[to] = cost;
                    }
                };
                for (spelling, cost) in sound.spellings {
                    let to = from + spelling.len();
                    if typed[from..].starts_with(spelling.as_bytes()) {
                        reach(to, so_far + cost);
                        // `ramrro`: a letter typed twice for one sound.
                        if sound.class.is_some() && to > from && typed.get(to) == typed.get(to - 1)
                        {
                            reach(to + 1, so_far + cost + 0.7);
                        }
                    }
                }
                // पक्का typed `paka`, अच्छा typed `acha`: one of a pair dropped.
                let twin = sound.class.is_some()
                    && !sound.voiced
                    && self
                        .0
                        .get(at + 1)
                        .is_some_and(|after| after.class == sound.class);
                if twin {
                    reach(from, so_far + 0.3);
                }
                // गरिरहेको typed `garirako`: the ह and its vowel run together.
                if self.is_raha(at) {
                    reach(from, so_far + 0.2);
                }
                if at > 0 && self.is_raha(at - 1) {
                    reach(from, so_far + 0.2);
                }
            }
            row = next;
        }
        let total = row[width - 1];
        (total < FAR).then_some(total)
    }
}

/// The skeletons a word typed in English letters (small letters only) may
/// have: `ng` is ङ or ङ्ग, and an `h` at the end may be only breath (`punah`).
pub fn typed_skeletons(typed: &str) -> Vec<String> {
    let mut out = vec![typed_skeleton(typed, false)];
    if typed.contains("ng") {
        out.push(typed_skeleton(typed, true));
    }
    if let Some(short) = typed.strip_suffix('h').filter(|short| short.ends_with('a')) {
        out.push(typed_skeleton(short, false));
    }
    out
}

fn typed_skeleton(typed: &str, ng_is_one: bool) -> String {
    let mut out = Skeleton::default();
    let bytes = typed.as_bytes();
    let mut at = 0;
    while let Some(&c) = bytes.get(at) {
        at += 1;
        let class = match c {
            b'a' | b'e' | b'i' | b'o' | b'u' | b'y' => {
                out.vowel();
                continue;
            }
            b'k' | b'q' => b'k',
            b'c' if bytes.get(at) != Some(&b'h') => b'c',
            b'c' | b'x' => b'c',
            b'j' | b'z' => b'j',
            b'p' | b'f' => b'p',
            b'b' | b'v' | b'w' => b'b',
            b'n' if ng_is_one && bytes.get(at) == Some(&b'g') => {
                at += 1;
                b'n'
            }
            other => other,
        };
        while c != b'h' && bytes.get(at) == Some(&b'h') {
            at += 1;
        }
        out.push(class, false);
    }
    out.finish()
}

/// Builds a skeleton. A consonant straight after its twin is dropped.
#[derive(Default)]
struct Skeleton {
    letters: Vec<u8>,
    open: bool,
    starts_with_vowel: bool,
}

impl Skeleton {
    fn push(&mut self, class: u8, voiced: bool) {
        if !self.open && self.letters.last() == Some(&class) {
            self.open = voiced;
            return;
        }
        self.letters.push(class);
        self.open = voiced;
    }

    fn vowel(&mut self) {
        self.starts_with_vowel |= self.letters.is_empty();
        self.open = true;
    }

    fn finish(self) -> String {
        let mut out = String::with_capacity(self.letters.len() + 1);
        // यहाँ and इहाँ, but not हाँ: a word opening on a vowel says so.
        if self.starts_with_vowel {
            out.push('-');
        }
        for (at, letter) in self.letters.iter().enumerate() {
            // मन + पर्छ is typed `manparcha`, सम्बन्ध `sanbandha`: whichever
            // nasal comes before a lip sound, it is one letter.
            let lips = matches!(self.letters.get(at + 1), Some(b'p' | b'b' | b'm'));
            let letter = if *letter == b'n' && lips {
                b'm'
            } else {
                *letter
            };
            out.push(char::from(letter));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn distance(typed: &str, word: &str) -> f32 {
        Sounds::of(word)
            .unwrap()
            .distance(typed)
            .unwrap_or(f32::INFINITY)
    }

    #[test]
    fn the_usual_spellings_share_a_skeleton() {
        for (word, typed) in [
            ("जान्छु", &["janchu", "jaanchhu", "janxu"][..]),
            ("तपाईं", &["tapai", "tapain", "tapaai"]),
            ("विकास", &["bikas", "vikaash", "wikas"]),
            ("गरिरहेको", &["garirako", "gariraheko"]),
            ("सम्बन्ध", &["sambandha", "sanbandh"]),
            ("ज्ञान", &["gyan", "gyaan"]),
            ("पक्का", &["pakka", "paka"]),
            ("यहाँ", &["yaha", "yahan"]),
            ("अङ्ग्रेजी", &["angreji", "angrezi"]),
            ("पुनः", &["punah", "puna"]),
        ] {
            let sounds = Sounds::of(word).unwrap();
            for typed in typed {
                let found = typed_skeletons(typed);
                assert!(
                    sounds.skeletons().iter().any(|s| found.contains(s)),
                    "{typed} {word}"
                );
                assert!(sounds.distance(typed).is_some(), "{typed} {word}");
            }
        }
    }

    #[test]
    fn the_natural_spelling_is_nearer() {
        assert!(distance("khana", "खाना") < distance("khana", "खान"));
        assert!(distance("ghar", "घर") < distance("ghar", "गर"));
        assert!(distance("kam", "काम") < distance("kam", "कामा"));
        assert_eq!(distance("ghar", "नेपाल"), f32::INFINITY);
    }
}
