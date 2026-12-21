//! Checklist items across notes, and the `@date` that says when one is due.
//!
//! A task is an ordinary checklist line in an ordinary note; nothing is kept
//! apart from the note's own text. A due date is written in the line itself,
//! after an `@`: a Bikram Sambat date (`@Poush 8`, `@पुष ८`, `@Poush 8 2083`),
//! a day (`@today`, `@tomorrow`, `@friday`, `@भोलि`, `@शुक्रबार`), or a
//! numeric date (`@2083-09-08` in BS, `@2026-12-23` in AD; a year from 2050
//! on is read as BS).
//!
//! Words for a day mean nothing once the day has passed, so the editor turns
//! them into a BS date as they're typed (see [`canonical_due`]); a line that
//! still holds one is read against today.

use chrono::{Datelike, Days, NaiveDate, Weekday};

use super::parse::{plain_line, task_state};
use crate::NepaliDate;
use crate::calendar::bikram_sambat::{days_in_month, gregorian_date_from, nepali_date_from};
use crate::calendar::nepali_date::NepaliMonth;
use crate::focus::Language;
use crate::numerals::to_ascii_digits;

/// A checklist item in a note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    /// Its line in the note, from 0, as [`super::toggle_task`] counts them.
    pub line: usize,
    /// The item's words, plain, without its `@date`.
    pub text: String,
    pub done: bool,
    /// When it's due, if its line says.
    pub due: Option<NaiveDate>,
}

/// Every checklist item in `body`, in order. Lines inside a fenced code
/// block are not items. `today` is Nepal's date, for `@tomorrow` and kin.
pub fn tasks(body: &str, today: NaiveDate) -> Vec<Task> {
    let mut found = Vec::new();
    let mut in_code = false;
    for (index, line) in body.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_code = !in_code;
            continue;
        }
        if in_code {
            continue;
        }
        let Some(done) = task_state(trimmed) else {
            continue;
        };
        let due = due_in(trimmed, today);
        let words = due.as_ref().map_or_else(
            || trimmed.to_owned(),
            |found| format!("{}{}", &trimmed[..found.start], &trimmed[found.end..]),
        );
        found.push(Task {
            line: index,
            text: plain_line(&words),
            done,
            due: due.map(|found| found.date),
        });
    }
    found
}

/// An `@date` found in a line: where it is (bytes, the `@` included) and the
/// day it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DueMark {
    pub start: usize,
    pub end: usize,
    pub date: NaiveDate,
}

/// The first `@date` in `line` that names a day.
pub fn due_in(line: &str, today: NaiveDate) -> Option<DueMark> {
    let mut previous: Option<char> = None;
    for (at, c) in line.char_indices() {
        let starts_word = previous.is_none_or(char::is_whitespace);
        previous = Some(c);
        if c != '@' || !starts_word {
            continue;
        }
        let rest = &line[at + 1..];
        if let Some((length, date)) = date_at(rest, today) {
            return Some(DueMark {
                start: at,
                end: at + 1 + length,
                date,
            });
        }
    }
    None
}

/// The date written at the start of `text` (after an `@`), and how many
/// bytes it takes: the longest form that reads as one.
fn date_at(text: &str, today: NaiveDate) -> Option<(usize, NaiveDate)> {
    let words = words(text, 3);
    // A month and day, with or without a year.
    if let [(month, _), (day, day_end), rest @ ..] = words.as_slice()
        && let Some(month) = month_named(month)
        && let Some(day) = number(day)
    {
        if let [(year, year_end), ..] = rest
            && let Some(year) = number(year).and_then(|year| i32::try_from(year).ok())
            && year >= 2000
        {
            let date = bs(year, month, day)?;
            return Some((*year_end, date));
        }
        return Some((*day_end, nearest(month, day, today)?));
    }
    let (word, end) = words.first()?;
    let date = relative(word, today).or_else(|| numeric(word))?;
    Some((*end, date))
}

/// Up to `count` words from the start of `text`, each with the byte offset
/// where it ends. A word ends at a space or at punctuation after it.
fn words(text: &str, count: usize) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut start = 0;
    for _ in 0..count {
        let rest = &text[start..];
        let word_len = rest
            .char_indices()
            .find(|&(_, c)| c.is_whitespace() || matches!(c, ',' | '.' | ';' | ')' | '!' | '?'))
            .map_or(rest.len(), |(at, _)| at);
        if word_len == 0 {
            break;
        }
        let word = &rest[..word_len];
        // A date may end with a comma (`@Poush 8, 2083`), not a full stop
        // that ends the sentence.
        out.push((word.to_owned(), start + word_len));
        let after = &rest[word_len..];
        let gap = after
            .char_indices()
            .find(|&(_, c)| !(c == ',' || c == ' '))
            .map_or(after.len(), |(at, _)| at);
        // Only spaces (and one comma) between the words of one date.
        if gap == 0 || after[..gap].matches(',').count() > 1 {
            break;
        }
        start += word_len + gap;
    }
    out
}

/// A number written in either set of digits.
fn number(word: &str) -> Option<u32> {
    let ascii = to_ascii_digits(word);
    (!ascii.is_empty() && ascii.chars().all(|c| c.is_ascii_digit()))
        .then(|| ascii.parse().ok())
        .flatten()
}

/// A BS month by any of the ways it is spelled in English letters, or by its
/// Nepali name.
fn month_named(word: &str) -> Option<u32> {
    if let Some(month) = NepaliMonth::from_nepali_name(word) {
        return Some(month.number());
    }
    let number = match word.to_lowercase().as_str() {
        "baishakh" | "baisakh" | "baishak" | "vaisakh" | "बैसाख" => 1,
        "jestha" | "jeth" | "jesth" => 2,
        "asar" | "asadh" | "ashar" | "ashadh" => 3,
        "shrawan" | "saun" | "sawan" | "srawan" | "shravan" => 4,
        "bhadra" | "bhadau" | "bhadrapad" => 5,
        "ashwin" | "asoj" | "aswin" | "ashoj" => 6,
        "kartik" | "kattik" | "karthik" => 7,
        "mangsir" | "mangshir" | "marga" => 8,
        "poush" | "push" | "paush" | "pus" | "पौष" | "पुस" => 9,
        "magh" | "maagh" => 10,
        "falgun" | "phagun" | "fagun" | "phalgun" => 11,
        "chaitra" | "chait" | "चैत्र" => 12,
        _ => return None,
    };
    Some(number)
}

/// A BS date, if there is such a day.
fn bs(year: i32, month: u32, day: u32) -> Option<NaiveDate> {
    let days = u32::try_from(days_in_month(year, month)?).ok()?;
    if !(1..=days).contains(&day) {
        return None;
    }
    gregorian_date_from(NepaliDate::new(year, month, day)).ok()
}

/// `month`'s `day` in whichever BS year puts it nearest to `today`: written
/// in Poush, `@Magh 2` is next month and `@Mangsir 28` last month.
fn nearest(month: u32, day: u32, today: NaiveDate) -> Option<NaiveDate> {
    let year = nepali_date_from(today).ok()?.year;
    [year - 1, year, year + 1]
        .into_iter()
        .filter_map(|year| bs(year, month, day))
        .min_by_key(|date| (*date - today).num_days().abs())
}

/// `@today`, `@tomorrow`, a weekday (its next one, today included), in
/// English or Nepali.
fn relative(word: &str, today: NaiveDate) -> Option<NaiveDate> {
    let lower = word.to_lowercase();
    let offset = match lower.as_str() {
        "today" | "आज" => 0,
        "tomorrow" | "tmr" | "भोलि" | "भोली" => 1,
        "yesterday" | "हिजो" => return today.checked_sub_days(Days::new(1)),
        "पर्सि" | "पर्सी" => 2,
        _ => {
            let weekday = weekday_named(&lower)?;
            let ahead =
                (weekday.num_days_from_monday() + 7 - today.weekday().num_days_from_monday()) % 7;
            u64::from(ahead)
        }
    };
    today.checked_add_days(Days::new(offset))
}

fn weekday_named(word: &str) -> Option<Weekday> {
    Some(match word {
        "monday" | "mon" | "सोमबार" => Weekday::Mon,
        "tuesday" | "tue" | "tues" | "मंगलबार" | "मङ्गलबार" => {
            Weekday::Tue
        }
        "wednesday" | "wed" | "बुधबार" => Weekday::Wed,
        "thursday" | "thu" | "thurs" | "बिहीबार" | "बिहिबार" => {
            Weekday::Thu
        }
        "friday" | "fri" | "शुक्रबार" => Weekday::Fri,
        "saturday" | "sat" | "शनिबार" => Weekday::Sat,
        "sunday" | "sun" | "आइतबार" => Weekday::Sun,
        _ => return None,
    })
}

/// `2083-09-08` (BS) or `2026-12-23` (AD): a year from 2050 on is BS, since
/// no AD date a note is about is that far off.
fn numeric(word: &str) -> Option<NaiveDate> {
    let ascii = to_ascii_digits(word);
    let mut parts = ascii.split(['-', '/']);
    let year: i32 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    if year >= 2050 {
        bs(year, month, day)
    } else {
        NaiveDate::from_ymd_opt(year, month, day)
    }
}

/// What an `@word` just typed should become: a day's words (`today`,
/// `friday`, `भोलि`) turned into the BS date they mean now, in the app's
/// language (`Poush 8`, `पुष ८`). `None` for anything else, which is left
/// as typed.
pub fn canonical_due(word: &str, today: NaiveDate, language: Language) -> Option<String> {
    let date = relative(word.trim_start_matches('@'), today)?;
    due_words(date, language)
}

/// A due date as the note writes it: `Poush 8`, or `पुष ८`.
pub fn due_words(date: NaiveDate, language: Language) -> Option<String> {
    let bs = nepali_date_from(date).ok()?;
    Some(match language {
        Language::En => format!("{} {}", bs.english_month_name(), bs.day),
        Language::Ne => format!(
            "{} {}",
            bs.nepali_month_name(),
            crate::numerals::devanagari(i64::from(bs.day), None)
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-21, a Monday: Poush 6, 2083.
    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 21).unwrap()
    }

    fn due(line: &str) -> Option<NaiveDate> {
        due_in(line, today()).map(|found| found.date)
    }

    fn bs_of(date: NaiveDate) -> (i32, u32, u32) {
        let bs = nepali_date_from(date).unwrap();
        (bs.year, bs.month, bs.day)
    }

    #[test]
    fn today_is_poush_6() {
        assert_eq!(bs_of(today()), (2083, 9, 6));
    }

    #[test]
    fn reads_bs_dates_in_english_and_nepali() {
        assert_eq!(due("Pay rent @Poush 15").map(bs_of), Some((2083, 9, 15)));
        assert_eq!(due("Pay rent @push 15").map(bs_of), Some((2083, 9, 15)));
        assert_eq!(due("भाडा तिर्ने @पुष १५").map(bs_of), Some((2083, 9, 15)));
        assert_eq!(due("Renew @Magh 2, 2084").map(bs_of), Some((2084, 10, 2)));
        assert_eq!(due("Renew @2083-10-02").map(bs_of), Some((2083, 10, 2)));
        assert_eq!(
            due("Flight @2026-12-25"),
            NaiveDate::from_ymd_opt(2026, 12, 25)
        );
    }

    #[test]
    fn a_month_and_day_is_the_nearest_one() {
        // Written in Poush: Mangsir 28 was last month, Baishakh 1 is next
        // year's New Year.
        assert_eq!(due("@Mangsir 28").map(bs_of), Some((2083, 8, 28)));
        assert_eq!(due("@Baishakh 1").map(bs_of), Some((2084, 1, 1)));
    }

    #[test]
    fn reads_days_in_words() {
        assert_eq!(due("@today"), Some(today()));
        assert_eq!(due("call @Tomorrow"), today().succ_opt());
        assert_eq!(due("@भोलि"), today().succ_opt());
        assert_eq!(due("@friday"), NaiveDate::from_ymd_opt(2026, 12, 25));
        // Today's weekday is today.
        assert_eq!(due("@monday"), Some(today()));
    }

    #[test]
    fn ignores_what_is_not_a_date() {
        assert_eq!(due("email me@poush 15"), None);
        assert_eq!(due("@Poush"), None);
        assert_eq!(due("@Poush 40"), None);
        assert_eq!(due("@ramesh said"), None);
    }

    #[test]
    fn marks_the_whole_date() {
        let line = "Pay @Poush 15, 2083 now";
        let found = due_in(line, today()).unwrap();
        assert_eq!(&line[found.start..found.end], "@Poush 15, 2083");
        let line = "Pay @Poush 15. Then sleep";
        let found = due_in(line, today()).unwrap();
        assert_eq!(&line[found.start..found.end], "@Poush 15");
    }

    #[test]
    fn lists_tasks_with_their_dates() {
        let body = "Plan\n\n- [ ] Pay rent @Poush 15\n- [x] Book bus\nNot a task @today\n```\n- [ ] code\n```\n  - [ ] **Call** Ama @tomorrow\n";
        let found = tasks(body, today());
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].line, 2);
        assert_eq!(found[0].text, "Pay rent");
        assert_eq!(found[0].due.map(bs_of), Some((2083, 9, 15)));
        assert!(found[1].done);
        assert_eq!(found[1].due, None);
        assert_eq!(found[2].line, 8);
        assert_eq!(found[2].text, "Call Ama");
        assert_eq!(found[2].due, today().succ_opt());
    }

    #[test]
    fn turns_day_words_into_dates() {
        assert_eq!(
            canonical_due("@tomorrow", today(), Language::En).as_deref(),
            Some("Poush 7")
        );
        assert_eq!(
            canonical_due("friday", today(), Language::Ne).as_deref(),
            Some("पुष १०")
        );
        assert_eq!(canonical_due("Poush", today(), Language::En), None);
    }
}
