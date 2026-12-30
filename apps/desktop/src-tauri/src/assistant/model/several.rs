//! Several things in one request, with the real model:
//!
//! ```sh
//! SAJILO_ASSISTANT_SERVER=… SAJILO_ASSISTANT_MODEL=… \
//! cargo test -p sajilo-desktop go_through_several -- --ignored --nocapture
//! ```
//!
//! What each action finds is made up here, in the words the window uses. The
//! user says yes to every change.

use sajilo_api::assistant::{AssistantAction, AssistantChange, AssistantReply};
use sajilo_core::planner::DayPlan;
use serde_json::Value;

use super::Model;
use super::everyday::{NOW, TODAY, fixture, in_short, plans};
use crate::assistant::steps::Steps;
use crate::assistant::{Engine, Request, Result, meant};

const FOUND: [(&str, &str); 12] = [
    ("day", r#"{"date": "BS 2083-09-14", "day_off": false}"#),
    (
        "weather",
        r#"{"degrees": 11, "high": 18, "low": 4, "sky": "rain"}"#,
    ),
    ("time", r#"{"time": "06:15"}"#),
    ("nepse", r#"{"index": 2745.31, "change": "+0.4%"}"#),
    ("news", r#"{"items": [{"title": "नयाँ बस सेवा सुरु"}]}"#),
    (
        "number",
        r#"{"items": [{"name": "Nepal Police", "phone": "100"}]}"#,
    ),
    ("Petrol", r#"{"item": "Petrol", "price": "Rs 172"}"#),
    (
        "bill",
        r#"{"service": "electricity", "amount": "Rs 1,840", "due": "BS 2083-09-20"}"#,
    ),
    (
        "next holiday",
        r#"{"title": "Tamu Lhosar", "date": "BS 2083-09-16"}"#,
    ),
    (
        "festival",
        r#"{"title": "Maha Shivaratri", "date": "BS 2083-11-22"}"#,
    ),
    ("water today", r#"{"water": "1.0 litres"}"#),
    ("no such plan", r#"{"error": "there is no such plan"}"#),
];
const DONE: &str = r#"{"ok": true}"#;

fn request<'a>(text: &'a str, plans: &'a [DayPlan]) -> Request<'a> {
    Request {
        text,
        today: TODAY,
        time: NOW,
        plans,
    }
}

/// What the window would show, step by step.
fn went_through(model: &Model, text: &str) -> Result<(Vec<AssistantReply>, Vec<String>)> {
    let plans = plans();
    let saved = meant::Saved {
        plans: &plans,
        notes: &[],
        bills: &[],
    };
    let mut steps = Steps::new(model.understand(&request(text, &plans))?);
    let mut shown = Vec::new();
    while let Some(next) = steps.next_part() {
        let reply = meant::checked(next, saved, TODAY);
        let short = in_short(&reply);
        let found = FOUND.iter().find(|(name, _)| short.starts_with(name));
        let result = found.map_or(DONE, |(_, result)| result);
        shown.push(reply);
        // One for each action; those of one kind find the same here.
        steps.came_to(vec![result.to_owned(); 4]);
        if steps.goes_on() {
            let words = steps.text().to_owned();
            let more = model.go_on(&request(&words, &plans), steps.done())?;
            steps.add(more);
        }
    }
    let named = steps.done().iter().flat_map(|step| &step.calls);
    let named = named.map(|call| format!("{} {}", call.name, Value::Object(call.args.clone())));
    Ok((shown, named.collect()))
}

/// What would be written down, which the short form leaves out, and what the
/// card asks to look at twice.
fn words(reply: &AssistantReply) -> Option<String> {
    let AssistantReply::Act {
        action: AssistantAction::Change { change },
        ..
    } = reply
    else {
        return None;
    };
    match change {
        AssistantChange::AddNote { text, .. } => Some(text.clone()),
        AssistantChange::SavePlan { plan, check } => {
            Some(format!("{}, is this right: {check:?}", plan.title))
        }
        _ => None,
    }
}

#[test]
#[ignore = "needs the real model"]
fn go_through_several() {
    let model = Model::from_env().expect("SAJILO_ASSISTANT_SERVER and SAJILO_ASSISTANT_MODEL");
    let list = std::fs::read_to_string(fixture("several.tsv")).unwrap();
    let (mut right, mut all) = (0, 0);
    for line in list.lines().filter(|line| !line.starts_with('#')) {
        let (text, expected) = line.split_once('\t').expect("a request, a tab, what comes");
        let (shown, named) = went_through(&model, text).unwrap();
        let came_to: Vec<_> = shown.iter().map(in_short).collect();
        let came_to = came_to.join(" > ");
        let fine = came_to == expected;
        all += 1;
        right += usize::from(fine);
        println!(
            "{} {text}\n      {came_to}  {:?}",
            if fine { "ok   " } else { "WRONG" },
            shown.iter().filter_map(words).collect::<Vec<_>>()
        );
        if !fine {
            println!("      wanted: {expected}");
            for call in named {
                println!("      named: {call}");
            }
        }
    }
    println!("{right} of {all} right");
    model.rest();
}
