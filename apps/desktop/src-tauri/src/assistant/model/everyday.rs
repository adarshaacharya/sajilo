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

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::PathBuf;

use chrono::DateTime;
use sajilo_api::assistant::{
    AssistantAction, AssistantBill, AssistantChange, AssistantLook, AssistantReply,
};
use sajilo_core::NepaliDate;
use sajilo_core::calendar::bikram_sambat::gregorian_date_from;
use sajilo_core::planner::{DayPlan, PlanTime, Recurrence};
use serde_json::{Map, Value, json};

use super::asking::{Call, Said, Shown};
use super::{Model, reading};
use crate::assistant::{Engine, Request, Result, meant};

/// A Tuesday.
const TODAY: NepaliDate = NepaliDate {
    year: 2083,
    month: 9,
    day: 14,
};
const NOW: PlanTime = PlanTime { hour: 9, minute: 0 };

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/assistant")
        .join(name)
}

struct Question {
    text: String,
    expected: String,
}

fn questions() -> Vec<Question> {
    std::fs::read_to_string(fixture("everyday.tsv"))
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .map(|line| {
            let (text, expected) = line.split_once('\t').expect("a question, a tab, an answer");
            Question {
                text: text.to_owned(),
                expected: expected.to_owned(),
            }
        })
        .collect()
}

fn plans() -> Vec<DayPlan> {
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

/// All of it after the model, whose answers come from `ask`.
fn outcome(question: &str, ask: impl FnMut(Shown) -> Result<Said>) -> String {
    let plans = plans();
    let request = Request {
        text: question,
        today: TODAY,
        time: NOW,
        plans: &plans,
    };
    match reading::understood(&request, ask) {
        Ok(understood) => in_short(&meant::checked(understood, &plans, TODAY)),
        Err(error) => format!("failed: {error}"),
    }
}

fn in_short(reply: &AssistantReply) -> String {
    match reply {
        AssistantReply::Act { action, .. } => match action {
            AssistantAction::Look { look } => look_in_short(look),
            AssistantAction::Change { change } => match change {
                AssistantChange::SavePlan { plan, .. } => {
                    let time = plan
                        .time
                        .map(|time| format!(" {:02}:{:02}", time.hour, time.minute))
                        .unwrap_or_default();
                    format!("plan {}{time}", days_from_today(plan.date))
                }
                AssistantChange::MovePlan { .. } => "move".into(),
            },
        },
        AssistantReply::Together { looks } => {
            let all: Vec<String> = looks.iter().map(look_in_short).collect();
            all.join(" and ")
        }
        AssistantReply::Unsure { choices } => format!("asks which of {}", choices.len()),
        AssistantReply::NoPlan { .. } => "no such plan".into(),
        AssistantReply::Several => "one at a time".into(),
        AssistantReply::Help => "help".into(),
        AssistantReply::Unclear => "not understood".into(),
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
        AssistantLook::OpenScreen { route } => format!("page {route}"),
    }
}

fn days_from_today(date: NepaliDate) -> String {
    let day = |date| gregorian_date_from(date).unwrap();
    match (day(date) - day(TODAY)).num_days() {
        0 => "today".into(),
        days => format!("{days:+}"),
    }
}

const fn shown_as(shown: Shown) -> &'static str {
    match shown {
        Shown::All => "first",
        Shown::NothingSaved => "second",
    }
}

fn to_json(said: &Said) -> Value {
    let calls: Vec<Value> = said
        .calls
        .iter()
        .map(|call| json!({ "name": call.name, "args": call.args }))
        .collect();
    json!({ "calls": calls, "word": said.word })
}

/// What the window offers to ask is in the list, so it is known to work.
#[test]
fn every_example_the_window_offers_is_checked() {
    let questions = questions();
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
                questions.iter().any(|question| question.text == *example),
                "{name} in {language}.json, “{example}”, is not in everyday.tsv"
            );
        }
    }
}

#[test]
#[ignore = "needs the real model; writes down what it said"]
fn ask_the_real_model() {
    let model = Model::from_env().expect("SAJILO_ASSISTANT_SERVER and SAJILO_ASSISTANT_MODEL");
    let (mut right, mut table) = (0, String::new());
    let mut recorded = BTreeMap::new();
    let questions = questions();
    for question in &questions {
        let mut said = Map::new();
        let came_to = outcome(&question.text, |shown| {
            let answer = model.ask(&question.text, shown)?;
            said.insert(shown_as(shown).to_owned(), to_json(&answer));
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
    model.rest();
    std::fs::write(
        fixture("everyday-said.json"),
        serde_json::to_string_pretty(&recorded).unwrap() + "\n",
    )
    .unwrap();
    println!("{table}\n{right} of {} right", questions.len());
}
