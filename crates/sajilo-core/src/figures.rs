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
    "एघार",
    "बाह्र",
    "तेह्र",
    "चौध",
    "पन्ध्र पन्द्र",
    "सोह्र",
    "सत्र",
    "अठार",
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
    "उनन्तीस उनान्तीस",
    "तीस",
    "एकतीस एकत्तीस",
    "बत्तीस",
    "तेत्तीस तेतीस",
    "चौँतीस",
    "पैँतीस",
    "छत्तीस",
    "सैँतीस",
    "अठतीस अड्तीस अडतीस",
    "उनन्चालीस उनान्चालीस उनचालीस",
    "चालीस",
    "एकचालीस",
    "बयालीस ब्यालीस",
    "त्रिचालीस त्रियालीस",
    "चवालीस चौवालीस",
    "पैँतालीस",
    "छयालीस छ्यालीस",
    "सतचालीस सत्चालीस",
    "अठचालीस अड्चालीस अडचालीस",
    "उनन्चास उनान्चास उनचास",
    "पचास",
    "एकाउन्न",
    "बाउन्न",
    "त्रिपन्न",
    "चउन्न चौवन्न चवन्न",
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
    "असी",
    "एकासी",
    "बयासी",
    "त्रियासी",
    "चौरासी",
    "पचासी",
    "छयासी",
    "सतासी",
    "अठासी",
    "उनान्नब्बे उनन्नब्बे",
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
const SCALES: [(&str, u64); 5] = [
    ("सय", 100),
    ("हजार", 1000),
    ("लाख", 100_000),
    ("करोड", 10_000_000),
    ("अर्ब", 1_000_000_000),
];
/// Before a number, these make it another one: "साढे पाँच हजार" is 5,500.
const PARTS: [&str; 5] = ["साढे", "सवा", "पौने", "डेढ", "अढाई"];
/// Seventeen, and a session of parliament. So it needs one of [`COUNTED`]
/// after it.
const SEVENTEEN: u64 = 17;
const COUNTED: [&str; 24] = [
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
    "तोला",
    "लिटर",
    "गिलास",
    "जना",
    "वटा",
    "ओटा",
    "पटक",
];
/// What is written onto a number.
const ENDINGS: [&str; 15] = [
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
    "वटा",
    "ओटा",
    "जना",
    "पटक",
];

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

/// The number words `words` starts with.
fn run<'a>(words: &[(usize, &'a str)]) -> Vec<Word<'a>> {
    let mut run = Vec::new();
    for (at, (_, word)) in words.iter().enumerate() {
        let Some(read) = read(word) else { break };
        // "छ सय" is six hundred. Anywhere else it is "is".
        let scale_after = || {
            let next = words.get(at + 1).and_then(|(_, next)| self::read(next));
            next.is_some_and(|next| matches!(next.said, Said::Scale(_)))
        };
        if read.said == Said::Upto99(6) && !read.done && !scale_after() {
            break;
        }
        // A comma or an ending is where a number is over.
        let over = !read.ending.is_empty() || word.ends_with(|c: char| c.is_ascii_punctuation());
        run.push(read);
        if over || word.ends_with('।') {
            break;
        }
    }
    run
}

/// What to write in figures: from which word of `run` to which, and the
/// number. Nothing where it could be more than one thing.
fn numbers(run: &[Word], part_before: bool, after: Option<&str>) -> Vec<(usize, usize, u64)> {
    let has_scale = run.iter().any(|word| matches!(word.said, Said::Scale(_)));
    if has_scale {
        // "दुई चार हजार" is some thousands, and no number.
        let number = one_number(run).filter(|_| !part_before);
        return number
            .map(|number| (0, run.len() - 1, number))
            .into_iter()
            .collect();
    }
    let single = |word: &Word| matches!(word.said, Said::Upto99(1..=9));
    // The figures of a telephone, one by one. See `numbers.rs` of the app.
    if run.len() > 2 && run.iter().any(single) {
        return Vec::new();
    }
    run.iter()
        .enumerate()
        .filter_map(|(at, word)| match word.said {
            Said::Upto99(SEVENTEEN) if !word.done => {
                let counted = |word: &str| COUNTED.iter().any(|unit| word.starts_with(unit));
                let last = at + 1 == run.len();
                let surely = counted(word.ending) && !word.ending.is_empty()
                    || last && word.ending.is_empty() && after.is_some_and(counted);
                surely.then_some((at, at, SEVENTEEN))
            }
            Said::Upto99(number @ 10..) if !word.done => Some((at, at, number)),
            _ => None,
        })
        .collect()
}

/// The one number that all of `run` is: "एक लाख बीस हजार पाँच सय".
fn one_number(run: &[Word]) -> Option<u64> {
    let mut all = 0;
    let mut last = u64::MAX;
    let mut counted = None;
    for (at, word) in run.iter().enumerate() {
        match word.said {
            Said::Upto99(_) if counted.is_some() => return None,
            Said::Upto99(number) => counted = Some(number),
            Said::Scale(scale) if scale < last => {
                // "हजार पाँच सय" is a thousand five hundred.
                let count = counted
                    .take()
                    .or_else(|| (at == 0 && run.len() > 1).then_some(1))?;
                all += count * scale;
                last = scale;
            }
            Said::Scale(_) => return None,
        }
    }
    Some(all + counted.unwrap_or_default())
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
            "मेरो नम्बर तीन दुई नौ छ",
            "नौ आठ चार एक बयालीस",
            "संसदको सत्र कहिले सुरु हुन्छ",
            "सत्रमा के भयो",
            "दुई चार हजार रुपैयाँ",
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
