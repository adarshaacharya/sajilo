//! From the actions the model named to something Sajilo can do.
//!
//! The model is never trusted with a fact. It gives the user's words, and the
//! day, the time and the page are worked out here. Whatever it left out,
//! made up or wrote wrongly ends in a question, in a line on the card marked
//! to be checked, or in the page where the user can do it, and never in a
//! guess that looks certain.

use std::time::{Duration, Instant};

use sajilo_api::assistant::{
    AssistantBill, AssistantDocument, AssistantLook, AssistantPlan, AssistantPlanPart,
    AssistantWeight,
};
use sajilo_api::bazar::{Fuel, Metal};
use sajilo_api::news::NewsSource;
use sajilo_api::rashifal::RashifalPeriod;
use sajilo_core::NepaliDate;
use sajilo_core::calendar::bikram_sambat::{gregorian_date_from, nepali_date_from};
use sajilo_core::config::Pack;
use sajilo_core::config::kalimati::KalimatiPack;
use sajilo_core::figures::{self, in_figures};
use sajilo_core::numerals::to_ascii_digits;
use sajilo_core::places;
use sajilo_core::plan_move::{MoveTo, Put, any_called};
use sajilo_core::planner::{PlanTime, Recurrence, Reminder};
use sajilo_core::said_day::{ReadTime, Wanted, read_day, read_length, read_time};
use sajilo_core::sound::sound_key;
use sajilo_core::tools::land::{self, LandUnit};
use sajilo_core::tools::typing::{self, Picks, Reading};
use sajilo_core::tools::units::{self, WeightUnit};
use sajilo_core::tools::{interest, vat};
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::asking::{ON_SAVED, Said, Shown};
use super::{changes, deeds};
use crate::assistant::meant::{Meant, Understood};
use crate::assistant::numbers;
use crate::assistant::steps::{Call, Part, Reading as Made, Step};
use crate::assistant::{Request, Result};

/// More answers than this at once is a model going round in circles.
const MOST_AT_ONCE: usize = 4;
/// How the model says a detail is the user's own list, not a name.
pub(super) const MINE: &str = "mine";
/// Instead of an amount nobody said.
const UNKNOWN: &str = "?";
/// Its word for a request that no action fits.
const NONE: &str = "none";
/// For one that fits two.
const UNCLEAR: &str = "unclear";
/// And for two in one, which it was once taught not to take on.
const SEVERAL: &str = "several";
/// A number with this many digits is a price or a phone number, and those are
/// looked up. Shorter ones are often said in words.
const LOOKED_UP: usize = 3;

/// So many sentences that sound like the request are tried.
const MOST_ALIKE: usize = 6;
/// Lower than this and it answers what wasn't asked. Measured with computer
/// voices: the wrong ones reached 0.58, the right ones 0.86.
const NEARLY_CERTAIN: f64 = 0.8;
/// On a slow computer it says sooner that it didn't understand.
const LOOKING_FOR: Duration = Duration::from_secs(2);

/// What `request` comes to, asking with `ask`.
///
/// Numbers said in words are given to the model in figures: it mixes up the
/// words. See [`in_figures`].
///
/// When the model wants to change a plan that isn't there, it is asked the
/// same thing once more without the actions that need one: most often it was
/// a new plan. It isn't told that the first answer failed, because a small
/// model then only repeats it.
///
/// When it makes nothing of a request in English letters, it is asked again
/// with the same words in Devanagari, which it reads better. What it makes of
/// those counts like a first answer: they are the user's own words, and a
/// change waits for a yes either way. Only a plan that isn't there is no
/// answer.
///
/// Words in Devanagari were most often spoken, and one of them may have been
/// heard wrong: "गति" for "गते". Then it is asked about sentences that sound
/// like this one, and the first that it is nearly certain of is taken. That
/// may only show something, as nobody said those words.
///
/// An amount it makes up is no amount: then the page opens where it is typed.
/// See [`figures::names`].
///
/// If all of it comes to nothing, it has to say what the words are closest to.
/// Where Sajilo can answer that, it does, and says that it is a guess; a page
/// is no guess worth making.
pub fn understood(
    request: &Request,
    mut ask: impl FnMut(&str, Shown) -> Result<Said>,
) -> Result<Made> {
    let made = |request: &Request, parts| Made {
        text: request.text.to_owned(),
        parts,
    };
    let text = in_figures(request.text);
    let request = &Request {
        text: &text,
        ..*request
    };
    let mut ask = |text: &str, shown| ask(text, shown).map(|said| only_named_amounts(said, text));
    let mut first = ask(request.text, Shown::All)?;
    // It was taught to turn down two things in one request, and still does now
    // and then. Made to name one, it begins, and the rest follows.
    if first.calls.is_empty() && first.word == SEVERAL {
        let begun = ask(request.text, Shown::AllAndOneIsRight)?;
        if !begun.calls.is_empty() {
            first = begun;
        }
    }
    if first.calls.is_empty() && first.word != SEVERAL {
        let turned = in_devanagari(request.text).map(|text| in_figures(&text));
        let request = Request {
            text: turned.as_deref().unwrap_or(request.text),
            ..*request
        };
        if turned.is_some() {
            let second = ask(request.text, Shown::All)?;
            let missing = second
                .calls
                .iter()
                .any(|call| missing_plan(call, &request).is_some());
            let parts = read(&second, &request);
            let makes_sense = |part: &Part| {
                matches!(
                    part.understood,
                    Understood::Act(_) | Understood::Together(_)
                )
            };
            if !missing && parts.iter().all(makes_sense) {
                return Ok(made(&request, parts));
            }
        } else if let Some(meant) = misheard(&request, &mut ask)? {
            // Nobody said those words, so nothing more is made of them.
            return Ok(Made::alone(request.text, meant));
        }
        // Not where it said that nothing here does that.
        if first.word != NONE {
            let closest = ask(request.text, Shown::AllAndOneIsRight)?;
            if let Some(Understood::Act(meant)) = only(read(&closest, &request))
                && meant.only_shows()
                && !matches!(meant, Meant::OpenScreen { .. })
            {
                return Ok(Made::alone(request.text, Understood::Perhaps(meant)));
            }
        }
    }
    if let [call] = first.calls.as_slice()
        && let Some(missing) = missing_plan(call, request)
    {
        let second = ask(request.text, Shown::NothingSaved)?;
        // Not shown, but a model can still write it.
        if let [call] = second.calls.as_slice()
            && !ON_SAVED.contains(&call.name.as_str())
            && let Some(meant) = meant(call, request)
        {
            let part = Part {
                calls: second.calls.clone(),
                understood: Understood::Instead { missing, meant },
            };
            return Ok(made(request, vec![part]));
        }
    }
    Ok(made(request, read(&first, request)))
}

/// `said` without the amounts that aren't in `text`, which it was asked. One
/// of something is what is meant where nobody says how many.
fn only_named_amounts(mut said: Said, text: &str) -> Said {
    for call in &mut said.calls {
        let details: &[&str] = match call.name.as_str() {
            "get_forex" | "add_vat" => &["amount"],
            "get_price" => &["quantity"],
            "convert_land" | "convert_weight" => &["value"],
            "calc_interest" => &["principal", "rate"],
            _ => &[],
        };
        for detail in details {
            let made_up = call
                .amount(detail)
                .is_some_and(|amount| amount != 1.0 && !figures::names(text, amount));
            if made_up {
                call.args.insert((*detail).to_owned(), UNKNOWN.into());
            }
        }
    }
    said
}

/// What is left of `request` after `done`, asking with `ask`.
///
/// A change may only bring along what was said or found. The model fills in a
/// price it was never told rather than none, and next to an answer that
/// looks like a fact.
pub fn what_is_left(
    request: &Request,
    done: &[Step],
    ask: impl FnOnce() -> Result<Said>,
) -> Result<Made> {
    let said = ask()?;
    let unclear = || Part::alone(Understood::Unclear);
    let parts = if !said.calls.is_empty() {
        let known = known(request, done);
        read(&said, request)
            .into_iter()
            .map(|mut part| {
                if counts_past_what_was_found(&part, done, request.today)
                    && let Understood::Act(Meant::SavePlan { check, .. }) = &mut part.understood
                    && !check.contains(&AssistantPlanPart::Day)
                {
                    check.insert(0, AssistantPlanPart::Day);
                }
                let made_up = !matches!(&part.understood, Understood::Act(meant) if meant.only_shows())
                    && part.calls.iter().any(|call| makes_up(call, &known));
                if made_up {
                    part.understood = Understood::Unclear;
                }
                part
            })
            .collect()
    } else if [NONE, UNCLEAR, SEVERAL].contains(&said.word.as_str()) {
        vec![unclear()]
    } else {
        Vec::new()
    };
    Ok(Made {
        text: request.text.to_owned(),
        parts,
    })
}

/// Whether a plan falls on a day the model counted out, though nobody said a
/// number and a day was found just now: "tirne din", the day to pay, read as
/// "tin din", three days.
fn counts_past_what_was_found(part: &Part, done: &[Step], today: NepaliDate) -> bool {
    let (Understood::Act(Meant::SavePlan { plan, .. }), [call]) =
        (&part.understood, part.calls.as_slice())
    else {
        return false;
    };
    let counted = call.text("date").is_some_and(|day| {
        let has_digits = |text: &str| to_ascii_digits(text).contains(|c: char| c.is_ascii_digit());
        day.split_once('=')
            .is_some_and(|(said, meaning)| !has_digits(said) && has_digits(meaning))
    });
    let written = |day: NepaliDate| format!("{}-{:02}-{:02}", day.year, day.month, day.day);
    let mut found = done
        .iter()
        .flat_map(|step| &step.results)
        .flat_map(|result| result.split(|c: char| !c.is_ascii_digit() && c != '-'))
        .filter(|word| is_full_date(word) && *word != written(today))
        .peekable();
    counted && found.peek().is_some() && !found.any(|day| day == written(plan.date))
}

/// Everything said and found so far, with its numbers written in one way.
fn known(request: &Request, done: &[Step]) -> String {
    let results = done.iter().flat_map(|step| &step.results);
    let all: Vec<&str> = std::iter::once(request.text)
        .chain(results.map(String::as_str))
        .collect();
    plain_numbers(&all.join("\n"))
}

fn plain_numbers(text: &str) -> String {
    to_ascii_digits(text).replace(',', "")
}

/// Whether `call` holds a number or a full date that isn't in `known`.
fn makes_up(call: &Call, known: &str) -> bool {
    let has = |number: &str| {
        known
            .split(|c: char| !c.is_ascii_digit())
            .any(|other| other == number)
    };
    call.args
        .iter()
        .filter_map(|(name, _)| Some((name, plain_numbers(&call.text(name)?))))
        .any(|(name, value)| {
            if name == "time" {
                return false;
            }
            if name.ends_with("date") {
                return value
                    .split_whitespace()
                    .any(|word| is_full_date(word) && !known.contains(word));
            }
            value
                .split(|c: char| !c.is_ascii_digit())
                .any(|number| number.len() >= LOOKED_UP && !has(number))
        })
}

/// `2083-09-20`
fn is_full_date(word: &str) -> bool {
    let parts: Vec<&str> = word.split('-').collect();
    matches!(parts.as_slice(), [year, _, _] if year.len() == 4)
        && parts
            .iter()
            .all(|part| part.chars().all(|c| c.is_ascii_digit()))
}

/// The one thing `parts` come to, if it is one.
fn only(mut parts: Vec<Part>) -> Option<Understood> {
    (parts.len() == 1).then(|| parts.remove(0).understood)
}

/// What the request would be with one of its words heard a little differently.
fn misheard(
    request: &Request,
    ask: &mut impl FnMut(&str, Shown) -> Result<Said>,
) -> Result<Option<Understood>> {
    let since = Instant::now();
    for text in typing::sounding_like(request.text, MOST_ALIKE) {
        if since.elapsed() > LOOKING_FOR {
            break;
        }
        let said = ask(&text, Shown::AllAndHowSure)?;
        if said.sure.is_none_or(|sure| sure < NEARLY_CERTAIN) {
            continue;
        }
        let request = Request {
            text: &text,
            ..*request
        };
        match only(read(&said, &request)) {
            // Another page in place of the window is too much for a guess.
            Some(Understood::Act(meant @ Meant::OpenScreen { .. })) => {
                return Ok(Some(Understood::Perhaps(meant)));
            }
            Some(Understood::Act(meant)) if meant.only_shows() => {
                return Ok(Some(Understood::Act(meant)));
            }
            _ => {}
        }
    }
    Ok(None)
}

/// `text` with every word in Devanagari, as Sajilo's typing writes it. `None`
/// when that changes nothing.
fn in_devanagari(text: &str) -> Option<String> {
    let every_word = Reading {
        keep_english: false,
        finished: true,
    };
    let turned = typing::read(text, "", every_word, &Picks::default());
    (turned != text).then_some(turned)
}

/// `name` with the word before it in `text`. `None` when `text` doesn't have it
/// so, or starts with it. An ending may be written onto it: "अस्पतालको".
fn with_the_word_before(text: &str, name: &str) -> Option<String> {
    let said: Vec<&str> = text.split_whitespace().collect();
    let words: Vec<String> = name.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return None;
    }
    let at = said.windows(words.len()).position(|some| {
        some.iter()
            .zip(&words)
            .all(|(said, word)| said.to_lowercase().starts_with(word))
    })?;
    Some(format!("{} {name}", said[at.checked_sub(1)?]))
}

/// The plan `call` would change, if there is none by that name.
fn missing_plan(call: &Call, request: &Request) -> Option<String> {
    let about_a_plan = match call.name.as_str() {
        "change_plan" => true,
        // Without a kind it may be a note or a price alert.
        "remove_item" => call.is("kind", "plan"),
        _ => false,
    };
    let title = call.text("title").filter(|_| about_a_plan)?;
    any_called(request.plans, &title)
        .is_empty()
        .then_some(title)
}

/// What the reply comes to, one thing after the other in the order named.
fn read(said: &Said, request: &Request) -> Vec<Part> {
    let mut calls: Vec<&Call> = Vec::new();
    for call in &said.calls {
        if !calls.contains(&call) {
            calls.push(call);
        }
    }
    if calls.is_empty() {
        return vec![Part::alone(match said.word.as_str() {
            SEVERAL => Understood::Several,
            NONE => Understood::Beyond,
            _ => Understood::Unclear,
        })];
    }
    if calls.len() > MOST_AT_ONCE {
        return vec![Part::alone(Understood::Several)];
    }
    // Several of one kind, "the time in Qatar and Japan", are answered
    // together. Changes never are: each has a card of its own.
    if let [first, rest @ ..] = calls.as_slice()
        && !rest.is_empty()
        && rest.iter().all(|call| call.name == first.name)
        && let Some(all) = calls
            .iter()
            .map(|call| meant(call, request).filter(Meant::only_shows))
            .collect()
    {
        return vec![Part {
            calls: calls.into_iter().cloned().collect(),
            understood: Understood::Together(all),
        }];
    }
    calls
        .into_iter()
        .map(|call| Part {
            calls: vec![call.clone()],
            understood: if call.name == "help" {
                Understood::Help
            } else {
                meant(call, request).map_or(Understood::Beyond, Understood::Act)
            },
        })
        .collect()
}

impl Call {
    /// A detail as text, trimmed; `None` when it is missing, empty, or
    /// something no detail is.
    pub(super) fn text(&self, name: &str) -> Option<String> {
        let text = match self.args.get(name)? {
            Value::String(text) => text.trim().to_owned(),
            Value::Number(number) => number.to_string(),
            _ => return None,
        };
        (!text.is_empty()).then_some(text)
    }

    pub(super) fn is(&self, name: &str, value: &str) -> bool {
        self.text(name).is_some_and(|text| text == value)
    }

    /// So much of something: more than nothing, with or without a decimal.
    pub(super) fn amount(&self, name: &str) -> Option<f64> {
        let text = to_ascii_digits(&self.text(name)?).replace(',', "");
        text.parse()
            .ok()
            .filter(|amount: &f64| amount.is_finite() && (0.000_1..1e12).contains(amount))
    }

    /// One of the words an enum of ours is written with.
    pub(super) fn one_of<T: DeserializeOwned>(&self, name: &str) -> Option<T> {
        serde_json::from_value(Value::String(self.text(name)?.to_lowercase())).ok()
    }

    /// One written in digits, in either script.
    fn number(&self, name: &str) -> Option<u32> {
        to_ascii_digits(&self.text(name)?).parse().ok()
    }
}

/// What one action comes to here. An answer or a card where there is one;
/// otherwise the page where it is done by hand. `None` when it isn't an
/// action Sajilo knows, or can't be made out.
fn meant(call: &Call, request: &Request) -> Option<Meant> {
    if let Some(look) = answer(call, request) {
        return Some(Meant::Shows(look));
    }
    if let Some(meant) = deeds::meant(call, request.text) {
        return Some(meant);
    }
    let mine = |detail: &str| call.is(detail, MINE);
    let page = match call.name.as_str() {
        "world_time" if !mine("city") => {
            return Some(Meant::WorldTime {
                place: call.text("city")?,
            });
        }
        "world_time" => "/tools?tab=clock",
        "festival_date" => {
            return Some(Meant::Festival {
                name: call.text("name")?,
            });
        }
        "day_info" | "convert_date" => return day(call, request),
        "add_plan" => return save_plan(call, request),
        "change_plan" => return Some(change_plan(call, request)),
        "remove_item" => match call.text("kind").as_deref() {
            None | Some("plan") => {
                return on_a_plan(call, request, |title, on| Meant::RemovePlan { title, on });
            }
            Some("note" | "trash") => "/notes",
            Some("bill") => "/bills",
            Some(_) => "/settings/notifications",
        },
        "mark_done" => return mark_done(call, request),
        "log_water" => return log_water(call),
        "add_note" => {
            return Some(Meant::AddNote {
                text: call.text("text")?,
                to: call.text("to"),
            });
        }
        "save_number" => return save_number(call, request),
        "my_plans" if call.text("date").is_some() => return day_page(call, request),
        "my_plans" | "next_holiday" => "/events",
        "get_bill" => match call.text("service")?.as_str() {
            "electricity" => return bill(AssistantBill::Electricity),
            "internet" => return bill(AssistantBill::Internet),
            _ => "/bills",
        },
        // The only action that is about a page and not what is on it.
        "open_screen" => {
            return open_screen(call, request).map(|meant| match meant {
                Meant::OpenScreen { route, .. } => Meant::OpenScreen { route, asked: true },
                other => other,
            });
        }
        "get_price" => price_page(&call.text("item")?),
        "set_price_alert" => match call.text("item").as_deref() {
            Some("gold" | "silver") => METALS,
            _ => SHARES,
        },
        "get_forex" => FOREX,
        "share_price" | "nepse_index" | "get_dividend" => SHARES,
        "my_shares" | "record_trade" => MY_SHARES,
        "fund_nav" => FUNDS,
        "list_ipos" => IPOS,
        "ipo_result" => IPO_RESULTS,
        "get_weather" => "/weather",
        "get_rashifal" => "/rashifal",
        "radio_volume" => "/radio",
        "latest_news" | "search_news" => "/news",
        "list_jobs" => "/jobs",
        "find_document" if is_to_see(call) => return Some(see_number(call, request)),
        "find_document" => "/keeper",
        "find_contact" => "/directory",
        "find_note" => "/notes",
        "convert_land" => "/tools?tab=land",
        "convert_weight" => "/tools?tab=weight",
        "add_vat" => "/tools?tab=vat",
        "calc_interest" => "/tools?tab=interest",
        "stopwatch" => "/tools?tab=stopwatch",
        "water_today" => return Some(Meant::Shows(AssistantLook::Water)),
        "follow_item" | "pause_reminders" | "change_setting" | "arrange_screen" => {
            page_to_change(call)?
        }
        _ => return None,
    };
    // What Sajilo can change of itself, it offers to; the rest is on the page.
    Some(match changes::wanted(call, request.text) {
        Some((wanted, check)) => Meant::ChangeSetting {
            wanted,
            check,
            page: page.to_owned(),
        },
        None => open(page),
    })
}

/// Where something about Sajilo itself is changed by hand.
fn page_to_change(call: &Call) -> Option<&'static str> {
    Some(match call.name.as_str() {
        "follow_item" => match call.text("kind")?.as_str() {
            "share" => SHARES,
            "fund" => FUNDS,
            "coin" => CRYPTO,
            "currency" => FOREX,
            "vegetable" => VEGETABLES,
            "station" => "/radio",
            "newspaper" => "/news",
            "place" => "/weather",
            "clock" => "/tools?tab=clock",
            "rashi" | "sign" => "/rashifal",
            _ => return None,
        },
        "pause_reminders" if call.is("what", "all") => "/settings/notifications",
        "pause_reminders" => "/focus",
        "change_setting" => match call.text("setting")?.as_str() {
            "work_hours" | "eye_break" | "stand_break" | "water_break" | "water_goal"
            | "breakfast" | "lunch" | "dinner" | "bedtime" => "/focus",
            "quiet_hours" | "notifications" | "holiday_reminder" | "festival_reminder"
            | "ipo_reminder" | "rashifal_reminder" | "quiz_reminder" => "/settings/notifications",
            "home_place" => "/weather",
            "rashi" => "/rashifal",
            _ => "/settings?tab=display",
        },
        "arrange_screen" => "/settings?tab=modules",
        _ => return None,
    })
}

const METALS: &str = "/bazar?tab=metals";
const FUEL: &str = "/bazar?tab=fuel";
const VEGETABLES: &str = "/bazar?tab=vegetables";
const FOREX: &str = "/bazar?tab=forex";
const SHARES: &str = "/bazar?tab=stocks&view=nepse&section=market";
const MY_SHARES: &str = "/bazar?tab=stocks&view=nepse&section=mine";
const FUNDS: &str = "/bazar?tab=stocks&view=funds";
const CRYPTO: &str = "/bazar?tab=stocks&view=crypto";
const IPOS: &str = "/bazar?tab=stocks&ipos=1";
const IPO_RESULTS: &str = "/bazar?tab=stocks&view=nepse&boid=1";

/// The page something is on. That it is there is said; it isn't opened.
/// The kind of document by the word the model has for it.
fn document(named: Option<String>) -> AssistantDocument {
    match named.unwrap_or_default().to_lowercase().as_str() {
        "citizenship" => AssistantDocument::Citizenship,
        "nid" => AssistantDocument::Nid,
        "passport" => AssistantDocument::Passport,
        "licence" => AssistantDocument::DrivingLicence,
        "bluebook" => AssistantDocument::Bluebook,
        "pan" => AssistantDocument::Pan,
        "insurance" => AssistantDocument::Insurance,
        "warranty" => AssistantDocument::Warranty,
        _ => AssistantDocument::Custom,
    }
}

/// A document itself, not how to renew one or the form for another.
fn is_to_see(call: &Call) -> bool {
    call.text("show").is_none_or(|show| show == "document")
}

fn see_number(call: &Call, request: &Request) -> Meant {
    Meant::SeeNumber {
        document: document(call.text("document")),
        person: call.text("person"),
        said: request.text.to_owned(),
    }
}

/// The number itself is taken from the request, not from the model.
fn save_number(call: &Call, request: &Request) -> Option<Meant> {
    let label = call.text("label").unwrap_or_default();
    let (number, sure) = numbers::as_said(request.text, &label, &call.text("number")?);
    Some(Meant::SaveNumber {
        label,
        number,
        check: !sure,
    })
}

fn open(route: &str) -> Meant {
    Meant::OpenScreen {
        route: route.to_owned(),
        asked: false,
    }
}

#[allow(clippy::unnecessary_wraps)] // reads as the other answers do
fn bill(bill: AssistantBill) -> Option<Meant> {
    Some(Meant::Bill { bill: Some(bill) })
}

/// What Sajilo can say here and now, instead of opening the page it is on.
/// `None` for the rest: how something moved over time, lists, and whatever the
/// user has picked out for themselves.
fn answer(call: &Call, request: &Request) -> Option<AssistantLook> {
    if call.text("period").is_some() && call.name != "get_rashifal" {
        return None;
    }
    Some(match call.name.as_str() {
        "nepse_index" if call.text("show").is_none() => AssistantLook::Nepse,
        "share_price" => AssistantLook::Share {
            company: call.text("symbol").filter(|company| company != MINE)?,
        },
        "get_price" => return price(call),
        "get_forex" => AssistantLook::Forex {
            currency: call
                .text("currency")
                .filter(|code| code.len() == 3 && code.chars().all(|c| c.is_ascii_alphabetic()))?
                .to_uppercase(),
            amount: match call.text("amount") {
                Some(_) => call.amount("amount")?,
                None => 1.0,
            },
            from_npr: call.is("direction", "from_npr"),
        },
        "get_weather" => {
            let asked = call.text("place").filter(|place| place != MINE);
            AssistantLook::Weather {
                place: asked.as_deref().and_then(places::called).cloned(),
                asked,
                on: one_day(call, request)
                    .ok()?
                    .filter(|day| *day != request.today),
            }
        }
        // By someone's name, the page finds the sign.
        "get_rashifal" if call.text("name").is_none() => AssistantLook::Rashifal {
            sign: match call.text("sign") {
                Some(_) => Some(call.one_of("sign")?),
                None => None,
            },
            period: call.one_of("period").unwrap_or(RashifalPeriod::Daily),
        },
        "next_holiday" => AssistantLook::NextHoliday,
        "my_plans" => AssistantLook::Plans {
            date: one_day(call, request).ok()?,
        },
        "find_contact" => {
            let name = call.text("name")?;
            AssistantLook::Contact {
                said: with_the_word_before(request.text, &name),
                website: call.is("kind", "website"),
                name,
            }
        }
        "latest_news" => AssistantLook::News {
            source: match call.text("source") {
                Some(name) => Some(newsroom(&name)?),
                None => None,
            },
            about: None,
        },
        "search_news" => AssistantLook::News {
            source: None,
            about: Some(call.text("query")?),
        },
        "convert_land" | "convert_weight" | "add_vat" | "calc_interest" => return sum(call),
        _ => return None,
    })
}

/// A sum, worked out here: the model only says what is to be worked out.
/// `None` where a number or a unit can't be made out, and never a number put
/// in its place.
fn sum(call: &Call) -> Option<AssistantLook> {
    Some(match call.name.as_str() {
        "convert_land" => {
            let (value, from) = (call.amount("value")?, land_unit(&call.text("from")?)?);
            let to = match call.text("to") {
                Some(to) => land_unit(&to)?,
                None if matches!(from, LandUnit::SquareFeet | LandUnit::SquareMetre) => {
                    LandUnit::Aana
                }
                None => LandUnit::SquareFeet,
            };
            AssistantLook::Land {
                value,
                from,
                to,
                worth: land::convert(value, from, to),
            }
        }
        "convert_weight" => {
            let (mut value, mut from) = (call.amount("value")?, weight_unit(&call.text("from")?)?);
            // Something is sold by ten grams, but weighed in grams.
            if from == WeightUnit::TenGram {
                (value, from) = (value * 10.0, WeightUnit::Gram);
            }
            let to = match call.text("to") {
                Some(to) => weight_unit(&to)?,
                None if from == WeightUnit::Gram => WeightUnit::Tola,
                None => WeightUnit::Gram,
            };
            AssistantLook::Weight {
                value,
                from,
                to,
                worth: units::convert(value, from, to),
            }
        }
        "add_vat" => {
            let amount = call.amount("amount")?;
            let added = !call.is("direction", "remove");
            let vat::VatBreakdown { base, vat, total } = if added {
                vat::adding(amount, vat::VAT_RATE)
            } else {
                vat::removing(amount, vat::VAT_RATE)
            };
            AssistantLook::Vat {
                added,
                base,
                vat,
                total,
            }
        }
        "calc_interest" => {
            let (principal, rate) = (call.amount("principal")?, call.amount("rate")?);
            let years = match call.text("years") {
                Some(_) => call.amount("years")?,
                None => 1.0,
            };
            let worked_out = interest::simple(principal, rate, years);
            AssistantLook::Interest {
                principal,
                rate,
                years,
                interest: worked_out.interest,
                total: worked_out.total,
            }
        }
        _ => return None,
    })
}

fn land_unit(name: &str) -> Option<LandUnit> {
    Some(match name.to_lowercase().as_str() {
        "ropani" => LandUnit::Ropani,
        "aana" => LandUnit::Aana,
        "paisa" => LandUnit::Paisa,
        "daam" => LandUnit::Daam,
        "bigha" => LandUnit::Bigha,
        "kattha" => LandUnit::Kattha,
        "dhur" => LandUnit::Dhur,
        "sqft" => LandUnit::SquareFeet,
        "sqm" => LandUnit::SquareMetre,
        _ => return None,
    })
}

fn weight_unit(name: &str) -> Option<WeightUnit> {
    Some(match name.to_lowercase().as_str() {
        "tola" => WeightUnit::Tola,
        "gram" => WeightUnit::Gram,
        "ten_gram" => WeightUnit::TenGram,
        "ounce" => WeightUnit::Ounce,
        _ => return None,
    })
}

/// A newsroom by the name the model has for it: `onlinekhabar_english`.
fn newsroom(name: &str) -> Option<NewsSource> {
    if name == "government" {
        return Some(NewsSource::NepalGovernment);
    }
    let key = |name: &str| name.replace('_', "").to_lowercase();
    NewsSource::ALL
        .into_iter()
        .find(|source| key(source.key()) == key(name))
}

fn price(call: &Call) -> Option<AssistantLook> {
    let item = call.text("item")?.to_lowercase();
    let metal = if item.contains("tejabi") {
        Metal::TejabiGold
    } else if item.contains("gold") {
        Metal::FineGold
    } else if item.contains("silver") {
        Metal::Silver
    } else {
        let fuel = match item.as_str() {
            "petrol" => Fuel::Petrol,
            "diesel" => Fuel::Diesel,
            "kerosene" => Fuel::Kerosene,
            "lpg" => Fuel::Lpg,
            _ => return None,
        };
        return Some(AssistantLook::Fuel { fuel });
    };
    let amount = match call.text("quantity") {
        Some(_) => call.amount("quantity")?,
        None => 1.0,
    };
    let (amount, unit) = match call.text("unit").as_deref() {
        None | Some("tola") => (amount, AssistantWeight::Tola),
        Some("gram") => (amount, AssistantWeight::Gram),
        Some("kg") => (amount * 1000.0, AssistantWeight::Gram),
        Some(_) => return None,
    };
    Some(AssistantLook::Metal {
        metal,
        amount,
        unit,
    })
}

/// The one day that was named, if any was; an error where it was more than a
/// day, or can't be made out.
fn one_day(call: &Call, request: &Request) -> std::result::Result<Option<NepaliDate>, ()> {
    let Some(value) = call.text("date") else {
        return Ok(None);
    };
    read_day(&value, request.text, request.today, Wanted::Look)
        .filter(|day| day.is_one())
        .map(|day| Some(day.first))
        .ok_or(())
}

/// The pages the model can name, and where they are.
fn open_screen(call: &Call, request: &Request) -> Option<Meant> {
    Some(open(match call.text("screen")?.as_str() {
        "day" => return day_page(call, request),
        "calendar" if call.text("date").is_some() => return month_page(call, request),
        "calendar" | "today" => "/",
        "converter" => "/converter",
        "events" => "/events",
        "weather" => "/weather",
        "news" => "/news",
        "bazar" => "/bazar",
        "rashifal" => "/rashifal",
        "radio" => "/radio",
        "tools" => "/tools",
        "focus" => "/focus",
        "notes" => "/notes",
        "keeper" => "/keeper",
        "jobs" => "/jobs",
        "bills" => "/bills",
        "games" => "/games",
        "settings" => "/settings",
        "baghchal" => "/games?open=bagh",
        "katakuti" => "/games?open=kata",
        "saap_sidhi" => "/games?open=saap",
        "chungi" => "/games?open=chungi",
        "jhandi_burja" => "/games?open=jhandi",
        "quiz" => "/games?open=quiz",
        "word_game" => "/games?open=shabda",
        "sudoku" => "/games?open=sudoku",
        "gold_silver" => METALS,
        "fuel" => FUEL,
        "vegetables" => VEGETABLES,
        "forex" => FOREX,
        "shares" => SHARES,
        "mutual_funds" => FUNDS,
        "crypto" => CRYPTO,
        "ipos" => IPOS,
        "ipo_results" => IPO_RESULTS,
        "phone_numbers" => "/directory",
        "nepali_typing" => "/tools?tab=nepali",
        "world_clock" => "/tools?tab=clock",
        "tasks" => "/notes?tasks=1",
        "notifications" => "/settings/notifications",
        "display" => "/settings?tab=display",
        "system" => "/settings?tab=system",
        "customize" => "/settings?tab=modules",
        "about" => "/settings?tab=about",
        _ => return None,
    }))
}

/// Which part of Bazar has a price. The model gives the item's English name;
/// what isn't a metal, a fuel or something sold at Kalimati is a coin.
fn price_page(item: &str) -> &'static str {
    let item = item.to_lowercase();
    if item.contains("gold") || item.contains("silver") {
        return METALS;
    }
    if ["petrol", "diesel", "kerosene", "lpg"].contains(&item.as_str()) {
        return FUEL;
    }
    if item == "my vegetables" || is_produce(&item) {
        return VEGETABLES;
    }
    CRYPTO
}

fn is_produce(item: &str) -> bool {
    let key = sound_key(item);
    KalimatiPack::active()
        .names
        .iter()
        .any(|name| sound_key(&name.en) == key || sound_key(&name.ne) == key)
}

/// A day to look at: today when none was named. A whole month or year is the
/// calendar's to show.
fn day(call: &Call, request: &Request) -> Option<Meant> {
    let Some(value) = call.text("date") else {
        return Some(Meant::Day {
            date: request.today,
        });
    };
    let day = read_day(&value, request.text, request.today, Wanted::Look)?;
    if day.is_one() {
        Some(Meant::Day { date: day.first })
    } else {
        Some(calendar_at(day.first))
    }
}

fn day_page(call: &Call, request: &Request) -> Option<Meant> {
    Some(match day(call, request)? {
        Meant::Day { date } => open(&day_route(date)),
        other => other,
    })
}

fn month_page(call: &Call, request: &Request) -> Option<Meant> {
    let day = read_day(
        &call.text("date")?,
        request.text,
        request.today,
        Wanted::Look,
    )?;
    Some(calendar_at(day.first))
}

fn calendar_at(NepaliDate { year, month, .. }: NepaliDate) -> Meant {
    open(&format!("/?y={year}&m={month}"))
}

/// The page of one day, with its plans.
pub fn day_route(NepaliDate { year, month, day }: NepaliDate) -> String {
    format!("/day?y={year}&m={month}&d={day}")
}

/// A new plan, with the lines the user should look at twice.
fn save_plan(call: &Call, request: &Request) -> Option<Meant> {
    let title = call.text("title")?;
    let mut check = Vec::new();
    let said_day = call.text("date");
    let read = said_day
        .as_deref()
        .and_then(|value| read_day(value, request.text, request.today, Wanted::Save));
    if said_day.is_some() && !read.is_some_and(|day| day.sure) {
        check.push(AssistantPlanPart::Day);
    }
    // In the middle of the week or month that was named, that is from today.
    let named = read.map(|day| {
        if day.is_one() || day.last < request.today {
            day.first
        } else {
            day.first.max(request.today)
        }
    });
    let mut date = named.unwrap_or(request.today);

    let said_time = call.text("time");
    let read = said_time
        .as_deref()
        .and_then(|value| read_time(value, request.text, request.time));
    let mut time = read.and_then(|read| read.time);
    if said_time.is_some() && !read.is_some_and(|read| read.sure) {
        check.push(AssistantPlanPart::Time);
    }
    if let Some(ReadTime {
        days_on, from_now, ..
    }) = read
    {
        // "In two hours" is a day of its own; any other day beside it means
        // that one of the two was misread.
        if from_now && named.is_some_and(|named| named != request.today) {
            check.push(AssistantPlanPart::Day);
        } else {
            date = after(date, days_on)?;
        }
    }

    let repeat = call.text("repeat").filter(|repeat| repeat != "once");
    let recurrence = match repeat.as_deref() {
        None => Recurrence::None,
        Some("daily" | "every 1d") => Recurrence::Daily,
        Some("weekly" | "every 1w" | "every 7d") => Recurrence::Weekly,
        Some("monthly" | "every 1m") => Recurrence::MonthlyBikramSambat,
        Some("yearly" | "every 12m") => Recurrence::YearlyBikramSambat,
        // "Every two days" is something no plan here can do.
        Some(_) => {
            check.push(AssistantPlanPart::Repeat);
            Recurrence::None
        }
    };

    // Gone by already today, for a plan that doesn't come round again.
    if let Some(at) = time
        && date == request.today
        && at < request.time
        && recurrence == Recurrence::None
    {
        let evening = PlanTime {
            hour: at.hour + 12,
            ..at
        };
        if check.contains(&AssistantPlanPart::Time) && at.hour < 12 && evening > request.time {
            time = Some(evening);
        } else if said_day.is_none() {
            date = after(date, 1)?;
            check.push(AssistantPlanPart::Day);
        } else {
            check.push(AssistantPlanPart::Time);
        }
    }

    let before = call.number("remind_before");
    let reminder = before.filter(|before| Reminder::CHOICES.contains(before));
    if before.is_some() && time.is_none() {
        check.push(AssistantPlanPart::Time); // nothing to count back from
    }
    check.sort();
    check.dedup();
    let times = said_time
        .as_deref()
        .map_or(Some(Vec::new()), |value| new_times(value, request));
    let or_put = times
        .filter(|times| recurrence == Recurrence::None && !(named.is_none() && times.is_empty()))
        .map(|times| Put {
            to: named.map(MoveTo::On),
            times,
            asked_at: request.time,
        });
    Some(Meant::SavePlan {
        plan: AssistantPlan {
            title: with_amount(title, call, request),
            date,
            time,
            recurrence,
            reminder: time.map(|_| reminder.unwrap_or(0)),
        },
        check,
        or_put,
    })
}

/// A plan has no place for money, and losing it without a word would be
/// worse than a longer title. Only an amount the user named: 1500, 1,500 or
/// the 15 of "15 hundred".
fn with_amount(title: String, call: &Call, request: &Request) -> String {
    let Some(amount) = call.number("amount").filter(|amount| *amount > 0) else {
        return title;
    };
    let named = |text: &str| {
        let text = to_ascii_digits(text).replace(',', "");
        let short = amount.to_string();
        let short = short.trim_end_matches('0');
        text.split(|c: char| !c.is_ascii_digit() && c != '.')
            .map(|number| number.trim_matches('.').replace('.', ""))
            .any(|number| number == amount.to_string() || number == short)
    };
    if named(request.text) && !named(&title) {
        format!("{title} (Rs {amount})")
    } else {
        title
    }
}

fn after(date: NepaliDate, days: u32) -> Option<NepaliDate> {
    let day = gregorian_date_from(date).ok()?;
    nepali_date_from(day.checked_add_days(chrono::Days::new(days.into()))?).ok()
}

/// A plan put on another day or time. Any other change is made on the plan's
/// own page, and so is this one when the new day or time can't be made out.
fn change_plan(call: &Call, request: &Request) -> Meant {
    let more = ["new_title", "repeat", "remind_before"]
        .iter()
        .any(|detail| call.text(detail).is_some());
    let put = || {
        let to = match new_day(call, request) {
            None => None,
            Some(value) => {
                let day = read_day(&value, request.text, request.today, Wanted::Save)?;
                let by = read_length(&value).map(MoveTo::By);
                Some(by.or_else(|| day.is_one().then_some(MoveTo::On(day.first)))?)
            }
        };
        let times = match call.text("new_time") {
            None => Vec::new(),
            Some(value) => new_times(&value, request)?,
        };
        (to.is_some() || !times.is_empty()).then_some(Put {
            to,
            times,
            asked_at: request.time,
        })
    };
    let title = call.text("title");
    match (title, (!more).then(put).flatten()) {
        (Some(title), Some(put)) => Meant::MovePlan { title, put },
        (title, _) => Meant::SeePlan { title },
    }
}

/// The time a plan is to be put at, or both it can be where morning or evening
/// wasn't said and people do things at either: six to nine. `None` where it
/// can't be made out, or counts from another time: an hour later than what?
fn new_times(value: &str, request: &Request) -> Option<Vec<PlanTime>> {
    let read = read_time(value, request.text, request.time)?;
    let time = read.time.filter(|_| !read.from_now && read.days_on == 0)?;
    if read.sure {
        return Some(vec![time]);
    }
    let PlanTime { hour, minute } = time;
    // As it would be read with the evening said, so that only an hour nobody
    // named is left out.
    let named = |hour| read_time(&format!("{hour}:{minute:02}"), request.text, request.time);
    let open = value.trim().ends_with('?') && named(hour % 12 + 12)?.sure;
    if !open {
        return None;
    }
    // The more usual one first.
    let other = PlanTime {
        hour: (hour + 12) % 24,
        minute,
    };
    Some(match hour % 12 {
        6..=9 => vec![time, other],
        _ => vec![time],
    })
}

/// Where a plan is to go. The model has a detail for the day the plan is on
/// and one for the new day, and now and then puts the new one in the first. It
/// is the new one when no such plan is on it: a plan has to be somewhere.
fn new_day(call: &Call, request: &Request) -> Option<String> {
    call.text("new_date").or_else(|| {
        let value = call.text("date")?;
        let title = call.text("title")?;
        let day = read_day(&value, request.text, request.today, Wanted::Look)?;
        any_called(request.plans, &title)
            .iter()
            .all(|plan| {
                plan.recurrence == Recurrence::None
                    && (plan.date < day.first || plan.date > day.last)
            })
            .then_some(value)
    })
}

/// Something done to a saved plan, and the day it is on if that was said. With
/// no name, whichever is meant can be picked on the page of them all.
#[allow(clippy::unnecessary_wraps)] // reads as the other answers do
fn on_a_plan(
    call: &Call,
    request: &Request,
    to_do: impl FnOnce(String, Option<NepaliDate>) -> Meant,
) -> Option<Meant> {
    let on = one_day(call, request).unwrap_or_default();
    let named = call.text("title");
    Some(named.map_or_else(|| open("/events"), |title| to_do(title, on)))
}

/// A plan ticked off, or a bill marked as paid.
fn mark_done(call: &Call, request: &Request) -> Option<Meant> {
    let Some(service) = call.text("service") else {
        return on_a_plan(call, request, |title, on| Meant::TickPlan { title, on });
    };
    Some(match service.as_str() {
        "sip" => open(FUNDS),
        _ => Meant::PayBill {
            // The one that goes by another name on the Bills page.
            service: if service == "phone" {
                "telephone".to_owned()
            } else {
                service
            },
            title: call.text("title"),
        },
    })
}

fn log_water(call: &Call) -> Option<Meant> {
    let glasses = match call.text("glasses") {
        Some(glasses) => to_ascii_digits(&glasses).parse().ok()?,
        None => 1,
    };
    Some(Meant::LogWater { glasses })
}

#[cfg(test)]
mod tests {
    use chrono::DateTime;
    use sajilo_core::plan_move::Length;
    use sajilo_core::planner::DayPlan;
    use serde_json::json;

    use super::*;

    /// A Sunday.
    const TODAY: NepaliDate = NepaliDate {
        year: 2083,
        month: 9,
        day: 12,
    };
    const NOON: PlanTime = PlanTime {
        hour: 12,
        minute: 0,
    };

    fn poush(day: u32) -> NepaliDate {
        NepaliDate { day, ..TODAY }
    }

    fn at(hour: u32) -> PlanTime {
        PlanTime { hour, minute: 0 }
    }

    fn call(name: &str, args: Value) -> Call {
        let Value::Object(args) = args else {
            panic!("details are an object")
        };
        Call {
            name: name.into(),
            args,
        }
    }

    fn calls(calls: Vec<Call>) -> Said {
        Said {
            calls,
            sure: None,
            word: String::new(),
        }
    }

    fn request<'a>(text: &'a str, plans: &'a [DayPlan]) -> Request<'a> {
        Request {
            text,
            today: TODAY,
            time: NOON,
            plans,
        }
    }

    /// What the user sees first.
    fn shown_first(made: Result<Made>) -> Understood {
        made.unwrap().parts.remove(0).understood
    }

    /// What one action comes to, for a user with nothing saved.
    fn one(text: &str, name: &str, args: Value) -> Option<Meant> {
        meant(&call(name, args), &request(text, &[]))
    }

    fn doctor() -> [DayPlan; 1] {
        [DayPlan {
            id: "a".into(),
            date: poush(20),
            title: "Doctor".into(),
            time: None,
            reminder: None,
            note: String::new(),
            recurrence: Recurrence::None,
            created_at: DateTime::UNIX_EPOCH,
            done: std::collections::BTreeSet::default(),
        }]
    }

    /// The day, the time, the repeating and the lines to check.
    fn plan(
        text: &str,
        args: Value,
    ) -> (
        NepaliDate,
        Option<PlanTime>,
        Recurrence,
        Vec<AssistantPlanPart>,
    ) {
        match one(text, "add_plan", args) {
            Some(Meant::SavePlan { plan, check, .. }) => {
                (plan.date, plan.time, plan.recurrence, check)
            }
            other => panic!("{text}: {other:?}"),
        }
    }

    /// An action the model knows and Sajilo doesn't would be answered with
    /// "I can't do that", every time.
    #[test]
    fn every_action_the_model_is_shown_comes_to_something() {
        let tools: Vec<Value> =
            serde_json::from_str(super::super::asking::TOOLS).expect("the list is sound");
        for tool in &tools {
            let name = tool["name"].as_str().unwrap();
            let details = tool["parameters"]["properties"].as_object().unwrap();
            let needed = tool["parameters"]["required"].as_array().unwrap();
            let args = needed
                .iter()
                .map(|detail| {
                    let detail = detail.as_str().unwrap();
                    let value = match detail {
                        "date" => "bholi = tomorrow",
                        "kind" => "share",
                        "screen" => "news",
                        _ => "x",
                    };
                    (detail.to_owned(), json!(value))
                })
                .collect();
            let named = Call {
                name: name.to_owned(),
                args,
            };
            let got = read(&calls(vec![named]), &request("bholi", &[]));
            assert_ne!(only(got), Some(Understood::Beyond), "{name}");
            // Every page the model can name.
            if let Some(screens) = details.get("screen").and_then(|it| it["enum"].as_array()) {
                for screen in screens {
                    assert!(
                        one("", name, json!({ "screen": screen })).is_some(),
                        "{screen}"
                    );
                }
            }
        }
        assert_eq!(tools.len(), 48);
    }

    /// Whatever type a detail comes in, or none at all.
    #[test]
    fn nonsense_details_break_nothing() {
        let tools: Vec<Value> = serde_json::from_str(super::super::asking::TOOLS).unwrap();
        let long = "लामो ".repeat(5000);
        let odd = [
            json!(null),
            json!(""),
            json!("   "),
            json!(-1),
            json!(1e300),
            json!(true),
            json!(["x"]),
            json!({ "x": 1 }),
            json!("= = ="),
            json!("bholi = "),
            json!("BS 99-99"),
            json!("bholi = +99999999999d"),
            json!("99:99"),
            json!("+99999999999h"),
            json!(long),
        ];
        let doctor = doctor();
        for tool in &tools {
            let name = tool["name"].as_str().unwrap();
            let details = tool["parameters"]["properties"].as_object().unwrap();
            for value in &odd {
                let args = details
                    .keys()
                    .map(|detail| (detail.clone(), value.clone()))
                    .collect();
                let named = Call {
                    name: name.to_owned(),
                    args,
                };
                let bare = call(name, json!({}));
                for named in [named, bare] {
                    let _ = read(&calls(vec![named]), &request("bholi", &doctor));
                }
            }
        }
    }

    #[test]
    fn a_plan_said_clearly_has_nothing_to_check() {
        let clear = json!({ "title": "Meeting", "date": "bholi = tomorrow", "time": "17:00" });
        assert_eq!(
            plan("bholi beluka 5 baje meeting", clear),
            (poush(13), Some(at(17)), Recurrence::None, vec![])
        );
        let every = json!({ "title": "भाडा", "date": "५ गते = BS day 5", "repeat": "monthly" });
        assert_eq!(
            plan("हरेक महिना ५ गते भाडा", every),
            (
                NepaliDate::new(2083, 10, 5),
                None,
                Recurrence::MonthlyBikramSambat,
                vec![]
            )
        );
    }

    #[test]
    fn what_was_not_said_is_marked_to_be_checked() {
        use AssistantPlanPart::{Day, Repeat, Time};
        // Morning or evening?
        let hour = json!({ "title": "Meeting", "date": "bholi = tomorrow", "time": "5:00?" });
        assert_eq!(plan("bholi 5 baje meeting", hour).3, [Time]);
        // A day nobody named.
        let made_up = json!({ "title": "Meeting", "date": "bholi = tomorrow" });
        assert_eq!(
            plan("meeting", made_up),
            (TODAY, None, Recurrence::None, vec![Day])
        );
        // The model's number isn't the user's.
        let wrong = json!({ "title": "Meeting", "date": "15 gate = BS day 16" });
        assert_eq!(plan("15 gate meeting", wrong).3, [Day]);
        // Something no plan here can do.
        let odd = json!({ "title": "औषधि", "repeat": "every 2d" });
        assert_eq!(
            plan("दुई दिनमा एकपटक औषधि", odd),
            (TODAY, None, Recurrence::None, vec![Repeat])
        );
        // A reminder with no time to count back from.
        let before = json!({ "title": "Meeting", "remind_before": "10" });
        assert_eq!(plan("meeting 10 minute agadi", before).3, [Time]);
    }

    #[test]
    fn a_time_gone_by_is_never_saved_quietly() {
        use AssistantPlanPart::{Day, Time};
        // Five said at noon is this evening, and still to be checked.
        let five = json!({ "title": "Call", "time": "5:00?" });
        let evening = plan("5 baje call", five);
        assert_eq!(
            (evening.0, evening.1, evening.3),
            (TODAY, Some(at(17)), vec![Time])
        );
        // Eight in the morning is over: tomorrow, to be checked.
        let eight = json!({ "title": "Call", "time": "08:00" });
        let next = plan("bihana 8 baje call", eight);
        assert_eq!(
            (next.0, next.1, next.3),
            (poush(13), Some(at(8)), vec![Day])
        );
        // They did say today.
        let today = json!({ "title": "Call", "date": "aaja = today", "time": "08:00" });
        let same = plan("aaja bihana 8 baje call", today);
        assert_eq!((same.0, same.3), (TODAY, vec![Time]));
        // Comes round again, so nothing is lost.
        let daily = json!({ "title": "Walk", "time": "08:00", "repeat": "daily" });
        assert_eq!(plan("daily bihana 8 baje walk", daily).3, []);
    }

    #[test]
    fn money_goes_into_the_title_when_the_user_named_it() {
        for (text, amount, title) in [
            ("bholi rent 15000 tirnu", "15000", "Rent (Rs 15000)"),
            ("bholi rent १५,००० tirnu", "15000", "Rent (Rs 15000)"),
            ("bholi rent 15 hajar", "15000", "Rent (Rs 15000)"),
            ("bholi rent 1.5 lakh", "150000", "Rent (Rs 150000)"),
            // Nobody said so.
            ("bholi rent tirnu", "15000", "Rent"),
            ("bholi rent 1200", "12000", "Rent"),
            ("bholi rent", "0", "Rent"),
        ] {
            let args = json!({ "title": "Rent", "amount": amount });
            let Some(Meant::SavePlan { plan, .. }) = one(text, "add_plan", args) else {
                panic!("{text}")
            };
            assert_eq!(plan.title, title, "{text}");
        }
    }

    #[test]
    fn a_plan_is_moved_by_a_length_or_to_a_day() {
        let to = |text: &str, day: &str| {
            let args = json!({ "title": "doctor", "new_date": day });
            one(text, "change_plan", args)
        };
        let moved = |to| {
            Some(Meant::MovePlan {
                title: "doctor".into(),
                put: Put::on(to, NOON),
            })
        };
        assert_eq!(
            to("doctor ४ दिन पछि sarnu", "४ दिन पछि = +4d"),
            moved(MoveTo::By(Length::Days(4)))
        );
        assert_eq!(
            to("doctor bholi sarnu", "bholi = tomorrow"),
            moved(MoveTo::On(poush(13)))
        );
        // Not a day, or more than that: done by hand on the plan's page.
        let see = Some(Meant::SeePlan {
            title: Some("doctor".into()),
        });
        assert_eq!(to("doctor sarnu", "bholi = tomorrow"), see);
        let daily = json!({
            "title": "doctor", "new_date": "bholi = tomorrow", "repeat": "daily",
        });
        assert_eq!(one("doctor bholi dekhi sadhai", "change_plan", daily), see);
    }

    #[test]
    fn a_plan_is_put_at_the_time_that_was_said() {
        let hours = |text: &str, args: Value| match one(text, "change_plan", args) {
            Some(Meant::MovePlan { put, .. }) => {
                let hours: Vec<u32> = put.times.iter().map(|time| time.hour).collect();
                Some((put.to, hours))
            }
            _ => None,
        };
        let at = |text: &str, time: &str| {
            hours(text, json!({ "title": "doctor", "new_time": time })).map(|(_, hours)| hours)
        };
        for (text, time, hours) in [
            ("doctor 4 baje sara", "4:00?", Some(vec![16])),
            ("doctor 2 baje sara", "2:00?", Some(vec![14])),
            ("doctor 12 baje sara", "12:00?", Some(vec![12])),
            ("doctor 11 baje sara", "11:00?", Some(vec![11])),
            // Either is a time to do things.
            ("doctor 6 baje sara", "6:00?", Some(vec![18, 6])),
            ("doctor 5 baje sara", "5:00?", Some(vec![17])),
            ("doctor 9 baje sara", "9:00?", Some(vec![9, 21])),
            ("doctor beluka 6 baje sara", "18:00", Some(vec![18])),
            // Nobody said that hour, or it isn't one.
            ("doctor 6 baje sara", "7:00?", None),
            ("doctor 6 baje sara", "16:00", None),
            ("doctor beluka sara", "evening", None),
            // Later than now, or than the plan?
            ("doctor 2 ghanta pachi sara", "+2h", None),
        ] {
            assert_eq!(at(text, time), hours, "{text} {time}");
        }
        let both = json!({
            "title": "doctor", "new_date": "bholi = tomorrow", "new_time": "10:00",
        });
        assert_eq!(
            hours("doctor bholi 10 baje sarnu", both),
            Some((Some(MoveTo::On(poush(13))), vec![10]))
        );
    }

    /// Where a saved plan by the name would go; see [`Meant::SavePlan`].
    #[test]
    fn a_new_plan_says_where_a_saved_one_would_go() {
        let or_put = |text: &str, args: Value| match one(text, "add_plan", args) {
            Some(Meant::SavePlan { or_put, .. }) => {
                or_put.map(|put| (put.to, put.times.iter().map(|time| time.hour).collect()))
            }
            other => panic!("{text}: {other:?}"),
        };
        let tomorrow = Some(MoveTo::On(poush(13)));
        for (text, args, put) in [
            (
                "dentist lai bholi 6 baje sara",
                json!({ "title": "dentist", "date": "bholi = tomorrow", "time": "6:00?" }),
                Some((tomorrow, vec![18, 6])),
            ),
            // On its own day, and not on today, which nobody said.
            (
                "dentist 4 baje banaideu",
                json!({ "title": "dentist", "time": "4:00?" }),
                Some((None, vec![16])),
            ),
            ("dentist", json!({ "title": "dentist" }), None),
            (
                "dentist sadhai 4 baje",
                json!({ "title": "dentist", "time": "4:00?", "repeat": "daily" }),
                None,
            ),
        ] {
            assert_eq!(or_put(text, args), put, "{text}");
        }
    }

    /// Asked again without the actions that need a plan, and only then.
    #[test]
    fn a_plan_that_is_not_there_is_asked_about_once_more() {
        let doctor = doctor();
        let run = |plans: &[DayPlan], first: Call, second: Call| {
            let mut shown = Vec::new();
            let answers = [calls(vec![first]), calls(vec![second])];
            let got = understood(&request("bholi doctor", plans), |_, list| {
                shown.push(list);
                Ok(answers[shown.len() - 1].clone())
            });
            (shown_first(got), shown)
        };
        let change = |title: &str| {
            call(
                "change_plan",
                json!({ "title": title, "new_date": "bholi = tomorrow" }),
            )
        };
        let add = || {
            call(
                "add_plan",
                json!({ "title": "Dentist", "date": "bholi = tomorrow" }),
            )
        };

        let (got, shown) = run(&[], change("dentist"), add());
        assert_eq!(shown, [Shown::All, Shown::NothingSaved]);
        assert!(matches!(
            got,
            Understood::Instead { missing, meant: Meant::SavePlan { .. } } if missing == "dentist"
        ));

        let (got, shown) = run(&doctor, change("doctor"), add());
        assert_eq!(shown, [Shown::All]);
        assert!(matches!(got, Understood::Act(Meant::MovePlan { .. })));

        // It insists on an action it wasn't shown.
        let (got, shown) = run(&[], change("dentist"), change("dentist"));
        assert_eq!(shown.len(), 2);
        assert!(matches!(got, Understood::Act(Meant::MovePlan { .. })));

        // A note to remove is nobody's plan.
        let note = call("remove_item", json!({ "title": "x", "kind": "note" }));
        assert_eq!(run(&[], note, add()).1, [Shown::All]);
    }

    #[test]
    fn trouble_with_the_second_question_is_trouble() {
        let mut asked = 0;
        let got = understood(&request("dentist hataunu", &[]), |_, _| {
            asked += 1;
            if asked == 1 {
                let args = json!({ "title": "dentist", "kind": "plan" });
                Ok(calls(vec![call("remove_item", args)]))
            } else {
                Err("gone".into())
            }
        });
        assert!(got.is_err());
    }

    #[test]
    fn several_of_one_kind_are_answered_together_and_no_change_ever_is() {
        let time = |city: &str| call("world_time", json!({ "city": city }));
        let add = |title: &str| call("add_plan", json!({ "title": title }));
        let weather = || call("get_weather", json!({}));
        let read = |all: Vec<Call>| read(&calls(all), &request("x", &[]));

        assert!(matches!(
            only(read(vec![time("Doha"), time("Tokyo")])),
            Some(Understood::Together(all)) if all.len() == 2
        ));
        // The same twice is once.
        assert!(matches!(
            only(read(vec![time("Doha"), time("Doha")])),
            Some(Understood::Act(Meant::WorldTime { .. }))
        ));
        for one_by_one in [
            vec![time("Doha"), weather()],
            vec![add("One"), add("Two")],
            vec![time("Doha"), add("Two"), weather()],
        ] {
            let parts = read(one_by_one.clone());
            let named: Vec<Call> = parts.iter().flat_map(|part| part.calls.clone()).collect();
            assert_eq!(named, one_by_one);
            assert_eq!(parts.len(), one_by_one.len());
            assert!(
                parts
                    .iter()
                    .all(|part| matches!(part.understood, Understood::Act(_)))
            );
        }
        // One that Sajilo doesn't know doesn't take the other along.
        let parts = read(vec![time("A"), call("no_such_action", json!({}))]);
        assert_eq!(parts[1].understood, Understood::Beyond);
        let many = ["A", "B", "C", "D", "E"].map(time).to_vec();
        assert_eq!(only(read(many)), Some(Understood::Several));
    }

    /// The bill, and then a plan for the day it is due.
    #[test]
    fn what_was_found_is_used_and_nothing_is_made_up() {
        let done = [Step {
            calls: vec![call("get_bill", json!({ "service": "electricity" }))],
            results: vec![r#"{"amount": "Rs 1,840", "due": "BS 2083-09-20"}"#.into()],
        }];
        let left = |said: Said| {
            let text = "bijuli ko bill herera tyo din tirna samjhau bholi, 500 ta tireko chu";
            what_is_left(&request(text, &[]), &done, || Ok(said))
                .unwrap()
                .parts
        };
        let plan = |date: &str| {
            let args = json!({ "title": "Pay the bill", "date": date });
            left(calls(vec![call("add_plan", args)]))
        };
        let note = |text: &str| left(calls(vec![call("add_note", json!({ "text": text }))]));
        let is_shown = |parts: Vec<Part>| match only(parts) {
            Some(Understood::Act(_)) => true,
            Some(Understood::Unclear) => false,
            other => panic!("{other:?}"),
        };

        assert!(is_shown(plan("tyo din = BS 2083-09-20")));
        assert!(!is_shown(plan("tyo din = BS 2083-09-25")));
        assert!(is_shown(plan("bholi = tomorrow")));
        let is_checked = |date: &str| match only(plan(date)) {
            Some(Understood::Act(Meant::SavePlan { check, .. })) => {
                check.contains(&AssistantPlanPart::Day)
            }
            other => panic!("{other:?}"),
        };
        // "The day to pay", misread as three days.
        assert!(is_checked("tirna = +3d"));
        assert!(!is_checked("tyo din = BS 2083-09-20"));
        assert!(!is_checked("bholi = tomorrow"));
        for right in ["Rs 1840", "रु १,८४०", "500", "2 bills", "pay"] {
            assert!(is_shown(note(right)), "{right}");
        }
        for wrong in ["Rs 1,940", "184", "5000"] {
            assert!(!is_shown(note(wrong)), "{wrong}");
        }

        let word = |word: &str| {
            left(Said {
                word: word.to_owned(),
                ..Said::default()
            })
        };
        assert_eq!(word("done"), []);
        assert_eq!(word("none"), [Part::alone(Understood::Unclear)]);
    }

    #[test]
    fn a_reply_without_an_action_does_nothing() {
        for (word, expected) in [
            ("several", Understood::Several),
            ("none", Understood::Beyond),
            ("", Understood::Unclear),
            ("I have saved it!", Understood::Unclear),
        ] {
            let said = Said {
                calls: Vec::new(),
                word: word.to_owned(),
                sure: None,
            };
            assert_eq!(
                only(read(&said, &request("x", &[]))),
                Some(expected),
                "{word}"
            );
        }
        let unknown = calls(vec![call("delete_everything", json!({}))]);
        assert_eq!(
            only(read(&unknown, &request("x", &[]))),
            Some(Understood::Beyond)
        );
    }

    /// Misheard words come to what they are closest to, as a guess: never to
    /// something to save, and not where it knew that nothing fits.
    #[test]
    fn what_cannot_be_made_out_comes_to_the_closest_thing() {
        let run = |word: &str, closest: Said| {
            let word = word.to_owned();
            shown_first(understood(
                &request("आज कति गति हो", &[]),
                |_, shown| {
                    Ok(if shown == Shown::AllAndOneIsRight {
                        closest.clone()
                    } else {
                        Said {
                            calls: Vec::new(),
                            word: word.clone(),
                            sure: None,
                        }
                    })
                },
            ))
        };
        let day = calls(vec![call("day_info", json!({ "date": "आज = today" }))]);
        assert!(matches!(
            run("unclear", day.clone()),
            Understood::Perhaps(Meant::Day { .. })
        ));
        assert_eq!(run("none", day.clone()), Understood::Beyond);
        // Two things in one: it begins with the first, and no guess is made.
        assert!(matches!(
            run("several", day),
            Understood::Act(Meant::Day { .. })
        ));
        assert_eq!(run("several", calls(vec![])), Understood::Several);
        let save = calls(vec![call("add_plan", json!({ "title": "गति" }))]);
        assert_eq!(run("unclear", save), Understood::Unclear);
        let page = calls(vec![call("open_screen", json!({ "screen": "calendar" }))]);
        assert_eq!(run("unclear", page), Understood::Unclear);
    }

    /// One letter heard wrong is put right, but only where the model is nearly
    /// certain, and only to show something.
    #[test]
    fn a_sum_is_worked_out_here_or_left_to_its_page() {
        let sum = |name, args| meant(&call(name, args), &request("", &[]));
        assert_eq!(
            sum(
                "convert_land",
                json!({ "value": "२", "from": "bigha", "to": "kattha" })
            ),
            Some(Meant::Shows(AssistantLook::Land {
                value: 2.0,
                from: LandUnit::Bigha,
                to: LandUnit::Kattha,
                worth: 40.0,
            }))
        );
        // Without a unit to put it in: one everybody knows.
        assert!(matches!(
            sum("convert_weight", json!({ "value": "5", "from": "tola" })),
            Some(Meant::Shows(AssistantLook::Weight { to: WeightUnit::Gram, worth, .. }))
                if (worth - 58.319).abs() < 0.001
        ));
        assert!(matches!(
            sum("add_vat", json!({ "amount": "1,130", "direction": "remove" })),
            Some(Meant::Shows(AssistantLook::Vat { added: false, base, .. }))
                if (base - 1000.0).abs() < 0.001
        ));
        assert!(matches!(
            sum("calc_interest", json!({ "principal": "100000", "rate": "12" })),
            Some(Meant::Shows(AssistantLook::Interest { years: 1.0, interest, .. }))
                if (interest - 12_000.0).abs() < 0.001
        ));
        for (name, args, page) in [
            (
                "convert_land",
                json!({ "value": "5", "from": "acre" }),
                "/tools?tab=land",
            ),
            ("add_vat", json!({ "amount": "hundred" }), "/tools?tab=vat"),
            (
                "calc_interest",
                json!({ "principal": "1000", "rate": "12", "years": "some" }),
                "/tools?tab=interest",
            ),
        ] {
            assert_eq!(sum(name, args), Some(open(page)));
        }
    }

    #[test]
    fn an_amount_nobody_said_is_no_answer() {
        let forex = |text: &str, amount: &str| {
            let args = json!({ "currency": "USD", "amount": amount, "direction": "to_npr" });
            let made = understood(&request(text, &[]), |_, _| {
                Ok(calls(vec![call("get_forex", args.clone())]))
            });
            only(made.unwrap().parts)
        };
        let answer = |amount| {
            Some(Understood::Act(Meant::Shows(AssistantLook::Forex {
                currency: "USD".into(),
                amount,
                from_npr: false,
            })))
        };
        assert_eq!(forex("pachas dollar ko kati", "50"), answer(50.0));
        assert_eq!(forex("dollar ko kati", "1"), answer(1.0));
        let page = Some(Understood::Act(open(FOREX)));
        assert_eq!(forex("pachas dollar ko kati", "55"), page);
        assert_eq!(forex("fiftee dollar ko kati", "15"), page);
    }

    #[test]
    fn news_is_of_a_newsroom_there_is() {
        let news = |args| meant(&call("latest_news", args), &request("", &[]));
        for (name, source) in [
            ("government", NewsSource::NepalGovernment),
            ("onlinekhabar_english", NewsSource::OnlineKhabarEnglish),
            ("kantipur", NewsSource::Kantipur),
        ] {
            assert_eq!(
                news(json!({ "source": name })),
                Some(Meant::Shows(AssistantLook::News {
                    source: Some(source),
                    about: None,
                }))
            );
        }
        // The papers the user follows are the page's to show.
        assert_eq!(news(json!({ "source": "mine" })), Some(open("/news")));
    }

    #[test]
    fn a_word_heard_wrong_is_put_right_where_the_model_is_nearly_certain() {
        let run = |sure: Option<f64>, name: &str, args: Value| {
            let right = Said {
                sure,
                ..calls(vec![call(name, args)])
            };
            shown_first(understood(
                &request("आज कति गति हो", &[]),
                |text, shown| {
                    assert_ne!(shown, Shown::AllAndOneIsRight, "“none” isn't guessed at");
                    Ok(match shown {
                        Shown::AllAndHowSure if text == "आज कति गते हो" => {
                            right.clone()
                        }
                        _ => Said {
                            word: "none".into(),
                            ..Said::default()
                        },
                    })
                },
            ))
        };
        let today = || json!({ "date": "आज = today" });
        assert!(matches!(
            run(Some(0.86), "day_info", today()),
            Understood::Act(Meant::Day { date }) if date == TODAY
        ));
        for sure in [Some(0.6), None] {
            assert_eq!(run(sure, "day_info", today()), Understood::Beyond);
        }
        let save = json!({ "title": "गते", "date": "आज = today" });
        assert_eq!(run(Some(0.99), "add_plan", save), Understood::Beyond);
        let page = run(Some(0.99), "list_jobs", json!({}));
        assert!(matches!(
            page,
            Understood::Perhaps(Meant::OpenScreen { .. })
        ));
    }

    /// The words the model makes nothing of in English letters, once more in
    /// Devanagari.
    #[test]
    fn a_request_it_makes_nothing_of_is_asked_again_in_devanagari() {
        let nothing = |word: &str| Said {
            calls: Vec::new(),
            word: word.to_owned(),
            sure: None,
        };
        let add = || {
            calls(vec![call(
                "add_plan",
                json!({ "title": "मिटिङ", "date": "भोलि = tomorrow" }),
            )])
        };
        let run = |text: &str, first: Said, second: Said| {
            let mut asked = Vec::new();
            let got = understood(&request(text, &doctor()), |text, shown| {
                match shown {
                    Shown::AllAndOneIsRight => return Ok(add()),
                    Shown::AllAndHowSure => return Ok(Said::default()),
                    Shown::All | Shown::NothingSaved => {}
                }
                asked.push(text.to_owned());
                Ok([&first, &second][asked.len() - 1].clone())
            });
            (shown_first(got), asked)
        };
        let day = || calls(vec![call("day_info", json!({ "date": "भोलि = tomorrow" }))]);
        for word in ["unclear", "none"] {
            let (got, asked) = run("bholi kati gate ho", nothing(word), day());
            assert_eq!(got, Understood::Act(Meant::Day { date: poush(13) }));
            assert_eq!(asked, ["bholi kati gate ho", "भोलि कति गते हो"]);
        }
        // A change, which still has to be said yes to.
        assert!(matches!(
            run("bholi meeting", nothing("unclear"), add()).0,
            Understood::Act(Meant::SavePlan { .. })
        ));
        // But not to a plan that isn't there.
        let gone = || {
            calls(vec![call(
                "remove_item",
                json!({ "kind": "plan", "title": "मिटिङ" }),
            )])
        };
        assert_eq!(
            run("meeting hatau", nothing("unclear"), gone()).0,
            Understood::Unclear
        );
        // Not asked twice: already in Devanagari, understood, or two things.
        assert_eq!(run("भोलि कति गते", nothing("none"), day()).1.len(), 1);
        assert_eq!(run("bholi", add(), day()).1.len(), 1);
        assert_eq!(run("bholi", nothing("several"), day()).1.len(), 1);
    }

    #[test]
    fn the_new_day_of_a_plan_can_stand_where_its_old_one_belongs() {
        let on = |day: &str| {
            let args = json!({ "title": "doctor", "date": day });
            let doctor = doctor();
            meant(
                &call("change_plan", args),
                &request("doctor bholi 20 gate", &doctor),
            )
        };
        assert_eq!(
            on("bholi = tomorrow"),
            Some(Meant::MovePlan {
                title: "doctor".into(),
                put: Put::on(MoveTo::On(poush(13)), NOON),
            })
        );
        // The day it is on: where to is still to be said.
        let see = Some(Meant::SeePlan {
            title: Some("doctor".into()),
        });
        assert_eq!(on("20 gate = BS day 20"), see);
    }

    #[test]
    fn a_contact_keeps_the_word_the_model_left_out() {
        for (text, name, said) in [
            ("bir hospital ko number", "Hospital", Some("bir Hospital")),
            ("वीर अस्पतालको नम्बर", "अस्पताल", Some("वीर अस्पताल")),
            ("fire brigade ko number", "Fire Brigade", None),
            ("प्रहरीको नम्बर", "Police", None),
        ] {
            assert_eq!(with_the_word_before(text, name).as_deref(), said, "{text}");
        }
    }

    #[test]
    fn a_page_is_opened_on_the_part_that_was_meant() {
        for (name, args, route) in [
            ("get_price", json!({ "item": "tomato" }), VEGETABLES),
            ("get_price", json!({ "item": "bitcoin" }), CRYPTO),
            (
                "open_screen",
                json!({ "screen": "day", "date": "bholi = tomorrow" }),
                "/day?y=2083&m=9&d=13",
            ),
            (
                "open_screen",
                json!({ "screen": "calendar", "date": "bholi = BS 2084-01" }),
                "/?y=2084&m=1",
            ),
            ("world_time", json!({ "city": "mine" }), "/tools?tab=clock"),
        ] {
            // By itself it opens only where the page is what was asked for.
            let page = Meant::OpenScreen {
                route: route.to_owned(),
                asked: name == "open_screen",
            };
            assert_eq!(one("bholi", name, args.clone()), Some(page), "{args}");
        }
    }

    #[test]
    fn what_sajilo_knows_is_answered_without_opening_a_page() {
        let shown = |name: &str, args: Value| match one("bholi", name, args) {
            Some(Meant::Shows(look)) => Some(look),
            _ => None,
        };
        assert_eq!(shown("nepse_index", json!({})), Some(AssistantLook::Nepse));
        assert_eq!(
            shown("get_price", json!({ "item": "petrol" })),
            Some(AssistantLook::Fuel { fuel: Fuel::Petrol })
        );
        assert_eq!(
            shown(
                "get_price",
                json!({ "item": "silver", "quantity": "2", "unit": "kg" })
            ),
            Some(AssistantLook::Metal {
                metal: Metal::Silver,
                amount: 2000.0,
                unit: AssistantWeight::Gram,
            })
        );
        assert_eq!(
            shown("my_plans", json!({ "date": "bholi = tomorrow" })),
            Some(AssistantLook::Plans {
                date: Some(poush(13))
            })
        );
        // A place without weather is said to be one, not swapped for home.
        let Some(AssistantLook::Weather { asked, place, on }) =
            shown("get_weather", json!({ "place": "Atlantis" }))
        else {
            panic!("the weather was asked for");
        };
        assert_eq!(
            (asked.as_deref(), place, on),
            (Some("Atlantis"), None, None)
        );
    }
}
