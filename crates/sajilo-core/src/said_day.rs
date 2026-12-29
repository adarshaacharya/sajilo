//! A day or a time as the assistant's model gives it, turned into a real one.
//!
//! The model never works out a date. It copies the user's words and adds what
//! they mean, `bholi = tomorrow` or `१० गते = BS day 10`, and everything after
//! that is arithmetic on Sajilo's own calendar, done here:
//!
//! | Meaning | The day |
//! |---|---|
//! | `today` `tomorrow` `yesterday` `+2d` `-3d` | counted from today |
//! | `sat` `next sat` `last sat` `+1w sat` | the coming one (today counts), the first after today, the last one gone, the one in that week |
//! | `+0w` `+1w` | a whole week, Sunday to Saturday |
//! | `in 1m` `in 1y` | the same day that many BS months or years on |
//! | `BS 09-12` `BS 2083-09-12` `BS day 10` | a date, with what wasn't said worked out |
//! | `BS 09` `BS 2084` `+1m BS` `-1y BS` | a whole month or year |
//! | `+1m BS day 5` `+0m BS end` | a day of such a month |
//! | `dashain` `tihar -3d` `dashain +1y` | a festival, from the calendar |
//!
//! `AD` in place of `BS` means the same in the Gregorian calendar.
//!
//! A model can write anything, so every value is checked against the request
//! it came from: words nobody said, or a number that differs from theirs, are
//! never quietly believed.

use chrono::{Datelike, Duration, NaiveDate};

use crate::calendar::bikram_sambat::{gregorian_date_from, nepali_date_from};
use crate::calendar::festivals::{FestivalStatus, find_festival};
use crate::calendar::nepali_date::NepaliDate;
use crate::numerals::to_ascii_digits;
use crate::plan_move::Length;
use crate::planner::PlanTime;
use crate::sound::sound_words;

/// Further than this in days, weeks, months or years is a misread number.
const FURTHEST: i32 = 5000;
const WEEKDAYS: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

/// The day or days a request named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadDay {
    pub first: NepaliDate,
    /// The same as `first`, but for a whole week, month or year.
    pub last: NepaliDate,
    /// Whether it can be believed as it stands. If not, the user should be
    /// made to look at it.
    pub sure: bool,
}

impl ReadDay {
    pub fn is_one(&self) -> bool {
        self.first == self.last
    }
}

/// What the day is wanted for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// To look at: "the 5th" is the nearest one.
    Look,
    /// To save something on: "the 5th" is the next one, and a day gone by or
    /// a whole week isn't sure.
    Save,
}

/// Reads `value`, as `the user's words = meaning`. `None` when there is no
/// such day, when it can't be read, or when the words aren't in `request`.
pub fn read_day(value: &str, request: &str, today: NepaliDate, wanted: Wanted) -> Option<ReadDay> {
    let (said, meaning) = split(value)?;
    let said_so = was_said(said, request)?;
    let now = gregorian_date_from(today).ok()?;
    let (first, last) = days(&Meaning::parse(meaning)?, now, wanted)?;
    let sure = said_so
        && number_fits(said, meaning)
        && (wanted == Wanted::Look || first == last && first >= now);
    Some(ReadDay {
        first: nepali_date_from(first).ok()?,
        last: nepali_date_from(last).ok()?,
        sure,
    })
}

/// The length of time a request to move a plan names, as "four days later" or
/// "चार दिन पछि", which can count from today or from the plan's own day.
/// `None` for a day with a name of its own: "tomorrow" and "पर्सि" count from
/// today and nothing else.
pub fn read_length(value: &str) -> Option<Length> {
    let (said, meaning) = split(value)?;
    let length = match Meaning::parse(meaning)? {
        Meaning::Days(days) => Length::Days(days),
        Meaning::Week { weeks, day: None } => Length::Days(weeks * 7),
        Meaning::MonthsOn(months) => return Some(Length::Months(months)),
        _ => return None,
    };
    let Length::Days(days) = length else {
        return Some(length);
    };
    (days != 0 && names_a_length(said, days.unsigned_abs())).then_some(length)
}

/// Whether the words count days or weeks: a unit with its number before it.
/// "The day after tomorrow" and "next week" have a unit and count nothing.
fn names_a_length(said: &str, days: u32) -> bool {
    let words: Vec<String> = said.split_whitespace().map(plain).collect();
    words.iter().enumerate().any(|(index, word)| {
        let unit = word.trim_start_matches(|c: char| c.is_ascii_digit());
        let counted = unit.len() < word.len() || index > 0;
        let starts = |units: &[&str]| units.iter().any(|name| unit.starts_with(name));
        counted
            && if days.is_multiple_of(7) && starts(&["hapta", "हप्ता", "week", "साता"])
            {
                days == 7 || unit != "week"
            } else {
                unit == "day" && days == 1 || starts(&["days", "din", "दिन"])
            }
    })
}

/// A time of day as a request gave it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadTime {
    /// `None` when only a part of the day was said.
    pub time: Option<PlanTime>,
    /// Days after the one named that the time falls on, for "in two hours"
    /// said late at night.
    pub days_on: u32,
    /// It counts from now, so it says which day too.
    pub from_now: bool,
    /// Whether it can be believed as it stands: morning or evening was said,
    /// and the hour is one the user named.
    pub sure: bool,
}

/// Reads a time: `16:00`, `4:00?` where morning or evening wasn't said,
/// `24:00`, `+2h`, `+30min`, or `morning`, `afternoon`, `evening`, `night`.
pub fn read_time(value: &str, request: &str, now: PlanTime) -> Option<ReadTime> {
    let value = value.trim();
    if ["morning", "afternoon", "evening", "night"].contains(&value) {
        return Some(ReadTime {
            time: None,
            days_on: 0,
            from_now: false,
            sure: false,
        });
    }
    if let Some(length) = value.strip_prefix('+') {
        let minutes = if let Some(hours) = length.strip_suffix('h') {
            number(hours)? * 60
        } else {
            number(length.strip_suffix("min")?)?
        };
        let total = (now.hour * 60 + now.minute).cast_signed() + minutes;
        return Some(ReadTime {
            time: Some(at_minute(total % 1440)),
            days_on: (total / 1440).cast_unsigned(),
            from_now: true,
            sure: true,
        });
    }
    let (clock, open) = value
        .strip_suffix('?')
        .map_or((value, false), |clock| (clock, true));
    let (hour, minute) = clock.split_once(':')?;
    if minute.len() != 2 {
        return None;
    }
    let (hour, minute) = (number(hour)?, number(minute)?);
    if minute > 59 || hour > 24 || hour == 24 && minute > 0 {
        return None;
    }
    // Said without morning or evening: the more usual one, to be checked.
    let shown = match (open, hour % 12) {
        (true, half @ 0..7) => half + 12,
        (true, half) => half,
        (false, _) => hour,
    };
    let told = numbers(request);
    // "Quarter to five" is 4:45, so the hour after it will do too.
    let named = told.is_empty()
        || [hour, hour + 1].iter().any(|hour| {
            told.iter()
                .any(|told| told % 12 == hour % 12 && *told <= 24)
        });
    Some(ReadTime {
        time: Some(at_minute((shown * 60 + minute) % 1440)),
        days_on: u32::from(shown == 24),
        from_now: false,
        // At one, two or three at night, which night isn't clear.
        sure: !open && named && !(1..=3).contains(&hour),
    })
}

fn at_minute(minutes: i32) -> PlanTime {
    let minutes = minutes.cast_unsigned();
    PlanTime {
        hour: minutes / 60,
        minute: minutes % 60,
    }
}

/// `bholi = tomorrow` → its two halves.
fn split(value: &str) -> Option<(&str, &str)> {
    let (said, meaning) = value.rsplit_once(" = ")?;
    let (said, meaning) = (said.trim(), meaning.trim());
    (!said.is_empty() && !meaning.is_empty()).then_some((said, meaning))
}

/// Whether the words are in the request: `Some(true)` as they stand,
/// `Some(false)` only by their sound, `None` not at all. A day said in two
/// places has both, joined with ` .. `.
fn was_said(said: &str, request: &str) -> Option<bool> {
    let flat = |text: &str| {
        text.split_whitespace()
            .map(plain)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let (whole, sounds) = (flat(request), sound_words(request));
    let mut exactly = true;
    for piece in said.split(" .. ") {
        let words = flat(piece);
        let starts_a_word = |at: usize| {
            whole[..at]
                .chars()
                .next_back()
                .is_none_or(|before| !is_letter(before))
        };
        if !words.is_empty() && whole.match_indices(&words).any(|(at, _)| starts_a_word(at)) {
            continue;
        }
        let heard = sound_words(piece);
        if heard.is_empty() || !sounds.windows(heard.len()).any(|some| some == heard) {
            return None;
        }
        exactly = false;
    }
    Some(exactly)
}

fn plain(text: &str) -> String {
    to_ascii_digits(text).to_lowercase()
}

/// A letter, a digit, or a sign written onto one in Devanagari.
fn is_letter(letter: char) -> bool {
    letter.is_alphanumeric() || ('\u{0900}'..='\u{0963}').contains(&letter)
}

/// Every number written in digits, in either script.
fn numbers(text: &str) -> Vec<i32> {
    plain(text)
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(number)
        .collect()
}

fn number(text: &str) -> Option<i32> {
    text.bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| text.parse().ok())
        .flatten()
        .filter(|number| *number <= FURTHEST)
}

/// "15 gate = BS day 16": the day of the month must be the one in the words,
/// where they have one in digits. A year in them is not a day.
fn number_fits(said: &str, meaning: &str) -> bool {
    let day = match Meaning::parse(meaning) {
        Some(
            Meaning::Date { day: Some(day), .. }
            | Meaning::Month {
                day: Some(MonthDay::Nth(day)),
                ..
            }
            | Meaning::DayOf { day, .. },
        ) => day.cast_signed(),
        Some(Meaning::Days(days)) => days.abs(),
        _ => return true,
    };
    let told: Vec<i32> = numbers(said).into_iter().filter(|n| *n < 100).collect();
    told.is_empty() || told.contains(&day)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Calendar {
    Nepali,
    Gregorian,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MonthDay {
    Nth(u32),
    First,
    Last,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Meaning<'a> {
    Days(i32),
    /// The coming one; `after` leaves out today.
    Coming {
        weekday: u32,
        after: bool,
    },
    /// The latest one gone.
    Gone {
        weekday: u32,
    },
    Week {
        weeks: i32,
        day: Option<u32>,
    },
    MonthsOn(i32),
    Month {
        calendar: Calendar,
        away: i32,
        day: Option<MonthDay>,
    },
    Year {
        calendar: Calendar,
        away: i32,
    },
    /// A day of the month said without one.
    DayOf {
        calendar: Calendar,
        day: u32,
    },
    Date {
        calendar: Calendar,
        year: Option<i32>,
        month: Option<u32>,
        day: Option<u32>,
    },
    Festival {
        name: &'a str,
        days: i32,
        years: i32,
    },
}

impl<'a> Meaning<'a> {
    fn parse(text: &'a str) -> Option<Self> {
        let words: Vec<&str> = text.split(' ').collect();
        let found = match words.as_slice() {
            ["today"] => Self::Days(0),
            ["tomorrow"] => Self::Days(1),
            ["yesterday"] => Self::Days(-1),
            [day] if weekday(day).is_some() => Self::Coming {
                weekday: weekday(day)?,
                after: false,
            },
            ["next", day] => Self::Coming {
                weekday: weekday(day)?,
                after: true,
            },
            ["last", day] => Self::Gone {
                weekday: weekday(day)?,
            },
            ["in", length] => match away(length, 'm') {
                Some(months) => Self::MonthsOn(months),
                None => Self::MonthsOn(away(length, 'y')? * 12),
            },
            [length] if signed(length, 'd').is_some() => Self::Days(signed(length, 'd')?),
            [length] if signed(length, 'w').is_some() => Self::Week {
                weeks: signed(length, 'w')?,
                day: None,
            },
            [length, day] if signed(length, 'w').is_some() => Self::Week {
                weeks: signed(length, 'w')?,
                day: Some(weekday(day)?),
            },
            [length, calendar, rest @ ..]
                if signed(length, 'm').is_some() && which(calendar).is_some() =>
            {
                Self::Month {
                    calendar: which(calendar)?,
                    away: signed(length, 'm')?,
                    day: match rest {
                        [] => None,
                        ["start"] => Some(MonthDay::First),
                        ["end"] => Some(MonthDay::Last),
                        ["day", day] => Some(MonthDay::Nth(number(day)?.cast_unsigned())),
                        _ => return None,
                    },
                }
            }
            [length, calendar] if signed(length, 'y').is_some() => Self::Year {
                calendar: which(calendar)?,
                away: signed(length, 'y')?,
            },
            [calendar, "day", day] => Self::DayOf {
                calendar: which(calendar)?,
                day: number(day)?.cast_unsigned(),
            },
            [calendar, date] if which(calendar).is_some() => {
                let parts: Vec<&str> = date.split('-').collect();
                let year = |text: &str| (text.len() == 4).then(|| number(text)).flatten();
                let two = |text: &str| {
                    (text.len() == 2)
                        .then(|| number(text))
                        .flatten()
                        .map(i32::cast_unsigned)
                };
                let (year, month, day) = match parts.as_slice() {
                    [y, m, d] => (Some(year(y)?), Some(two(m)?), Some(two(d)?)),
                    [first, second] if first.len() == 4 => {
                        (Some(year(first)?), Some(two(second)?), None)
                    }
                    [m, d] => (None, Some(two(m)?), Some(two(d)?)),
                    [y] if y.len() == 4 => (Some(year(y)?), None, None),
                    [m] => (None, Some(two(m)?), None),
                    _ => return None,
                };
                Self::Date {
                    calendar: which(calendar)?,
                    year,
                    month,
                    day,
                }
            }
            [.., last] => {
                let (days, years) = (signed(last, 'd'), signed(last, 'y'));
                let name = if days.or(years).is_some() {
                    text.strip_suffix(last)?.trim()
                } else {
                    text
                };
                if !name.chars().all(|c| c.is_alphabetic() || " '".contains(c)) || name.is_empty() {
                    return None;
                }
                Self::Festival {
                    name,
                    days: days.unwrap_or(0),
                    years: years.unwrap_or(0),
                }
            }
            [] => return None,
        };
        Some(found)
    }
}

fn weekday(text: &str) -> Option<u32> {
    let index = WEEKDAYS.iter().position(|day| *day == text)?;
    u32::try_from(index).ok()
}

fn which(text: &str) -> Option<Calendar> {
    match text {
        "BS" => Some(Calendar::Nepali),
        "AD" => Some(Calendar::Gregorian),
        _ => None,
    }
}

/// `2m` with the unit `m` → 2.
fn away(text: &str, unit: char) -> Option<i32> {
    number(text.strip_suffix(unit)?)
}

/// `+2d` or `-3d` with the unit `d`.
fn signed(text: &str, unit: char) -> Option<i32> {
    if let Some(ahead) = text.strip_prefix('+') {
        away(ahead, unit)
    } else {
        away(text.strip_prefix('-')?, unit).map(|back| -back)
    }
}

/// The first and last day it comes to. Everything is counted in Gregorian
/// days and turned into the calendar asked for only to find one.
fn days(meaning: &Meaning, today: NaiveDate, wanted: Wanted) -> Option<(NaiveDate, NaiveDate)> {
    let one = |day: Option<NaiveDate>| day.map(|day| (day, day));
    let on = |days: i32| today.checked_add_signed(Duration::days(days.into()));
    let now = today.weekday().num_days_from_sunday().cast_signed();
    let coming = |weekday: u32| (weekday.cast_signed() - now).rem_euclid(7);
    match *meaning {
        Meaning::Days(days) => one(on(days)),
        Meaning::Coming { weekday, after } => {
            let days = coming(weekday);
            one(on(if after && days == 0 { 7 } else { days }))
        }
        Meaning::Gone { weekday } => one(on(coming(weekday) - 7)),
        Meaning::Week { weeks, day } => {
            let sunday = weeks * 7 - now;
            match day {
                Some(day) => one(on(sunday + day.cast_signed())),
                None => Some((on(sunday)?, on(sunday + 6)?)),
            }
        }
        Meaning::MonthsOn(months) => one(months_on(today, months)),
        Meaning::Month {
            calendar,
            away,
            day,
        } => {
            let (year, month, _) = calendar.parts(today)?;
            let (year, month) = add_months(year, month, away);
            let (first, last) = calendar.month(year, month)?;
            match day {
                None => Some((first, last)),
                Some(MonthDay::First) => one(Some(first)),
                Some(MonthDay::Last) => one(Some(last)),
                Some(MonthDay::Nth(day)) => one(calendar.day(year, month, day)),
            }
        }
        Meaning::Year { calendar, away } => {
            let (year, _, _) = calendar.parts(today)?;
            calendar.year(year + away)
        }
        Meaning::DayOf { calendar, day } => {
            let (year, month, _) = calendar.parts(today)?;
            let months = [-1, 0, 1].map(|away| {
                let (year, month) = add_months(year, month, away);
                let (first, last) = calendar.month(year, month)?;
                Some((first, last, calendar.day(year, month, day)))
            });
            one(nearest(&months, today, wanted))
        }
        Meaning::Date {
            calendar,
            year,
            month,
            day,
        } => match (year, month, day) {
            (Some(year), Some(month), Some(day)) => one(calendar.day(year, month, day)),
            (Some(year), Some(month), None) => calendar.month(year, month),
            (Some(year), None, _) => calendar.year(year),
            (None, Some(month), Some(day)) => {
                let (this, _, _) = calendar.parts(today)?;
                let years = [this - 1, this, this + 1].map(|year| {
                    let (first, last) = calendar.month(year, month)?;
                    Some((first, last, calendar.day(year, month, day)))
                });
                one(nearest(&years, today, wanted))
            }
            (None, Some(month), None) => {
                let (this, _, _) = calendar.parts(today)?;
                let mut years = [this, this + 1, this - 1]
                    .into_iter()
                    .filter_map(|year| calendar.month(year, month));
                if wanted == Wanted::Save {
                    years.find(|(_, last)| *last >= today)
                } else {
                    years.min_by_key(|(first, last)| {
                        if (*first..=*last).contains(&today) {
                            0
                        } else {
                            (*first - today).num_days().abs()
                        }
                    })
                }
            }
            (None, None, _) => None,
        },
        Meaning::Festival { name, days, years } => one(festival(name, days, years, today)),
    }
}

/// A day said without its month or year comes round again and again. To save
/// something it is the next one that isn't over, to look at one the nearest.
/// A month without that day is not skipped: there is no such day.
fn nearest(
    found: &[Option<(NaiveDate, NaiveDate, Option<NaiveDate>)>],
    today: NaiveDate,
    wanted: Wanted,
) -> Option<NaiveDate> {
    let mut found = found.iter().flatten();
    match wanted {
        Wanted::Save => {
            found
                .find(|(_, last, day)| day.unwrap_or(*last) >= today)?
                .2
        }
        Wanted::Look => {
            found
                .min_by_key(|(first, _, day)| (day.unwrap_or(*first) - today).num_days().abs())?
                .2
        }
    }
}

/// The same day `months` BS months on, or the last one of a shorter month:
/// people in Nepal count months in Bikram Sambat.
pub(crate) fn months_on(from: NaiveDate, months: i32) -> Option<NaiveDate> {
    let (year, month, day) = Calendar::Nepali.parts(from)?;
    let (year, month) = add_months(year, month, months);
    Calendar::Nepali
        .day(year, month, day)
        .or_else(|| Some(Calendar::Nepali.month(year, month)?.1))
}

/// A festival's next day, or the day so many days off it that is still to
/// come. Its date comes from the calendar alone.
fn festival(name: &str, days: i32, years: i32, today: NaiveDate) -> Option<NaiveDate> {
    let from = if years == 0 {
        nepali_date_from(today.checked_sub_signed(Duration::days(days.into()))?).ok()?
    } else {
        NepaliDate::new(nepali_date_from(today).ok()?.year + years, 1, 1)
    };
    let found = find_festival(name, from);
    if found.status != FestivalStatus::Found {
        return None;
    }
    let date = found.date?.date;
    if years != 0 && date.year != from.year {
        return None;
    }
    gregorian_date_from(date)
        .ok()?
        .checked_add_signed(Duration::days(days.into()))
}

fn add_months(year: i32, month: u32, by: i32) -> (i32, u32) {
    let index = year * 12 + month.cast_signed() - 1 + by;
    (
        index.div_euclid(12),
        index.rem_euclid(12).cast_unsigned() + 1,
    )
}

/// The same questions for either calendar.
impl Calendar {
    fn day(self, year: i32, month: u32, day: u32) -> Option<NaiveDate> {
        match self {
            Self::Nepali => gregorian_date_from(NepaliDate::new(year, month, day)).ok(),
            Self::Gregorian => NaiveDate::from_ymd_opt(year, month, day),
        }
    }

    fn parts(self, day: NaiveDate) -> Option<(i32, u32, u32)> {
        match self {
            Self::Nepali => nepali_date_from(day)
                .ok()
                .map(|day| (day.year, day.month, day.day)),
            Self::Gregorian => Some((day.year(), day.month(), day.day())),
        }
    }

    fn month(self, year: i32, month: u32) -> Option<(NaiveDate, NaiveDate)> {
        let last = (28..=32).rev().find_map(|day| self.day(year, month, day))?;
        Some((self.day(year, month, 1)?, last))
    }

    fn year(self, year: i32) -> Option<(NaiveDate, NaiveDate)> {
        Some((self.month(year, 1)?.0, self.month(year, 12)?.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Tuesday: 2083 Poush 14 is 29 December 2026.
    const TODAY: NepaliDate = NepaliDate {
        year: 2083,
        month: 9,
        day: 14,
    };
    const NOW: PlanTime = PlanTime {
        hour: 11,
        minute: 45,
    };

    fn gregorian(meaning: &str, wanted: Wanted) -> Option<(String, String)> {
        let read = read_day(&format!("x = {meaning}"), "x", TODAY, wanted)?;
        let iso = |day| gregorian_date_from(day).unwrap().to_string();
        Some((iso(read.first), iso(read.last)))
    }

    fn saved_on(meaning: &str) -> String {
        let (first, last) = gregorian(meaning, Wanted::Save).unwrap_or_default();
        assert_eq!(first, last, "{meaning}");
        first
    }

    #[test]
    fn counts_from_today() {
        assert_eq!(
            gregorian_date_from(TODAY).unwrap().to_string(),
            "2026-12-29"
        );
        for (meaning, day) in [
            ("today", "2026-12-29"),
            ("tomorrow", "2026-12-30"),
            ("yesterday", "2026-12-28"),
            ("+2d", "2026-12-31"),
            ("-3d", "2026-12-26"),
            ("tue", "2026-12-29"),
            ("next tue", "2027-01-05"),
            ("next fri", "2027-01-01"),
            ("last tue", "2026-12-22"),
            ("+1w fri", "2027-01-08"),
            ("in 1m", "2027-01-28"),
        ] {
            assert_eq!(saved_on(meaning), day, "{meaning}");
        }
    }

    #[test]
    fn finds_a_date_in_either_calendar() {
        for (meaning, day) in [
            ("BS 2083-09-20", "2027-01-04"),
            ("BS 09-20", "2027-01-04"),
            ("BS day 20", "2027-01-04"),
            ("BS 2083-09-01", "2026-12-16"),
            ("AD 01-15", "2027-01-15"),
            ("AD 2027-03-14", "2027-03-14"),
            ("AD day 3", "2027-01-03"),
            ("+1m AD day 5", "2027-01-05"),
            ("+0m AD end", "2026-12-31"),
            ("+1m AD start", "2027-01-01"),
        ] {
            assert_eq!(saved_on(meaning), day, "{meaning}");
        }
    }

    #[test]
    fn a_day_without_its_month_is_the_next_to_save_and_the_nearest_to_look_at() {
        assert_eq!(saved_on("BS day 10"), "2027-01-24", "Magh 10");
        let (day, _) = gregorian("BS day 10", Wanted::Look).unwrap();
        assert_eq!(day, "2026-12-25", "Poush 10, four days ago");
        assert_eq!(saved_on("BS 08-20"), "2027-12-05");
        let (day, _) = gregorian("BS 08-20", Wanted::Look).unwrap();
        assert_eq!(day, "2026-12-06");
    }

    #[test]
    fn a_week_a_month_or_a_year_is_a_stretch_of_days() {
        for (meaning, first, last) in [
            ("+0w", "2026-12-27", "2027-01-02"),
            ("+1w", "2027-01-03", "2027-01-09"),
            ("AD 02", "2027-02-01", "2027-02-28"),
            ("+1m AD", "2027-01-01", "2027-01-31"),
            ("AD 2028", "2028-01-01", "2028-12-31"),
            ("-1y AD", "2025-01-01", "2025-12-31"),
        ] {
            assert_eq!(
                gregorian(meaning, Wanted::Look),
                Some((first.to_owned(), last.to_owned())),
                "{meaning}"
            );
        }
        let read = read_day("x = +1w", "x", TODAY, Wanted::Save).unwrap();
        assert!(!read.sure, "nobody can save something on a whole week");
        assert!(!read.is_one());
    }

    #[test]
    fn a_festival_comes_from_the_calendar() {
        let on = |meaning: &str| {
            gregorian(meaning, Wanted::Save)
                .map(|(day, _)| day)
                .and_then(|day| day.parse::<NaiveDate>().ok())
        };
        let sankranti = on("maghe sankranti").unwrap();
        assert_eq!(
            on("maghe sankranti -3d"),
            Some(sankranti - Duration::days(3))
        );
        assert_eq!(on("no such festival"), None);
    }

    #[test]
    fn what_does_not_exist_is_no_day() {
        for meaning in [
            "BS 2083-13-01",
            "BS 2083-09-33",
            "BS 13",
            "BS day 0",
            "AD 02-30",
            "BS 9999",
            "+99999999999d",
            "+5001d",
            "someday 5",
            "+d",
            "next",
            "next year",
            "BS",
            "in 2",
            "",
        ] {
            assert_eq!(gregorian(meaning, Wanted::Save), None, "{meaning}");
        }
        assert_eq!(read_day("tomorrow", "x", TODAY, Wanted::Save), None);
        assert_eq!(read_day(" = tomorrow", "x", TODAY, Wanted::Save), None);
    }

    #[test]
    fn words_nobody_said_are_not_believed() {
        let read = |value, request| read_day(value, request, TODAY, Wanted::Save);
        assert!(read("Bholi = tomorrow", "bholi bihana uthnu").unwrap().sure);
        assert!(read("भोलि = tomorrow", "भोलिको मिटिङ").unwrap().sure);
        assert_eq!(read("parsi = +2d", "bholi bihana uthnu"), None);
        assert_eq!(read("holi = holi", "bholi bihana uthnu"), None, "mid-word");
        assert!(
            read("१० गते .. माघ = BS 10-10", "माघ को मिटिङ 10 गते")
                .unwrap()
                .sure
        );
        assert!(
            !read("bholi = tomorrow", "भोलि बिहान").unwrap().sure,
            "the same sound in other letters is worth a look"
        );
    }

    #[test]
    fn a_number_that_differs_from_the_users_is_not_sure() {
        let sure = |value: &str| {
            let (said, _) = value.split_once(" = ").unwrap();
            read_day(value, said, TODAY, Wanted::Save).unwrap().sure
        };
        assert!(sure("१५ गते = BS day 15"));
        assert!(!sure("15 gate = BS day 16"));
        assert!(sure("2083 poush 20 = BS 2083-09-20"));
        assert!(!sure("3 din pachi = +4d"));
        assert!(!sure("hijo = yesterday"), "a plan for a day gone by");
    }

    #[test]
    fn a_length_is_told_from_a_day_with_a_name() {
        for (value, length) in [
            ("4 din pachi = +4d", Some(Length::Days(4))),
            ("चार दिन पछि = +4d", Some(Length::Days(4))),
            ("ek din pachi = +1d", Some(Length::Days(1))),
            ("2din agadi = -2d", Some(Length::Days(-2))),
            ("a day later = +1d", Some(Length::Days(1))),
            ("two weeks later = +2w", Some(Length::Days(14))),
            ("ek hapta = +1w", Some(Length::Days(7))),
            ("ek mahina pachi = in 1m", Some(Length::Months(1))),
            ("parsi = +2d", None),
            ("the day after tomorrow = +2d", None),
            ("bholi = tomorrow", None),
            ("sukrabar = fri", None),
        ] {
            assert_eq!(read_length(value), length, "{value}");
        }
    }

    #[test]
    fn a_time_says_how_sure_it_is() {
        let read = |value, request| read_time(value, request, NOW);
        let at = |hour, minute| Some(PlanTime { hour, minute });
        let five = read("17:00", "beluka 5 baje").unwrap();
        assert_eq!((five.time, five.sure), (at(17, 0), true));
        let open = read("5:00?", "5 baje").unwrap();
        assert_eq!((open.time, open.sure), (at(17, 0), false));
        assert_eq!(read("9:00?", "9 baje").unwrap().time, at(9, 0));
        assert_eq!(read("12:30?", "12:30").unwrap().time, at(12, 30));
        assert!(read("16:45", "paune 5 baje").unwrap().sure);
        assert!(!read("18:00", "beluka 5 baje").unwrap().sure);
        assert!(!read("02:00", "rati 2 baje").unwrap().sure, "which night");
        assert_eq!(read("morning", "bihana").unwrap().time, None);
        let midnight = read("24:00", "rati 12 baje").unwrap();
        assert_eq!((midnight.time, midnight.days_on), (at(0, 0), 1));
    }

    #[test]
    fn a_time_from_now_can_be_tomorrow() {
        let read = |value| read_time(value, "", NOW).unwrap();
        let soon = read("+2h");
        assert_eq!(
            (soon.time, soon.days_on),
            (
                Some(PlanTime {
                    hour: 13,
                    minute: 45
                }),
                0
            )
        );
        assert_eq!(read("+13h").days_on, 1);
        assert!(read("+30min").from_now);
    }

    #[test]
    fn what_is_no_time_is_none() {
        for value in [
            "25:00",
            "12:60",
            "24:30",
            "5",
            "5:0",
            "-1:00",
            "+h",
            "+2d",
            "noon",
            "",
            "?",
            "५:००",
        ] {
            assert_eq!(read_time(value, "5", NOW), None, "{value}");
        }
    }
}
