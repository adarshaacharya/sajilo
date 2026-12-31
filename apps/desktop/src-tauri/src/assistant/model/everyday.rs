//! Everyday questions, from the user's words to what the window would show.
//!
//! What the real model said to each is kept in `fixtures/assistant/`, so the
//! ordinary tests can check everything after the model without having it. To
//! ask the real one again, after changing the model, its instructions or the
//! list of questions:
//!
//! ```sh
//! SAJILO_ASSISTANT_SERVER=… SAJILO_ASSISTANT_MODEL=… \
//! cargo test -p sajilo-desktop ask_the_real_model -- --ignored --nocapture
//! ```
//!
//! With `SAJILO_ASSISTANT_LIST=deeds` it is asked only the lists whose names
//! begin so.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::PathBuf;

use chrono::DateTime;
use sajilo_api::assistant::{
    AssistantAction, AssistantBill, AssistantChange, AssistantDeed, AssistantLook, AssistantMove,
    AssistantReply, AssistantSetting, AssistantValue, AssistantVolume,
};
use sajilo_core::NepaliDate;
use sajilo_core::calendar::bikram_sambat::gregorian_date_from;
use sajilo_core::figures::in_figures;
use sajilo_core::planner::{DayPlan, PlanTime, Recurrence};
use sajilo_providers::ratopati;
use serde_json::{Map, Value, json};

use super::asking::{Said, Shown};
use super::{Model, reading};
use crate::assistant::own::{Named, Own};
use crate::assistant::steps::Call;
use crate::assistant::{Engine, Request, Result, meant};
use crate::commands::radio;

/// A Tuesday.
pub(super) const TODAY: NepaliDate = NepaliDate {
    year: 2083,
    month: 9,
    day: 14,
};
pub(super) const NOW: PlanTime = PlanTime { hour: 9, minute: 0 };

pub(super) fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/assistant")
        .join(name)
}

struct Question {
    text: String,
    expected: String,
    /// What comes out instead for now, where the model gets it wrong.
    for_now: Option<String>,
}

/// The questions, and what the model said to them. The second list was
/// written to measure a change that was made without looking at it, the third
/// to see that nothing is made of nothing, and two each for saving a number,
/// changing Sajilo itself, and what is done at once or by a price. Of each two
/// the second was written before it was tried, and nothing was fitted to it.
/// One is for numbers said in words, and one is what the site's page asks. The
/// last two are for plans put on another time, or on another day and time, with
/// the plans of [`more_plans`].
const LISTS: [(&str, &str); 13] = [
    ("everyday.tsv", "everyday-said.json"),
    ("everyday-new.tsv", "everyday-new-said.json"),
    ("everyday-bare.tsv", "everyday-bare-said.json"),
    ("numbers.tsv", "numbers-said.json"),
    ("numbers-new.tsv", "numbers-new-said.json"),
    ("settings.tsv", "settings-said.json"),
    ("settings-new.tsv", "settings-new-said.json"),
    ("deeds.tsv", "deeds-said.json"),
    ("deeds-new.tsv", "deeds-new-said.json"),
    ("spoken-numbers.tsv", "spoken-numbers-said.json"),
    ("page.tsv", "page-said.json"),
    ("plan-times.tsv", "plan-times-said.json"),
    ("plan-times-new.tsv", "plan-times-new-said.json"),
];

fn plans_beside(list: &str) -> Vec<DayPlan> {
    if list.starts_with("plan-times") {
        more_plans()
    } else {
        plans()
    }
}

fn questions(list: &str) -> Vec<Question> {
    std::fs::read_to_string(fixture(list))
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .map(|line| {
            let mut parts = line.split('\t').map(str::to_owned);
            Question {
                text: parts.next().unwrap(),
                expected: parts.next().expect("a question, a tab, an answer"),
                for_now: parts.next(),
            }
        })
        .collect()
}

pub(super) fn plans() -> Vec<DayPlan> {
    vec![DayPlan {
        id: "1".into(),
        date: NepaliDate { day: 20, ..TODAY },
        title: "Dentist".into(),
        created_at: DateTime::UNIX_EPOCH,
        time: Some(NOW),
        recurrence: Recurrence::None,
        reminder: None,
        note: String::new(),
        done: BTreeSet::new(),
    }]
}

fn more_plans() -> Vec<DayPlan> {
    let plan = |id: &str, title: &str, day, hour, recurrence| DayPlan {
        id: id.into(),
        title: title.into(),
        date: NepaliDate { day, ..TODAY },
        time: Some(PlanTime { hour, minute: 0 }),
        recurrence,
        ..plans().remove(0)
    };
    vec![
        plan("1", "Dentist", 20, 9, Recurrence::None),
        plan("2", "Phone ama", 16, 17, Recurrence::None),
        plan("3", "Meeting", 15, 10, Recurrence::None),
        plan("4", "Interview", 17, 12, Recurrence::None),
        plan("5", "Yoga", 14, 7, Recurrence::Daily),
    ]
}

/// Every station of the directory, as it was when it was recorded.
fn stations() -> Vec<Named> {
    let page = std::fs::read_to_string(fixture("../ratopati/radio.html")).unwrap();
    let directory = ratopati::parse_directory(&page, DateTime::UNIX_EPOCH).unwrap();
    radio::named(directory.stations)
}

/// All of it after the model, whose answers come from `ask`.
fn outcome(
    question: &str,
    plans: &[DayPlan],
    ask: impl FnMut(&str, Shown) -> Result<Said>,
) -> String {
    let own = Own {
        stations: stations(),
        ..Own::default()
    };
    let request = Request {
        text: question,
        today: TODAY,
        time: NOW,
        plans,
    };
    match reading::understood(&request, ask) {
        Ok(made) => {
            let saved = meant::Saved {
                plans,
                own: Some(&own),
                ..meant::Saved::default()
            };
            let all: Vec<String> = made
                .parts
                .into_iter()
                .map(|part| in_short(&meant::checked(part.understood, saved, TODAY)))
                .collect();
            all.join(", then ")
        }
        Err(error) => format!("failed: {error}"),
    }
}

pub(super) fn in_short(reply: &AssistantReply) -> String {
    match reply {
        AssistantReply::Act { action, .. } => match action {
            AssistantAction::Look { look } => look_in_short(look),
            AssistantAction::Do { deed } => deed_in_short(deed),
            AssistantAction::Change { change } => match change {
                AssistantChange::SavePlan { plan, .. } => {
                    let time = plan
                        .time
                        .map(|time| format!(" {:02}:{:02}", time.hour, time.minute))
                        .unwrap_or_default();
                    format!("plan {}{time}", days_from_today(plan.date))
                }
                AssistantChange::MovePlan { moving } => move_in_short(moving),
                AssistantChange::RemovePlan { plan } => format!("remove {}", plan.title),
                AssistantChange::TickPlan { plan } => format!("tick {}", plan.title),
                AssistantChange::AddNote { .. } => "note".into(),
                AssistantChange::SaveNumber { number, .. } => {
                    let bare = number.number.to_lowercase();
                    let bare = bare.replace(|c: char| !c.is_alphanumeric(), "");
                    format!("keep {:?} {bare}", number.document)
                }
                AssistantChange::PayBill { bill } => format!("paid {}", bill.title),
                AssistantChange::LogWater { glasses, .. } => format!("drank {glasses}"),
                AssistantChange::ChangeSetting { setting, check } => {
                    let check = if *check { ", to check" } else { "" };
                    format!("{}{check}", setting_in_short(setting))
                }
                AssistantChange::SetPriceAlert { alert, check } => {
                    let check = if *check { ", to check" } else { "" };
                    let (item, price) = (alert.item.key(), alert.price);
                    format!("alert {item} {:?} {price}{check}", alert.direction)
                }
                AssistantChange::ResetStopwatch => "stopwatch Reset".into(),
            },
        },
        AssistantReply::Together { looks } => {
            let all: Vec<String> = looks.iter().map(look_in_short).collect();
            all.join(" and ")
        }
        AssistantReply::Perhaps { look } => format!("perhaps {}", look_in_short(look)),
        AssistantReply::Unsure { choices } => {
            let changes: Vec<String> = choices
                .iter()
                .filter(|action| matches!(action, AssistantAction::Change { .. }))
                .map(|action| {
                    in_short(&AssistantReply::Act {
                        action: action.clone(),
                        missing: None,
                    })
                })
                .collect();
            if changes.len() == choices.len() {
                format!("asks: {}?", changes.join(", or "))
            } else {
                format!("asks which of {}", choices.len())
            }
        }
        AssistantReply::NoPlan { .. } => "no such plan".into(),
        AssistantReply::Several => "one at a time".into(),
        AssistantReply::Help => "help".into(),
        // Two ways of saying so, and nothing happens in either.
        AssistantReply::Unclear | AssistantReply::Beyond => "nothing".into(),
    }
}

/// `move Dentist +2 at 10:00`: the day only where it is another, and then the
/// time only where it is.
fn move_in_short(moving: &AssistantMove) -> String {
    let places: Vec<String> = moving
        .days
        .iter()
        .map(|to| {
            let day = (to.date != moving.date).then(|| days_from_today(to.date));
            let time = to.time.filter(|_| to.time != moving.time);
            let time = time.map(|time| format!("at {:02}:{:02}", time.hour, time.minute));
            day.into_iter().chain(time).collect::<Vec<_>>().join(" ")
        })
        .collect();
    format!("move {} {}", moving.title, places.join(" / "))
}

fn deed_in_short(deed: &AssistantDeed) -> String {
    match deed {
        AssistantDeed::PlayRadio { slug, .. } => format!("play {slug}"),
        AssistantDeed::StopRadio => "stop radio".into(),
        AssistantDeed::RadioVolume { volume } => match volume {
            AssistantVolume::To { percent } => format!("volume {percent}"),
            other => format!("volume {other:?}"),
        },
        AssistantDeed::Stopwatch { action } => format!("stopwatch {action:?}"),
    }
}

fn look_in_short(look: &AssistantLook) -> String {
    match look {
        AssistantLook::WorldTime { place, found } => match found.as_slice() {
            [] => format!("no clock for {place}"),
            [first, ..] => format!("time {}", first.time_zone),
        },
        AssistantLook::Day { date } => format!("day {}", days_from_today(*date)),
        AssistantLook::Festival { .. } => "festival".into(),
        AssistantLook::Bill { bill } => match bill {
            Some(AssistantBill::Electricity) => "bill electricity".into(),
            Some(AssistantBill::Internet) => "bill internet".into(),
            None => "bill".into(),
        },
        AssistantLook::Nepse => "nepse".into(),
        AssistantLook::Share { company } => format!("share {company}"),
        AssistantLook::Metal {
            metal,
            amount,
            unit,
        } => format!("{metal:?} {amount} {unit:?}"),
        AssistantLook::Fuel { fuel } => format!("{fuel:?}"),
        AssistantLook::Forex {
            currency,
            amount,
            from_npr,
        } => {
            let from = if *from_npr { "NPR to " } else { "" };
            format!("{amount} {from}{currency}")
        }
        AssistantLook::Weather { asked, place, on } => {
            let place = match (place, asked) {
                (Some(place), _) => format!(" {}", place.id),
                (None, Some(asked)) => format!(" of {asked}, which isn't known"),
                (None, None) => String::new(),
            };
            let on = on.map(|on| format!(" on {}", gregorian_date_from(on).unwrap()));
            format!("weather{place}{}", on.unwrap_or_default())
        }
        AssistantLook::Rashifal { sign, period } => {
            let sign = sign.map(|sign| format!(" {sign:?}")).unwrap_or_default();
            format!("rashifal{sign} {period:?}")
        }
        AssistantLook::NextHoliday => "next holiday".into(),
        AssistantLook::Plans { date } => {
            let date = date.map(|date| format!(" {}", days_from_today(date)));
            format!("plans{}", date.unwrap_or_default())
        }
        AssistantLook::Contact { name, website, .. } => {
            let what = if *website { "site" } else { "number" };
            format!("{what} {}", name.to_lowercase())
        }
        AssistantLook::News { source, about } => match (source, about) {
            (Some(source), _) => format!("news {}", source.key()),
            (None, Some(about)) => format!("news about {about}"),
            (None, None) => "news".into(),
        },
        AssistantLook::Numbers { found } => format!("numbers {}", found.len()),
        AssistantLook::Water => "water today".into(),
        AssistantLook::Land { worth, to, .. } => format!("{worth} {to:?}"),
        AssistantLook::Weight { worth, to, .. } => format!("{worth} {to:?}"),
        AssistantLook::Vat { added, total, .. } => format!("vat {added} {total}"),
        AssistantLook::Interest {
            interest, years, ..
        } => format!("interest {interest} in {years}"),
        AssistantLook::OpenScreen { route, .. } => format!("page {route}"),
        AssistantLook::Already { setting, .. } => format!("already {}", setting_in_short(setting)),
    }
}

/// `set theme=light`, `tab /radio=Bar`, `pin NABIL`.
fn setting_in_short(setting: &AssistantSetting) -> String {
    let time = |time: &PlanTime| format!("{:02}:{:02}", time.hour, time.minute);
    match setting {
        AssistantSetting::Set { name, to, .. } => {
            let to = match to {
                AssistantValue::Switch { on } => if *on { "on" } else { "off" }.to_owned(),
                AssistantValue::Choice { choice } => choice.clone(),
                AssistantValue::Hours { from, to } => format!("{}-{}", time(from), time(to)),
                AssistantValue::At { at } => time(at),
                AssistantValue::Water { ml } => format!("{ml} ml"),
                AssistantValue::Place { id, .. } => id.clone(),
                AssistantValue::Sign { sign } => format!("{sign:?}"),
            };
            format!("set {name:?}={to}")
        }
        AssistantSetting::Tab { route, to, .. } => format!("tab {route}={to:?}"),
        AssistantSetting::Pin { id, pin, .. } => {
            format!("{} {id}", if *pin { "pin" } else { "unpin" })
        }
    }
}

fn days_from_today(date: NepaliDate) -> String {
    let day = |date| gregorian_date_from(date).unwrap();
    match (day(date) - day(TODAY)).num_days() {
        0 => "today".into(),
        days => format!("{days:+}"),
    }
}

/// Which of the times it was asked: see [`reading::understood`].
fn which(question: &str, text: &str, shown: Shown) -> String {
    let which = match shown {
        Shown::AllAndHowSure => return format!("sounding like {text}"),
        Shown::NothingSaved => "without the saved",
        Shown::AllAndOneIsRight => "the closest",
        Shown::All if text == question || text == in_figures(question) => "first",
        Shown::All => "in Devanagari",
    };
    which.to_owned()
}

fn from_json(said: &Value) -> Said {
    Said {
        calls: said["calls"]
            .as_array()
            .unwrap()
            .iter()
            .map(|call| Call {
                name: call["name"].as_str().unwrap().to_owned(),
                args: call["args"].as_object().unwrap().clone(),
            })
            .collect(),
        word: said["word"].as_str().unwrap().to_owned(),
        sure: said["sure"].as_f64(),
    }
}

fn to_json(said: &Said) -> Value {
    let calls: Vec<Value> = said
        .calls
        .iter()
        .map(|call| json!({ "name": call.name, "args": call.args }))
        .collect();
    let mut said_so = json!({ "calls": calls, "word": said.word });
    if let Some(sure) = said.sure {
        said_so["sure"] = json!((sure * 1000.0).round() / 1000.0);
    }
    said_so
}

/// What the window offers to ask is in the list, so it is known to work.
#[test]
fn every_example_the_window_offers_is_checked() {
    let questions = questions("everyday.tsv");
    for language in ["en", "ne"] {
        let path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../src/i18n/{language}.json"));
        let words: BTreeMap<String, String> =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let examples = words
            .iter()
            .filter(|(name, _)| name.starts_with("assistant.example-"));
        assert!(examples.clone().count() >= 4);
        for (name, example) in examples {
            assert!(
                questions
                    .iter()
                    .any(|question| question.text == *example && question.for_now.is_none()),
                "{name} in {language}.json, “{example}”, isn't in everyday.tsv as one that works"
            );
        }
    }
}

/// Everything after the model, with what it really said.
#[test]
fn what_the_model_said_comes_to_the_right_thing() {
    let mut wrong = Vec::new();
    for (list, said) in LISTS {
        let said: Value =
            serde_json::from_str(&std::fs::read_to_string(fixture(said)).unwrap()).unwrap();
        let plans = plans_beside(list);
        for question in questions(list) {
            let came_to = outcome(&question.text, &plans, |text, shown| {
                let which = which(&question.text, text, shown);
                let answer = &said[&question.text][&which];
                // Until the lists are asked again with it.
                if matches!(shown, Shown::AllAndOneIsRight | Shown::AllAndHowSure)
                    && answer.is_null()
                {
                    return Ok(Said::default());
                }
                assert!(
                    answer.is_object(),
                    "“{}” was never asked “{which}”: ask the real model again",
                    question.text
                );
                Ok(from_json(answer))
            });
            let expected = question.for_now.as_ref().unwrap_or(&question.expected);
            if came_to != *expected {
                wrong.push(format!("“{}”: {came_to}, not {expected}", question.text));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
#[ignore = "needs the real model; writes down what it said"]
fn ask_the_real_model() {
    let model = Model::here().expect("SAJILO_ASSISTANT_SERVER and SAJILO_ASSISTANT_MODEL");
    let only = std::env::var("SAJILO_ASSISTANT_LIST").unwrap_or_default();
    for (list, file) in LISTS.iter().filter(|(list, _)| list.starts_with(&only)) {
        ask_all(&model, list, file);
    }
    model.rest();
}

fn ask_all(model: &Model, list: &str, file: &str) {
    let (mut right, mut table) = (0, String::new());
    let mut recorded = BTreeMap::new();
    let (questions, plans) = (questions(list), plans_beside(list));
    for question in &questions {
        let mut said = Map::new();
        let came_to = outcome(&question.text, &plans, |text, shown| {
            let answer = model.ask(text, &[], shown)?;
            let which = which(&question.text, text, shown);
            said.insert(which, to_json(&answer));
            Ok(answer)
        });
        let fine = came_to == question.expected;
        right += usize::from(fine);
        let mark = if fine { "ok   " } else { "WRONG" };
        let _ = writeln!(table, "{mark} {}\n        {came_to}", question.text);
        if !fine {
            let _ = writeln!(
                table,
                "        wanted: {}\n        said: {}",
                question.expected,
                Value::Object(said.clone())
            );
        }
        recorded.insert(question.text.clone(), Value::Object(said));
    }
    std::fs::write(
        fixture(file),
        serde_json::to_string_pretty(&recorded).unwrap() + "\n",
    )
    .unwrap();
    println!("{table}\n{list}: {right} of {} right", questions.len());
}

/// For what a listening model wrote: `texts.json` in the folder is a list of
/// texts, and what each comes to is added to `came.json` beside it.
#[test]
#[ignore = "needs the real model and a folder of texts"]
fn ask_the_real_model_what_was_heard() {
    let folder = PathBuf::from(std::env::var_os("SAJILO_ASSISTANT_HEARD").expect("a folder"));
    let read = |name| std::fs::read_to_string(folder.join(name));
    let texts: Vec<String> = serde_json::from_str(&read("texts.json").unwrap()).unwrap();
    let mut came: BTreeMap<String, String> = read("came.json")
        .map(|came| serde_json::from_str(&came).unwrap())
        .unwrap_or_default();
    let model = Model::here().expect("SAJILO_ASSISTANT_SERVER and SAJILO_ASSISTANT_MODEL");
    for text in texts {
        let came_to = outcome(&text, &plans(), |text, shown| model.ask(text, &[], shown));
        came.insert(text, came_to);
    }
    model.rest();
    std::fs::write(
        folder.join("came.json"),
        serde_json::to_string_pretty(&came).unwrap(),
    )
    .unwrap();
}

/// What the page about the assistant on the site can be asked: the questions of
/// `apps/showcase/src/ask/questions.txt`, each with the reply the window gets
/// for it, into the file beside it. Every one has to be on a list here, and
/// come out right.
///
/// ```sh
/// cargo test -p sajilo-desktop record_the_replies -- --ignored
/// ```
#[test]
#[ignore = "writes the recording for the site"]
fn record_the_replies() {
    let site = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../showcase/src/ask");
    let asked = std::fs::read_to_string(site.join("questions.txt")).unwrap();
    let asked: Vec<&str> = asked.lines().collect();
    let mut replies = BTreeMap::new();
    let plans = plans();
    let own = Own {
        stations: stations(),
        ..Own::default()
    };
    let saved = meant::Saved {
        plans: &plans,
        own: Some(&own),
        ..meant::Saved::default()
    };
    for (list, said) in LISTS {
        let said: Value =
            serde_json::from_str(&std::fs::read_to_string(fixture(said)).unwrap()).unwrap();
        for question in questions(list) {
            if question.for_now.is_some() || !asked.contains(&question.text.as_str()) {
                continue;
            }
            let request = Request {
                text: &question.text,
                today: TODAY,
                time: NOW,
                plans: &plans,
            };
            let made = reading::understood(&request, |text, shown| {
                let answer = &said[&question.text][&which(&question.text, text, shown)];
                Ok(if answer.is_null() {
                    Said::default()
                } else {
                    from_json(answer)
                })
            })
            .unwrap();
            let parts: Vec<_> = made
                .parts
                .into_iter()
                .map(|part| meant::checked(part.understood, saved, TODAY))
                .collect();
            let short: Vec<_> = parts.iter().map(in_short).collect();
            assert_eq!(
                short.join(", then "),
                question.expected,
                "{}",
                question.text
            );
            replies.insert(question.text.clone(), json!(parts));
        }
    }
    let missing: Vec<_> = asked
        .iter()
        .filter(|each| !replies.contains_key(**each))
        .collect();
    assert!(missing.is_empty(), "not on a list, or wrong: {missing:?}");
    let text = serde_json::to_string(&replies).unwrap() + "\n";
    std::fs::write(site.join("data/replies.json"), text).unwrap();
}
