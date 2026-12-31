//! Numbers said in Nepali words, written in figures: "सात बजेर एक्काइस
//! मिनेट" is "सात बजेर २१ मिनेट".
//!
//! A listening model writes numbers as they are said, and every number up to
//! a hundred is a word of its own. The assistant's model is small and mixes
//! them up: it took that one for a quarter to eight. Figures it copies.
//!
//! One to nine stay words where they stand alone. The model knows them, and
//! some are other words too: "छ" is mostly "is".

use std::collections::HashMap;
use std::sync::LazyLock;

use unicode_normalization::UnicodeNormalization;

use crate::numerals::{to_ascii_digits, to_devanagari_digits};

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
const SCALES: [(&str, u64); 6] = [
    ("सय", 100),
    ("हजार", 1000),
    ("लाख", 100_000),
    ("करोड", 10_000_000),
    ("अर्ब", 1_000_000_000),
    ("खर्ब", 100_000_000_000),
];
/// Before a number, these make it another one: "साढे पाँच हजार" is 5,500.
/// The model reads those right as they are said.
const PARTS: [&str; 5] = ["साढे", "सवा", "पौने", "डेढ", "अढाई"];
/// Seventeen, and a session of parliament. So it needs one of [`COUNTED`]
/// after it.
const SEVENTEEN: u64 = 17;
/// Six, and "is".
const SIX: u64 = 6;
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

/// A word of the text that is a number, or a part of one.
struct Word<'a> {
    said: Said,
    /// It is in figures as it is.
    done: bool,
    /// What is written onto it. Nothing of the same number comes after.
    ending: &'a str,
}

impl Word<'_> {
    fn is_scale(&self) -> bool {
        matches!(self.said, Said::Scale(_))
    }
}

fn read(word: &str) -> Option<Word<'_>> {
    let word = word.trim_end_matches(|c: char| !c.is_alphanumeric() && !is_mark(c));
    let whole = |word: &'_ str, ending| {
        let figures = figures(word);
        let said = figures.or_else(|| SAID.get(&plain(word)).copied())?;
        Some((said, figures.is_some(), ending))
    };
    let (said, done, ending) = whole(word, "").or_else(|| {
        let mut endings = ENDINGS.iter();
        endings.find_map(|ending| whole(word.strip_suffix(ending)?, ending))
    })?;
    Some(Word { said, done, ending })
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
        .map(|word| (word.as_ptr() as usize - text.as_ptr() as usize, word))
        .collect();
    let mut new = String::with_capacity(text.len());
    let (mut kept, mut at) = (0, 0);
    while at < words.len() {
        let run = run(&words[at..]);
        if run.is_empty() {
            at += 1;
            continue;
        }
        let part_before = at > 0 && PARTS.contains(&words[at - 1].1);
        let after = words.get(at + run.len()).map(|(_, word)| *word);
        for (first, last, number) in numbers(&run, part_before, after) {
            let (start, end) = (words[at + first].0, words[at + last]);
            let word = end.1;
            let core = word.trim_end_matches(|c: char| !c.is_alphanumeric() && !is_mark(c));
            new.push_str(&text[kept..start]);
            new.push_str(&to_devanagari_digits(&number.to_string()));
            // Apart, as the model reads it best.
            if !run[last].ending.is_empty() {
                new.push(' ');
                new.push_str(run[last].ending);
            }
            new.push_str(&word[core.len()..]);
            kept = end.0 + word.len();
        }
        at += run.len();
    }
    new.push_str(&text[kept..]);
    new
}

/// Whether `word` is something counted: "दिन", "दिनमा", but not "दिन्छ".
fn is_counted(word: &str) -> bool {
    let word = word.trim_end_matches(|c: char| !c.is_alphanumeric() && !is_mark(c));
    COUNTED.iter().any(|unit| plain(unit) == plain(word))
        || ENDINGS
            .iter()
            .filter_map(|ending| word.strip_suffix(ending))
            .any(|word| !word.is_empty() && is_counted(word))
}

/// The number words `words` starts with.
fn run<'a>(words: &[(usize, &'a str)]) -> Vec<Word<'a>> {
    let mut run: Vec<Word> = Vec::new();
    for (at, (_, word)) in words.iter().enumerate() {
        let Some(read) = read(word) else { break };
        // A comma or an ending is where a number is over.
        let over = !read.ending.is_empty()
            || word.ends_with(|c: char| c.is_ascii_punctuation() || c == '।');
        if read.said == Said::Upto99(SIX) && !read.done {
            // "छ सय" is six hundred, and "नौ सय छ दिन" 906 days. Anywhere
            // else it is "is": "नौ सय छ".
            let next = words.get(at + 1).map(|(_, next)| *next);
            let scale = |word| self::read(word).is_some_and(|next| next.is_scale());
            let after_scale = run.last().is_some_and(Word::is_scale);
            let counts = !over
                && next.is_some_and(|next| is_counted(next) || APART.contains(&next))
                || !read.ending.is_empty();
            if !(next.is_some_and(scale) || after_scale && counts) {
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
    let single = |word: &Word| matches!(word.said, Said::Upto99(1..=9));
    if !run.iter().any(Word::is_scale) {
        // The figures of a telephone, one by one. See `numbers.rs` of the app.
        if run.len() > 2 && run.iter().any(single) {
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
    (number != SEVENTEEN || counts()).then_some((at, at, number))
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
