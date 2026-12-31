//! Numbers said in Nepali words, written in figures: "सात बजेर एक्काइस
//! मिनेट" is "सात बजेर २१ मिनेट".
//!
//! A listening model writes numbers as they are said, and every number up to
//! a hundred is a word of its own. The assistant's model is small and mixes
//! them up: it took that one for a quarter to eight. Figures it copies.
//!
//! One to nine stay words where they stand alone. The model knows them, and
//! some are other words too: "छ" is mostly "is".
//!
//! The same goes for Nepali typed in English letters: "pachas dollar" is
//! "50 dollar". There more of the words are other words too, such as "sathi",
//! sixty and a friend, so those need something counted after them.

use std::collections::HashMap;
use std::sync::LazyLock;

use unicode_normalization::UnicodeNormalization;

use crate::numerals::{to_ascii_digits, to_devanagari_digits};
use crate::tools::typing::{is_english, listed};

/// From one on, each as people write it, the usual way first. Long and short
/// vowels and the marks of the nose make no difference; see [`plain`].
const WORDS: [&str; 99] = [
    "एक",
    "दुई",
    "तीन",
    "चार",
    "पाँच",
    "छ",
    "सात",
    "आठ",
    "नौ",
    "दस",
    "एघार एघाह्र",
    "बाह्र बाह्रा",
    "तेह्र",
    "चौध चौद",
    "पन्ध्र पन्द्र",
    "सोह्र",
    "सत्र",
    "अठार अठाह्र अठारह",
    "उन्नाइस उनाइस",
    "बीस",
    "एक्काइस एकाइस",
    "बाइस",
    "तेइस",
    "चौबीस",
    "पच्चीस पचीस",
    "छब्बीस",
    "सत्ताइस सताइस",
    "अट्ठाइस",
    "उनन्तीस उनान्तीस उनतीस",
    "तीस",
    "एकतीस एकत्तीस",
    "बत्तीस",
    "तेत्तीस तेतीस",
    "चौँतीस",
    "पैँतीस",
    "छत्तीस",
    "सैँतीस",
    "अठतीस अड्तीस अडतीस अठ्तीस",
    "उनन्चालीस उनान्चालीस उनचालीस",
    "चालीस",
    "एकचालीस एकतालीस",
    "बयालीस ब्यालीस",
    "त्रिचालीस त्रियालीस",
    "चवालीस चौवालीस",
    "पैँतालीस",
    "छयालीस छ्यालीस",
    "सतचालीस सत्चालीस सड्चालीस",
    "अठचालीस अड्चालीस अडचालीस अठ्चालीस",
    "उनन्चास उनान्चास उनचास उनपचास",
    "पचास",
    "एकाउन्न एकावन्न",
    "बाउन्न बावन्न",
    "त्रिपन्न तिरपन्न",
    "चउन्न चौवन्न चवन्न चौअन्न चौन्न",
    "पचपन्न",
    "छपन्न",
    "सन्ताउन्न सन्तावन्न",
    "अन्ठाउन्न अन्ठावन्न",
    "उनन्साठी उनान्साठी उनसाठी",
    "साठी",
    "एकसट्ठी",
    "बयसट्ठी बैसट्ठी बासट्ठी",
    "त्रिसट्ठी",
    "चौँसट्ठी",
    "पैँसट्ठी",
    "छयसट्ठी छैसट्ठी",
    "सतसट्ठी सड्सट्ठी सडसट्ठी",
    "अठसट्ठी अड्सट्ठी अडसट्ठी",
    "उनन्सत्तरी उनान्सत्तरी उनसत्तरी",
    "सत्तरी",
    "एकहत्तर",
    "बहत्तर",
    "त्रिहत्तर",
    "चौहत्तर",
    "पचहत्तर पचत्तर",
    "छयहत्तर छिहत्तर",
    "सतहत्तर",
    "अठहत्तर",
    "उनासी",
    "असी अस्सी",
    "एकासी",
    "बयासी",
    "त्रियासी",
    "चौरासी",
    "पचासी",
    "छयासी",
    "सतासी",
    "अठासी",
    "उनान्नब्बे उनन्नब्बे उनानब्बे",
    "नब्बे",
    "एकानब्बे एकान्नब्बे",
    "बयानब्बे",
    "त्रियानब्बे",
    "चौरानब्बे",
    "पन्चानब्बे पञ्चानब्बे",
    "छयानब्बे",
    "सन्तानब्बे सन्तान्नब्बे",
    "अन्ठानब्बे",
    "उनान्सय उनन्सय",
];
/// The same in English letters. From ten on, one way each is enough where the
/// others only sound alike; see [`plain_typed`]. The short ones sound like too
/// many other words, "sath" (with) and "atta" (flour), and are only what is
/// here. So is all else that is typed in English letters below: "sab" (all)
/// sounds like "sawa", "bata" (from) like "wata", "kharab" (bad) like "kharba".
const TYPED: [&str; 99] = [
    "ek",
    "dui duii duee",
    "tin teen tiin",
    "char chaar chhar",
    "panch paanch pach paach paanchh",
    "chha cha chhaa chaa xa",
    "sat saat",
    "ath aath aatha",
    "nau nou naau",
    "das dus dash",
    "eghara",
    "bara baara bahra barha",
    "tera tehra terha",
    "chaudha chauda",
    "pandhra",
    "sora sohra sorha",
    "satra",
    "athara atthara",
    "unnais unnis",
    "bis bees",
    "ekkais ekkis",
    "bais baais bayis",
    "teis tais",
    "chaubis",
    "pachis",
    "chhabbis",
    "sattais",
    "atthais",
    "unantis untis",
    "tis tees",
    "ektis",
    "battis",
    "tettis",
    "chautis chauntis",
    "paitis paintis",
    "chhattis",
    "saitis saintis",
    "athtis adtis",
    "unanchalis unchalis",
    "chalis",
    "ekchalis ektalis",
    "bayalis byalis",
    "trichalis triyalis",
    "chawalis",
    "paitalis paintalis",
    "chhayalis",
    "satchalis sadchalis",
    "athchalis adchalis",
    "unanchas unchas",
    "pachas",
    "ekaunna ekawanna",
    "baunna bawanna",
    "tripanna tirpanna",
    "chaunna chauwanna",
    "pachpanna",
    "chhapanna",
    "santaunna santawanna",
    "anthaunna anthawanna",
    "unansathi unsathi",
    "sathi saathi satthi",
    "eksatthi",
    "baisatthi bayasatthi basatthi",
    "trisatthi",
    "chausatthi chaunsatthi",
    "paisatthi painsatthi",
    "chhayasatthi chhaisatthi",
    "satsatthi sadsatthi",
    "athsatthi adsatthi",
    "unansattari unsattari",
    "sattari",
    "ekhattar",
    "bahattar",
    "trihattar",
    "chauhattar",
    "pachhattar pachahattar pachattar",
    "chhayahattar chhihattar",
    "satahattar",
    "athahattar",
    "unasi",
    "asi",
    "ekasi",
    "bayasi",
    "triyasi tirasi",
    "chaurasi",
    "pachasi",
    "chhayasi",
    "satasi",
    "athasi",
    "unannabbe unanabbe",
    "nabbe nabbey",
    "ekanabbe",
    "bayanabbe",
    "triyanabbe",
    "chauranabbe",
    "panchanabbe",
    "chhayanabbe",
    "santanabbe",
    "anthanabbe",
    "unansaya",
];
/// Those of [`TYPED`] that other Nepali words are typed like: a surname, a
/// district, "yours", "wide", "poison", "friend", "without".
const NOT_SURE: [u64; 18] = [
    10, 12, 13, 14, 16, 17, 18, 20, 30, 52, 54, 60, 62, 70, 74, 76, 80, 90,
];
const SCALES: [(&str, u64); 6] = [
    ("सय", 100),
    ("हजार", 1000),
    ("लाख", 100_000),
    ("करोड", 10_000_000),
    ("अर्ब", 1_000_000_000),
    ("खर्ब", 100_000_000_000),
];
const TYPED_SCALES: [(&str, u64); 6] = [
    ("saya say saye sae saay saaya", 100),
    ("hajar hazar hajaar hazaar hajjar", 1000),
    ("lakh laakh lakhh lac", 100_000),
    ("karod karor karaud caror crore", 10_000_000),
    ("arba arb", 1_000_000_000),
    ("kharba kharb", 100_000_000_000),
];
/// Before a number, these make it another one: "साढे पाँच हजार" is 5,500.
/// The model reads those right as they are said.
const PARTS: [&str; 5] = ["साढे", "सवा", "पौने", "डेढ", "अढाई"];
/// In English letters the model reads them right only now and then, so their
/// amounts are worked out here: what each is before "hajar", if it can stand
/// there, and what it adds to a number, in hundredths. Not for "paune", which
/// is also "who gets": "pension paune dui hajar jana".
const TYPED_PARTS: [(&str, Option<u64>, Option<u64>); 5] = [
    ("sadhe saadhe sade saade sadhey", None, Some(50)),
    ("sawa saawa sawaa", Some(125), Some(25)),
    ("paune pauney poune paaune", None, None),
    ("dedh dhed derh dedha", Some(150), None),
    ("adhai dhai adhaai dhaai arhai", Some(250), None),
];
/// What each of [`PARTS`], and of [`TYPED_PARTS`], is by itself and what it
/// adds to a number, in hundredths.
const WORTH: [(Option<i64>, i64); 5] = [
    (None, 50),
    (Some(125), 25),
    (Some(75), -25),
    (Some(150), 0),
    (Some(250), 0),
];
/// Seventeen, and a session of parliament. So it needs one of [`COUNTED`]
/// after it.
const SEVENTEEN: u64 = 17;
/// Six, and "is".
const SIX: u64 = 6;
const SIXTY: u64 = 60;
const HUNDRED: u64 = 100;
const THOUSAND: u64 = 1000;
const COUNTED: [&str; 27] = [
    "गते",
    "बजे",
    "मिनेट",
    "सेकेन्ड",
    "घण्टा",
    "घन्टा",
    "दिन",
    "हप्ता",
    "महिना",
    "वर्ष",
    "बर्ष",
    "साल",
    "रुपैयाँ",
    "रुपियाँ",
    "डलर",
    "प्रतिशत",
    "किलो",
    "किलोमिटर",
    "किलोग्राम",
    "मिटर",
    "तोला",
    "लिटर",
    "गिलास",
    "जना",
    "वटा",
    "ओटा",
    "पटक",
];
const TYPED_COUNTED: [&str; 51] = [
    "minet",
    "minat",
    "minute",
    "minutes",
    "min",
    "sekend",
    "second",
    "seconds",
    "ghanta",
    "ghantaa",
    "din",
    "hapta",
    "hafta",
    "mahina",
    "maina",
    "barsa",
    "barsha",
    "warsa",
    "sal",
    "saal",
    "pratishat",
    "pratisat",
    "percent",
    "kilo",
    "kilometer",
    "kilogram",
    "km",
    "kg",
    "gram",
    "meter",
    "miter",
    "tola",
    "aana",
    "ropani",
    "dhur",
    "kattha",
    "bigha",
    "liter",
    "litre",
    "litar",
    "gilas",
    "glass",
    "jana",
    "janaa",
    "wata",
    "wataa",
    "wota",
    "ota",
    "vata",
    "patak",
    "choti",
];
/// These make a small number surely one as well.
const TYPED_PRICES_AND_TIMES: [&str; 47] = [
    "baje", "bajey", "bajye", "baji", "gate", "gatey", "gatte", "rupaiya", "rupaiyaa", "rupiya",
    "rupaya", "rupya", "rupiyaa", "rupee", "rupees", "rs", "npr", "dollar", "dollars", "dolar",
    "doller", "dalar", "usd", "euro", "euros", "eur", "pound", "pounds", "gbp", "riyal", "riyals",
    "qar", "sar", "dirham", "dirhams", "aed", "dinar", "kwd", "ringgit", "myr", "yen", "jpy",
    "won", "krw", "yuan", "inr", "aud",
];
/// A figure before these belongs to the number in words before it: "पाँच सय
/// ५० रुपैयाँ", "दुई हजार ८३ साल". Before anything else it is another one.
const MEASURED: [&str; 11] = [
    "साल",
    "रुपैयाँ",
    "रुपियाँ",
    "डलर",
    "प्रतिशत",
    "किलो",
    "किलोमिटर",
    "किलोग्राम",
    "मिटर",
    "तोला",
    "लिटर",
];
const TYPED_MEASURED: [&str; 40] = [
    "sal",
    "saal",
    "rupaiya",
    "rupaiyaa",
    "rupiya",
    "rupaya",
    "rupya",
    "rupee",
    "rupees",
    "rs",
    "npr",
    "dollar",
    "dollars",
    "dolar",
    "doller",
    "dalar",
    "usd",
    "euro",
    "euros",
    "pound",
    "pounds",
    "riyal",
    "riyals",
    "dirham",
    "dirhams",
    "dinar",
    "ringgit",
    "yen",
    "won",
    "percent",
    "kilo",
    "kilogram",
    "kg",
    "gram",
    "kilometer",
    "km",
    "meter",
    "tola",
    "liter",
    "litre",
];
/// Less than one of something: "आधा तोला".
const HALVES: [&str; 3] = ["आधा", "चौथाइ", "पाउ"];
const TYPED_HALVES: [&str; 4] = ["adha", "aadha", "chauthai", "pau"];
/// Words for numbers in English. The model reads those itself.
const ENGLISH: [&str; 33] = [
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "seventy",
    "eighty",
    "ninety",
    "hundred",
    "thousand",
    "million",
    "billion",
    "half",
    "dozen",
];
/// What is written onto a number.
const ENDINGS: [&str; 17] = [
    "को",
    "का",
    "की",
    "मा",
    "ले",
    "लाई",
    "बाट",
    "देखि",
    "सम्म",
    "पछि",
    "अघि",
    "भन्दा",
    "तिर",
    "वटा",
    "ओटा",
    "जना",
    "पटक",
];
const TYPED_ENDINGS: [&str; 19] = [
    "ko", "ka", "ki", "ma", "le", "lai", "bata", "dekhi", "samma", "pachhi", "pachi", "aghi",
    "bhanda", "tira", "wata", "wota", "ota", "jana", "patak",
];

/// Those a listening model writes as words of their own, and which don't
/// follow "is": "दुई सय छ को".
const APART: [&str; 4] = ["को", "मा", "देखि", "सम्म"];

#[derive(Clone, Copy, PartialEq)]
enum Said {
    Upto99(u64),
    Scale(u64),
}

static SAID: LazyLock<HashMap<String, Said>> = LazyLock::new(|| {
    let words = WORDS.iter().zip(1..).flat_map(|(ways, number)| {
        ways.split(' ')
            .map(move |way| (plain(way), Said::Upto99(number)))
    });
    let scales = SCALES.map(|(word, scale)| (plain(word), Said::Scale(scale)));
    words.chain(scales).collect()
});

static SAID_TYPED: LazyLock<HashMap<String, Said>> = LazyLock::new(|| {
    let words = TYPED
        .iter()
        .zip(1..)
        .map(|(ways, n)| (*ways, Said::Upto99(n)));
    let scales = TYPED_SCALES.map(|(ways, scale)| (ways, Said::Scale(scale)));
    words
        .chain(scales)
        .flat_map(|(ways, said)| ways.split(' ').map(move |way| (way, said)))
        .map(|(way, said)| {
            (
                if by_sound(said) {
                    plain_typed(way)
                } else {
                    way.to_owned()
                },
                said,
            )
        })
        .collect()
});

/// Whether another way to type it counts too.
const fn by_sound(said: Said) -> bool {
    matches!(said, Said::Upto99(10..))
}

/// The same for every way a word is spelled that sounds the same.
fn plain(word: &str) -> String {
    // No number ends so, and "बिसं" is the era.
    if word.ends_with('ं') {
        return word.to_owned();
    }
    let mut plain: String = word
        .nfc()
        .filter(|c| !matches!(c, 'ँ' | 'ं' | '\u{200c}' | '\u{200d}'))
        .map(|c| match c {
            'ी' => 'ि',
            'ू' => 'ु',
            'ई' => 'इ',
            'ऊ' => 'उ',
            'श' => 'स',
            c => c,
        })
        .collect();
    for double in ["ट्ठ", "ठ्ठ"] {
        plain = plain.replace(double, "ठ");
    }
    plain
}

/// The same for every way a word is typed in English letters that sounds the
/// same: "pachis", "pachchis" and "pacchees". People agree least on "a" and
/// "h", so only those that tell two numbers apart are kept.
fn plain_typed(word: &str) -> String {
    let mut word = word.to_ascii_lowercase();
    for (from, to) in [
        ("aa", "a"),
        ("ee", "i"),
        ("oo", "u"),
        ("ou", "o"),
        ("au", "o"),
        ("w", "b"),
        ("v", "b"),
        ("z", "j"),
        ("chh", "C"),
        ("cch", "C"),
        ("ch", "C"),
        ("sh", "s"),
        // Seventy-seven is seventeen without it.
        ("hatht", "H"),
        ("hatt", "H"),
        ("hat", "H"),
        // Twenty-two is twenty without it.
        ("ayi", "Y"),
        ("ai", "Y"),
        ("iy", "y"),
    ] {
        word = word.replace(from, to);
    }
    let mut plain = String::with_capacity(word.len());
    for (at, letter) in word.char_indices() {
        // "asi" is not "si", nor "bhara" "bara".
        let kept = !matches!(letter, 'a' | 'h') || at == 0 || at == 1 && letter == 'h';
        if kept && !plain.ends_with(letter) {
            plain.push(letter);
        }
    }
    plain
}

/// Whether `word` is one of `words`, in either script.
fn is_one_of(word: &str, words: &[&str], typed: &[&str]) -> bool {
    if word.is_ascii() {
        return typed.iter().any(|typed| typed.eq_ignore_ascii_case(word));
    }
    let word = plain(word);
    words.iter().any(|one| plain(one) == word)
}

/// What is written onto a number, in the script of `word`.
fn endings(word: &str) -> &'static [&'static str] {
    if word.is_ascii() {
        &TYPED_ENDINGS
    } else {
        &ENDINGS
    }
}

/// Whether `word` is typed as it is in [`TYPED`].
fn as_listed(word: &str) -> bool {
    TYPED
        .iter()
        .any(|ways| ways.split(' ').any(|way| way == word))
}

/// The number, or the part of one, that `word` is in words.
fn said(word: &str) -> Option<Said> {
    if !word.is_ascii() {
        return SAID.get(&plain(word)).copied();
    }
    let word = word.to_ascii_lowercase();
    let exactly = SAID_TYPED.get(&word).filter(|said| !by_sound(**said));
    exactly.copied().or_else(|| {
        let said = SAID_TYPED.get(&plain_typed(&word)).copied()?;
        // "this" sounds like a number too, and so does "banna", to become.
        let other = || {
            let likeliest = || listed(&word).into_iter().next();
            is_english(&word) || likeliest().is_some_and(|word| self::said(&word) != Some(said))
        };
        (by_sound(said) && (as_listed(&word) || !other())).then_some(said)
    })
}

/// A word of the text that is a number, or a part of one.
struct Word<'a> {
    said: Said,
    /// It is in figures as it is.
    done: bool,
    /// It is typed in English letters.
    typed: bool,
    /// It is an English word too, as "say".
    english: bool,
    /// What is written onto it. Nothing of the same number comes after.
    ending: &'a str,
}

impl Word<'_> {
    fn is_small(&self) -> bool {
        matches!(self.said, Said::Upto99(1..=9))
    }

    fn is_scale(&self) -> bool {
        matches!(self.said, Said::Scale(_))
    }
}

fn read(word: &str) -> Option<Word<'_>> {
    let word = word.trim_end_matches(|c: char| !c.is_alphanumeric() && !is_mark(c));
    let whole = |word: &'_ str, ending| {
        let figures = figures(word);
        let said = figures.or_else(|| said(word))?;
        Some((said, figures.is_some(), ending))
    };
    let (said, done, ending) = whole(word, "").or_else(|| {
        let mut endings = endings(word).iter();
        endings.find_map(|ending| whole(word.strip_suffix(ending)?, ending))
    })?;
    let typed = !done && word.is_ascii();
    Some(Word {
        said,
        done,
        typed,
        english: typed && is_english(&word.to_ascii_lowercase()),
        ending,
    })
}

/// The signs that belong to a letter: "ा", "्".
fn is_mark(c: char) -> bool {
    ('\u{0900}'..='\u{0963}').contains(&c)
}

/// One or two figures, as in "५ हजार".
fn figures(word: &str) -> Option<Said> {
    let word = to_ascii_digits(word);
    let short = (1..=2).contains(&word.len()) && word.bytes().all(|b| b.is_ascii_digit());
    let number = word.parse().ok().filter(|number| *number > 0);
    number.filter(|_| short).map(Said::Upto99)
}

/// `text` with the numbers in it that are said in words in figures.
pub fn in_figures(text: &str) -> String {
    // Each word with where it is, so that all the rest stays as it was.
    let words: Vec<(usize, &str)> = text
        .split_whitespace()
        .flat_map(apart)
        .map(|word| (word.as_ptr() as usize - text.as_ptr() as usize, word))
        .collect();
    let mut new = String::with_capacity(text.len());
    let (mut kept, mut at) = (0, 0);
    // From where the first word starts to where the last one ends.
    let mut put = |start: usize, (last, word): (usize, &str), number: String, ending: &str| {
        let core = word.trim_end_matches(|c: char| !c.is_alphanumeric() && !is_mark(c));
        new.push_str(&text[kept..start]);
        new.push_str(&number);
        // Apart, as the model reads it best.
        if !ending.is_empty() {
            new.push(' ');
            new.push_str(ending);
        }
        new.push_str(&word[core.len()..]);
        kept = last + word.len();
    };
    while at < words.len() {
        if let Some((count, number, ending)) = with_a_part(&words[at..]) {
            put(
                words[at].0,
                words[at + count - 1],
                number.to_string(),
                ending,
            );
            at += count;
            continue;
        }
        let run = run(&words[at..]);
        if run.is_empty() {
            at += 1;
            continue;
        }
        let before = at.checked_sub(1).map(|at| words[at].1);
        let part_before = before.is_some_and(is_part);
        let after = words.get(at + run.len()).map(|(_, word)| *word);
        if run[0].is_scale() && run[0].typed && before.is_some_and(could_be_a_number) {
            // How many thousands is that? Not one.
            at += run.len();
            continue;
        }
        for (first, last, number) in numbers(&run, part_before, after) {
            let said = &run[first..=last];
            let typed = said.iter().any(|word| word.typed);
            if typed && said[0].done && said.iter().all(|word| word.done || word.is_scale()) {
                // "62 hajar" the model reads right as it is.
                continue;
            }
            let mut number = number.to_string();
            if !typed {
                number = to_devanagari_digits(&number);
            }
            put(
                words[at + first].0,
                words[at + last],
                number,
                run[last].ending,
            );
        }
        at += run.len();
    }
    new.push_str(&text[kept..]);
    new
}

/// Whether `word`, which was not read, may be a number all the same: one typed
/// in a way nobody thought of, or no word at all.
fn could_be_a_number(word: &str) -> bool {
    let ends = word.ends_with(|c: char| c.is_ascii_punctuation());
    let word = word.to_ascii_lowercase();
    if ends || !word.is_ascii() || is_part(&word) {
        return false;
    }
    if word.contains(|c: char| c.is_ascii_digit()) || SAID_TYPED.contains_key(&plain_typed(&word)) {
        return true;
    }
    let found = listed(&word);
    let likeliest = found.first();
    likeliest.map_or_else(|| !is_english(&word), |word| said(word).is_some())
}

fn is_oclock(word: &str) -> bool {
    word.is_ascii() && word.to_ascii_lowercase().starts_with("baj")
}

/// Whether `text` names `amount`, as far as can be told: in figures, or with
/// a number in words that [`in_figures`] leaves to the model.
///
/// The model never says that it couldn't read a number. It puts another one
/// there, and that looks like a fact next to an answer.
pub fn names(text: &str, amount: f64) -> bool {
    // "1,500", and the 15 of "15 hundred" and "1.5 lakh".
    let start = |number: &str| {
        let digits = number.replace('.', "");
        digits.trim_matches('0').to_owned()
    };
    let wanted = start(&amount.to_string());
    let plain_text = to_ascii_digits(text).replace(',', "");
    let in_figures = plain_text
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .any(|number| !number.is_empty() && start(number) == wanted);
    let words: Vec<(usize, &str)> = text
        .split_whitespace()
        .flat_map(apart)
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric() && !is_mark(c)))
        .enumerate()
        .collect();
    let mut at = 0;
    while at < words.len() {
        let word = words[at].1;
        let before = at.checked_sub(1).map(|at| words[at].1);
        if let Some((count, hundredths)) = part_of(&words[at..]) {
            // To the point: "साढे दुई" is 2.5 and not 250.
            #[allow(clippy::cast_precision_loss)]
            if hundredths.is_some_and(|number| (number as f64 / 100.0 - amount).abs() < 0.001) {
                return true;
            }
            at += count;
            continue;
        }
        let said = read(word).filter(|word| !word.done).is_some_and(|word| {
            // "5 lakh 50 hajar" says how many, "nabbbeyi hajar" may.
            let unknown = |before: &str| read(before).is_none() && could_be_a_number(before);
            !(word.typed && word.is_scale() && before.is_some_and(unknown))
        });
        let is_english_number = || {
            word.split('-')
                .any(|part| ENGLISH.contains(&part.to_ascii_lowercase().as_str()))
        };
        if said || is_one_of(word, &HALVES, &TYPED_HALVES) || is_english_number() {
            return true;
        }
        at += 1;
    }
    in_figures
}

/// What `words` starts with where that is one of [`PARTS`] in either script:
/// how many words it has, and the amount in hundredths if it can be told.
fn part_of(words: &[(usize, &str)]) -> Option<(usize, Option<i64>)> {
    let ((_, part), after) = words.split_first()?;
    let which = if part.is_ascii() {
        let part = part.to_ascii_lowercase();
        let mut ways = TYPED_PARTS.iter();
        ways.position(|(ways, ..)| ways.split(' ').any(|way| way == part))?
    } else {
        let part = plain(part);
        PARTS.iter().position(|way| plain(way) == part)?
    };
    let (alone, more) = WORTH[which];
    let run = run(after);
    let (number, used) = match run.first().map(|word| word.said) {
        Some(Said::Upto99(number)) => (i64::try_from(number * 100).ok().map(|n| n + more), 1),
        _ => (alone, 0),
    };
    let (scale, used) = match run.get(used).map(|word| word.said) {
        Some(Said::Scale(scale)) => (scale, used + 1),
        _ => (1, used),
    };
    let rest = match &run[used..] {
        [] => Some(0),
        rest => next_number(rest)
            .filter(|(count, number)| *count == rest.len() && *number < scale)
            .map(|(_, number)| number),
    };
    let amount = |number: i64| {
        let whole = number.checked_mul(i64::try_from(scale).ok()?)?;
        whole.checked_add(i64::try_from(rest? * 100).ok()?)
    };
    Some((1 + run.len(), number.and_then(amount)))
}

/// Whether `word` is something counted: "दिन", "दिनमा", but not "दिन्छ".
fn is_counted(word: &str) -> bool {
    let word = word.trim_end_matches(|c: char| !c.is_alphanumeric() && !is_mark(c));
    is_one_of(word, &COUNTED, &TYPED_COUNTED)
        || is_one_of(word, &[], &TYPED_PRICES_AND_TIMES)
        || endings(word)
            .iter()
            .filter_map(|ending| word.strip_suffix(ending))
            .any(|word| !word.is_empty() && is_counted(word))
}

/// Whether `word` is one of [`MEASURED`]: "डलर", "डलरको".
fn is_measured(word: &str) -> bool {
    let word = word.trim_end_matches(|c: char| !c.is_alphanumeric() && !is_mark(c));
    is_one_of(word, &MEASURED, &TYPED_MEASURED)
        || endings(word)
            .iter()
            .filter_map(|ending| word.strip_suffix(ending))
            .any(|word| is_one_of(word, &MEASURED, &TYPED_MEASURED))
}

/// "sadhe", or "साढे": see [`PARTS`].
fn is_part(word: &str) -> bool {
    typed_part(word).is_some() || !word.is_ascii() && is_one_of(word, &PARTS, &[])
}

fn typed_part(word: &str) -> Option<(Option<u64>, Option<u64>)> {
    let word = word.to_ascii_lowercase();
    TYPED_PARTS
        .iter()
        .find(|(ways, ..)| ways.split(' ').any(|way| way == word))
        .map(|(_, alone, more)| (*alone, *more))
}

/// The amount `words` starts with where it begins with a part typed in
/// English letters: "dhai hajar", "sadhe panch hajar", "dedh lakh bis hajar".
/// How many words it has, the number, and what is written onto it.
fn with_a_part<'a>(words: &[(usize, &'a str)]) -> Option<(usize, u64, &'a str)> {
    let ((_, part), after) = words.split_first()?;
    let (alone, more) = typed_part(part)?;
    let run = run(after);
    let (hundredths, scale, used) = match run.as_slice() {
        [first, ..] if let Said::Scale(scale) = first.said => (alone?, scale, 1),
        [first, second, ..] => match (first.said, second.said) {
            (Said::Upto99(number), Said::Scale(scale)) => (number * 100 + more?, scale, 2),
            _ => return None,
        },
        _ => return None,
    };
    let rest = match &run[used..] {
        [] => 0,
        rest => {
            next_number(rest)
                .filter(|(count, number)| *count == rest.len() && *number < scale)?
                .1
        }
    };
    let number = hundredths * (scale / HUNDRED) + rest;
    Some((1 + run.len(), number, run.last()?.ending))
}

/// "panchsaya" is two words, and so is every number typed like it.
fn apart(word: &str) -> impl Iterator<Item = &str> {
    let second = || {
        let letters = word.is_ascii() && !is_english(&word.to_ascii_lowercase());
        (2..word.len()).filter(|_| letters).find(|at| {
            let (first, second) = word.split_at(*at);
            // "chalakh" is a clever one.
            !first.eq_ignore_ascii_case("cha")
                && matches!(said(first), Some(Said::Upto99(_)))
                && read(second).is_some_and(|word| word.is_scale())
        })
    };
    let (first, second) = word.split_at(second().unwrap_or(word.len()));
    std::iter::once(first).chain((!second.is_empty()).then_some(second))
}

/// The number words `words` starts with.
fn run<'a>(words: &[(usize, &'a str)]) -> Vec<Word<'a>> {
    let mut run: Vec<Word> = Vec::new();
    for (at, (_, word)) in words.iter().enumerate() {
        let Some(read) = read(word) else { break };
        // A comma or an ending is where a number is over.
        let over = !read.ending.is_empty()
            || word.ends_with(|c: char| c.is_ascii_punctuation() || c == '।');
        if read.done && run.last().is_some_and(Word::is_scale) {
            // "panch hajar 4 jana lai": five thousand, to four people.
            let next = words.get(at + 1).map(|(_, next)| *next);
            let ending = |next: &str| {
                is_measured(next) || self::read(next).is_some_and(|next| next.is_scale())
            };
            if over || !next.is_some_and(ending) {
                break;
            }
        }
        if read.said == Said::Upto99(SIX) && !read.done {
            // "छ सय" is six hundred, and "नौ सय छ दिन" 906 days. Anywhere
            // else it is "is": "नौ सय छ".
            let next = words.get(at + 1).map(|(_, next)| *next);
            let scale = |word| self::read(word).is_some_and(|next| next.is_scale());
            let after_scale = run.last().is_some_and(Word::is_scale);
            let counts = !over
                && next.is_some_and(|next| is_counted(next) || APART.contains(&next))
                || !read.ending.is_empty();
            // Nor can anything be at "is o'clock". But "kati cha dollar" asks.
            let hour = run.is_empty() && read.typed && next.is_some_and(is_oclock);
            if !(next.is_some_and(scale) || after_scale && counts || hour) {
                break;
            }
        }
        run.push(read);
        if over {
            break;
        }
    }
    run
}

/// What to write in figures: from which word of `run` to which, and the
/// number. Nothing where it could be more than one thing.
fn numbers(run: &[Word], part_before: bool, after: Option<&str>) -> Vec<(usize, usize, u64)> {
    if part_before && run.len() == 1 && run[0].is_small() {
        // "sadhe sat baje" the model gets wrong, "साढे सात बजे" right.
        return match run[0].said {
            Said::Upto99(hour) if run[0].typed && after.is_some_and(is_oclock) => {
                vec![(0, 0, hour)]
            }
            _ => Vec::new(),
        };
    }
    if let [word] = run
        && let Some(number) = priced_or_timed(word, after)
    {
        return vec![(0, 0, number)];
    }
    if !run.iter().any(Word::is_scale) {
        // The figures of a telephone, one by one. See `numbers.rs` of the app.
        if run.len() > 2 && run.iter().any(Word::is_small) {
            return Vec::new();
        }
        return (0..run.len())
            .filter_map(|at| alone(run, at, after))
            .collect();
    }
    if part_before {
        return Vec::new();
    }
    // A day and its year stand side by side: "तीस दुई हजार बाह्र".
    let (mut found, mut at) = (Vec::new(), 0);
    while at < run.len() {
        let Some((words, number)) = next_number(&run[at..]) else {
            return Vec::new();
        };
        if words == 1 && !run[at].is_scale() {
            found.extend(alone(run, at, after));
        } else {
            found.push((at, at + words - 1, number));
        }
        at += words;
    }
    found
}

/// "sat baje" and "saya dollar". The model takes "sat" there for another
/// hour, though not "सात", and anywhere else these are too often other words.
fn priced_or_timed(word: &Word, after: Option<&str>) -> Option<u64> {
    let after = after.filter(|_| word.typed && word.ending.is_empty())?;
    let after = after.trim_end_matches(|c: char| !c.is_alphanumeric());
    let unit = |unit: &str| is_one_of(unit, &[], &TYPED_PRICES_AND_TIMES);
    let follows = after.is_ascii()
        && (unit(after)
            || TYPED_ENDINGS
                .iter()
                .any(|ending| after.strip_suffix(ending).is_some_and(unit)));
    match word.said {
        Said::Upto99(number @ 1..=9) if follows => Some(number),
        Said::Scale(scale) if follows && !word.english => Some(scale),
        _ => None,
    }
}

/// The number at `at`, which is one word, if it is to be in figures.
fn alone(run: &[Word], at: usize, after: Option<&str>) -> Option<(usize, usize, u64)> {
    let word = &run[at];
    let number = match word.said {
        Said::Upto99(number @ 10..) if !word.done => number,
        _ => return None,
    };
    let counts = || match word.ending {
        "" => at + 1 == run.len() && after.is_some_and(is_counted),
        ending => is_counted(ending),
    };
    // "sathi jana lagyo": a friend is leaving, or sixty people. "sathi aana
    // lagyo": one is coming, or sixty of the land measure.
    let leaves = |word: &str| {
        let word = word.to_ascii_lowercase();
        word.starts_with("jan") || word == "aana"
    };
    if word.typed && number == SIXTY && after.is_some_and(leaves) {
        return None;
    }
    let sure = if word.english {
        // "tees" and "dash".
        false
    } else if word.typed {
        !NOT_SURE.contains(&number)
    } else {
        number != SEVENTEEN
    };
    (sure || counts()).then_some((at, at, number))
}

/// How many words of `run` its first number has, and the number: all of "एक
/// लाख बीस हजार पाँच सय". Nothing if it is no number, or not surely one.
fn next_number(run: &[Word]) -> Option<(usize, u64)> {
    let scale_at = |at: usize| match run.get(at)?.said {
        Said::Scale(scale) => Some(scale),
        Said::Upto99(_) => None,
    };
    // What is counted already, and with which scale last. Then what came
    // since: "सय" may have a scale after it, as in "एक सय बीस करोड".
    let (mut all, mut last) = (0, u64::MAX);
    let (mut hundreds, mut upto_99) = (None, None);
    let mut at = 0;
    while at < run.len() {
        match run[at].said {
            Said::Upto99(number) => {
                if let Some(Said::Upto99(next)) = run.get(at + 1).map(|word| word.said) {
                    // "दुई चार हजार" is some thousands, and no number.
                    let last = if hundreds.is_some() { HUNDRED } else { last };
                    if number < next && scale_at(at + 2).is_some_and(|scale| scale < last) {
                        return None;
                    }
                }
                let next = scale_at(at + 1);
                let of_the_next = match hundreds {
                    Some(_) => next == Some(HUNDRED),
                    None => next.is_some_and(|scale| scale >= last),
                };
                if upto_99.is_some() || of_the_next {
                    break;
                }
                upto_99 = Some(number);
            }
            Said::Scale(scale) => {
                // "हजार पाँच सय" is a thousand five hundred.
                let one = (at == 0 && run.len() > 1).then_some(1);
                if scale == HUNDRED {
                    if hundreds.is_some() {
                        return None;
                    }
                    hundreds = Some(upto_99.take().or(one)? * HUNDRED);
                } else {
                    // Nobody says "पाँच सय दुई हजार" for 502,000.
                    if scale >= last || hundreds.is_some() && scale == THOUSAND {
                        return None;
                    }
                    let count = match (hundreds.take(), upto_99.take()) {
                        (None, None) => one?,
                        (hundreds, upto_99) => {
                            hundreds.unwrap_or_default() + upto_99.unwrap_or_default()
                        }
                    };
                    all += count * scale;
                    last = scale;
                }
            }
        }
        at += 1;
    }
    let rest = hundreds.unwrap_or_default() + upto_99.unwrap_or_default();
    Some((at, all + rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_said_in_words_are_written_in_figures() {
        for (said, written) in [
            ("फागुन एघार गते के वार हो", "फागुन ११ गते के वार हो"),
            ("सात बजेर एक्काइस मिनेटमा", "सात बजेर २१ मिनेटमा"),
            ("त्रिपन्न डलरको कति हुन्छ?", "५३ डलरको कति हुन्छ?"),
            ("भोलि सात तीसमा, मिटिङ", "भोलि सात ३० मा, मिटिङ"),
            ("एक सय", "१००"),
            ("छ सय पचास रुपैयाँ", "६५० रुपैयाँ"),
            ("पन्ध्र सय पचास", "१५५०"),
            ("उन्नाइस सय पचहत्तर साल", "१९७५ साल"),
            ("हजार पाँच सय तिरेँ", "१५०० तिरेँ"),
            ("एक लाख बीस हजार पाँच सय पाँच", "१२०५०५"),
            ("दुई हजार असी सालको पुस", "२०८० सालको पुस"),
            ("दुई हजार त्रियासीको  पुस", "२०८३ को  पुस"),
            ("दस बाह्र जना", "१० १२ जना"),
            ("साढे दस बजे", "साढे १० बजे"),
            ("५ हजार पाँच सय", "५५००"),
            ("छ हजार छ सय छ रुपैयाँ", "६६०६ रुपैयाँ"),
            ("दुई हजार छको", "२००६ को"),
            ("चालीस हजारभन्दा कम", "४०००० भन्दा कम"),
            ("सन् दुई हजार छ मा", "सन् २००६ मा"),
            ("दुई खर्ब पाँच अर्ब", "२०५०००००००००"),
            ("एक सय बीस करोड", "१२००००००००"),
            ("जेठ तीस दुई हजार बाह्र मा", "जेठ ३० २०१२ मा"),
            ("फागुन सात दुई हजार असी", "फागुन सात २०८०"),
            ("अठार सय दस उन्नाइस सय बीस", "१८१० १९२०"),
            ("उन्नाइस सय उनन्चास एक", "१९४९ एक"),
            ("पचासको, सत्र गते र सत्रवटा", "५० को, १७ गते र १७ वटा"),
        ] {
            assert_eq!(in_figures(said), written);
            assert_eq!(in_figures(written), written, "once is enough");
        }
    }

    #[test]
    fn what_is_no_number_or_not_surely_one_stays() {
        for text in [
            "",
            "aaja kati gate ho",
            "आज दुई गिलास पानी पिएँ",
            "पैसा कति छ",
            "सय सय गरेर",
            "मेरो नम्बर तीन दुई नौ छ",
            "नौ आठ चार एक बयालीस",
            "संसदको सत्र कहिले सुरु हुन्छ",
            "सत्रमा के भयो",
            "दुई चार हजार रुपैयाँ",
            "दस पन्ध्र हजार",
            "पाँच हजार दुई तीन सय",
            "सत्र दिन्छ",
            "साढे पाँच हजार",
            "डेढ सय",
            "सय रुपैयाँ",
            "हजार पटक भनेँ",
            "पन्ध्रौँ पटक",
            "साथी बाहिर शहर गयो",
            "मिति २०८३ को २५ गते",
            "बिसं २०८३",
            "25 gate 17 jana 7:30",
        ] {
            assert_eq!(in_figures(text), text);
        }
    }

    #[test]
    fn numbers_typed_in_english_letters_are_written_in_figures() {
        for (typed, written) in [
            (
                "pachas dollar ko nepali kati huncha",
                "50 dollar ko nepali kati huncha",
            ),
            ("pachis dollar kati ho", "25 dollar kati ho"),
            ("Pachhis riyal ko kati", "25 riyal ko kati"),
            ("bholi das baje meeting", "bholi 10 baje meeting"),
            ("sadhe das baje", "sadhe 10 baje"),
            ("chaitra bais gate", "chaitra 22 gate"),
            ("sathi din pachhi", "60 din pachhi"),
            ("das riyal, sat riyal", "10 riyal, 7 riyal"),
            ("pachas hajar rupaiya", "50000 rupaiya"),
            ("panch say rupaiya", "500 rupaiya"),
            ("ek lakh bis hajar panch saya", "120500"),
            ("5 hajar panch say", "5500"),
            ("dui hajar triyasi ko pus", "2083 ko pus"),
            ("pachasko note", "50 ko note"),
            ("bis jana, tis wata", "20 jana, 30 wata"),
            ("dhai hajar rupaiya ma vat", "2500 rupaiya ma vat"),
            ("dhai lakh rupaiya", "250000 rupaiya"),
            ("dhai saya dollar", "250 dollar"),
            ("adhai saya dollar", "250 dollar"),
            ("dedh say", "150"),
            ("sadhe panch hajar", "5500"),
            ("sadhe 5 hajarko", "5500 ko"),
            ("sawa lakh", "125000"),
            ("sab panch saya dollar kati ho", "sab 500 dollar kati ho"),
            ("sabha dui saya jana", "sabha 200 jana"),
            ("atta saya rupaiya", "atta 100 rupaiya"),
            ("sath hajar rupaiya", "sath 1000 rupaiya"),
            ("SADHE DUI HAJAR rupaiya", "2500 rupaiya"),
            ("dedh lakh bis hajar", "170000"),
            ("bees dollar", "20 dollar"),
            ("dash hajar rupaiya ma vat", "10000 rupaiya ma vat"),
            ("bees hajar, tees hajar", "20000, 30000"),
            ("nabbey hajar, nabbhey hajar", "90000, 90000"),
            ("atthara hajar", "18000"),
            ("mero hajar rupaiya", "mero 1000 rupaiya"),
            // Another number begins.
            ("panch hajar 4 jana lai dine", "5000 4 jana lai dine"),
            ("ek lakh 5 jana", "100000 5 jana"),
            ("dedh hajar 4 jana", "1500 4 jana"),
            ("दुई हजार ३ जना", "२००० ३ जना"),
            ("panch saya 50 rupaiya", "550 rupaiya"),
            ("ek lakh 20 hajar", "120000"),
            ("दुई हजार ८३ साल", "२०८३ साल"),
            ("panchsaya dollar", "500 dollar"),
            ("paanchsaya dollar", "500 dollar"),
            ("tinsaya, duisayako", "300, 200 ko"),
            ("panchhajar rupaiya", "5000 rupaiya"),
            ("sadhe sat baje bholi", "sadhe 7 baje bholi"),
            ("sadhe cha baje", "sadhe 6 baje"),
            ("paune ath baje bholi", "paune 8 baje bholi"),
            ("sat baje bholi meeting cha", "7 baje bholi meeting cha"),
            ("cha bajeko meeting", "6 bajeko meeting"),
            ("saya dollar kati ho", "100 dollar kati ho"),
            ("ek saya dollar", "100 dollar"),
            ("hajar rupaiya ko VAT", "1000 rupaiya ko VAT"),
        ] {
            assert_eq!(in_figures(typed), written);
            assert_eq!(in_figures(written), written, "once is enough");
        }
    }

    #[test]
    fn other_words_in_english_letters_stay() {
        for text in [
            "mero sathi aaudai cha",
            "sathi lai phone gara",
            "tera naam k ho",
            "bara district ko mausam",
            "this minute",
            "star jana",
            "Hari Das lai bhet",
            "suru din",
            "bhara din",
            "what do they say",
            "mero talab 62 hajar ho",
            "ek din dui jana",
            "dhai dollar",
            "dedh baje",
            "sadhe panch",
            "sabai hajar jana",
            "essay",
            // Each sounds like a number, a part or a unit.
            "This minute",
            "sab hajar jana",
            "sadhai bihana baje",
            "pension paune dui hajar jana",
            "ek kharab samachar",
            "ek arab desh",
            "no dollar",
            "sathi bata liye",
            "doctor banna hajar",
            "baar din",
            "chauhan jana",
            "chhoda din",
            "ekkasi din",
            "chalakh jana",
            "sathi jana lagyo",
            "sathi kam ma cha",
            "dhau hajar",
            "sathi aana lagyo",
            "white tees",
            // Some thousands, but how many?
            "nabbbeyi hajar rupaiya",
            "zxqv lakh pachas hajar",
            "150 hajar rupaiya",
            "ek jana sathi",
            "tin din pachhi",
            "how do you say dollar in Nepali",
            "saya jana",
            "number nau aath char ek bayalis",
            "aaja paisa kati cha",
            "asar 5 gate",
            "remind me to call the bank",
        ] {
            assert_eq!(in_figures(text), text);
        }
    }

    #[test]
    fn people_spell_the_numbers_differently() {
        for (ways, number) in [
            ("eghara egara egharha", 11),
            ("bara bahra barha baara", 12),
            ("tera tehra terha", 13),
            ("chaudha chauda choudha", 14),
            ("pandhra pandra pandhara", 15),
            ("sora sohra sorha", 16),
            ("athara athaara atharha", 18),
            ("unnais unnaais unais", 19),
            ("ekkais ekais ekkaais", 21),
            ("bais baais bayis", 22),
            ("chaubis chobis choubis chaubees", 24),
            ("pachis pachhis pachchis pacchis pachees", 25),
            ("chhabbis chabbis", 26),
            ("chalis chaalis chalees", 40),
            ("bayalis biyalis byalis", 42),
            ("pachas pachaas pachash", 50),
            ("sathi saathi satthi", 60),
            ("pachhattar pachahattar pachattar", 75),
            ("satahattar satahatar satahathtar", 77),
            ("athahattar athahatar", 78),
            ("asi assi", 80),
            ("nabbe nabe", 90),
        ] {
            for way in ways.split(' ') {
                assert_eq!(in_figures(&format!("{way} gate")), format!("{number} gate"));
            }
        }
    }

    #[test]
    fn every_typed_number_has_words_of_its_own() {
        let mut seen: HashMap<String, u64> = HashMap::new();
        for (ways, number) in TYPED.iter().zip(1_u64..) {
            for way in ways.split(' ') {
                let sound = number > 9;
                let key = if sound {
                    plain_typed(way)
                } else {
                    way.to_owned()
                };
                let other = seen.insert(key, number);
                assert!(other.is_none_or(|other| other == number), "{way}");
                if number > 9 {
                    let figures = format!("{number} gate");
                    assert_eq!(in_figures(&format!("{way} gate")), figures);
                }
            }
        }
    }

    #[test]
    fn an_amount_is_in_the_text_or_was_made_up() {
        for (text, amount) in [
            ("50 dollar ko kati", 50.0),
            ("५० डलरको कति", 50.0),
            ("1,500 ma VAT", 1500.0),
            ("15 hundred", 1500.0),
            ("1.5 lakh ko byaj", 150_000.0),
            ("62 hajar", 62_000.0),
            ("0.5 tola", 0.5),
            ("साढे पाँच हजार", 5500.0),
            ("sadhe panch hajar", 5500.0),
            ("ek tola sun", 1.0),
            ("aadha tola sun", 0.5),
            ("5 lakh 50 hajar rupaiya ma vat", 550_000.0),
            ("1 lakh 20 hajar", 120_000.0),
            ("1 crore 20 lakh", 12_000_000.0),
            ("2 hajar 5 saya dollar", 2500.0),
            ("150 hajar 5 saya", 150_500.0),
            ("५ लाख ५० हजारको VAT", 550_000.0),
            ("२ हजार ५ सय डलर", 2500.0),
            ("५ लाख पचास हजार", 550_000.0),
            ("sadhe tin ropani", 3.5),
            ("सवा तोला", 1.25),
            ("साढे पाँच हजार", 5500.0),
            ("साढे एघार प्रतिशत", 11.5),
            ("dhai tola sun", 2.5),
            ("साढे दुई तोला सुन", 2.5),
            ("पौने दुई सय डलर", 175.0),
            ("paune dui saya dollar", 175.0),
            ("paune tin lakh ma vat", 275_000.0),
            ("hajar ma vat", 1000.0),
            ("tin tola sun", 3.0),
            ("Fifty-five dollars in NPR", 55.0),
        ] {
            assert!(names(text, amount), "{text}");
        }
        for (text, amount) in [
            ("fiftee dollar ko kati", 55.0),
            ("dollar ko kati", 50.0),
            ("50 dollar ko kati", 55.0),
            ("साढे दुई तोला सुन", 250.0),
            ("सवा तोला", 125.0),
            ("साढे दुई डलर", 250.0),
            ("sadhe tin ropani", 350.0),
            ("paune dui saya dollar", 200.0),
            ("paune dui lakh ma vat", 250_000.0),
            ("paune char hajar ma vat", 2500.0),
            ("nabbbeyi hajar rupaiya ma vat", 1000.0),
        ] {
            assert!(!names(text, amount), "{text}");
        }
    }

    #[test]
    fn six_after_a_number_is_mostly_is() {
        for (said, written) in [
            ("मसँग पाँच सय छ", "मसँग ५०० छ"),
            ("पाँच सय छ पछि दिन्छु", "५०० छ पछि दिन्छु"),
            ("पाँच सय छ, दिन", "५०० छ, दिन"),
            ("पाँच सय छ दिन्छु", "५०० छ दिन्छु"),
        ] {
            assert_eq!(in_figures(said), written);
        }
    }

    #[test]
    fn every_number_has_words_of_its_own() {
        let ways: usize = WORDS.iter().map(|ways| ways.split(' ').count()).sum();
        assert_eq!(SAID.len(), ways + SCALES.len());
        for (ways, number) in WORDS.iter().zip(1_u64..).skip(9) {
            for way in ways.split(' ') {
                let figures = to_devanagari_digits(&format!("{number} गते"));
                assert_eq!(in_figures(&format!("{way} गते")), figures);
            }
        }
    }
}
