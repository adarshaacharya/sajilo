use super::*;

const TOOLS: &str = include_str!("../../../../data/assistant/tools.json");
const PRIVATE_SEEN: &str = include_str!("../../../../fixtures/assistant/private.tsv");
const PRIVATE_NEW: &str = include_str!("../../../../fixtures/assistant/private-new.tsv");

/// About the person's own plans, papers and money.
const KEPT: [&str; 16] = [
    "add_plan",
    "change_plan",
    "my_plans",
    "remove_item",
    "mark_done",
    "add_note",
    "find_note",
    "find_document",
    "save_number",
    "find_contact",
    "get_bill",
    "ipo_result",
    "my_shares",
    "record_trade",
    "follow_item",
    "set_price_alert",
];

fn rows(text: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split_once('\t').unwrap_or((line, "")))
}

fn held(question: &str) -> Option<Held> {
    shareable(question, &["help"], &[]).err()
}

/// The private questions on a list that would be sent.
fn through(list: &'static str, action: impl Fn(&'static str) -> Vec<&'static str>) -> Vec<String> {
    rows(list)
        .filter_map(|(question, came_to)| shareable(question, &action(came_to), &[]).ok())
        .collect()
}

fn as_taken(action: &'static str) -> Vec<&'static str> {
    if action == "none" {
        Vec::new()
    } else {
        vec![action]
    }
}

#[test]
fn every_action_is_decided() {
    let open = &lists().actions;
    let tools: Vec<serde_json::Value> = serde_json::from_str(TOOLS).unwrap();
    for tool in &tools {
        let name = tool["name"].as_str().unwrap();
        assert!(
            open.contains(name) != KEPT.contains(&name),
            "decide whether questions that come to {name} may be sent"
        );
    }
    assert_eq!(tools.len(), open.len() + KEPT.len());
}

#[test]
fn a_question_about_something_private_stays() {
    for action in KEPT {
        assert_eq!(shareable("aaja ko mausam", &[action], &[]), Err(Held::Kind));
    }
    let both = ["get_weather", "add_plan"];
    assert_eq!(shareable("aaja ko mausam", &both, &[]), Err(Held::Kind));
    let unheard_of = ["read_diary"];
    assert_eq!(
        shareable("aaja ko mausam", &unheard_of, &[]),
        Err(Held::Kind)
    );
}

#[test]
fn private_questions_stay() {
    assert_eq!(through(PRIVATE_SEEN, as_taken), Vec::<String>::new());
    // The one tells where someone is by asking for the weather there.
    assert_eq!(through(PRIVATE_NEW, as_taken).len(), 1);
}

/// The model takes a question for something else now and then.
#[test]
fn most_private_questions_stay_even_when_misunderstood() {
    let misunderstood = |_| vec!["help"];
    assert_eq!(through(PRIVATE_SEEN, misunderstood), Vec::<String>::new());
    let new = through(PRIVATE_NEW, misunderstood);
    assert!(new.len() <= 3, "{new:#?}");
}

#[test]
fn saved_numbers_and_passwords_stay_even_when_misunderstood() {
    for list in [
        include_str!("../../../../fixtures/assistant/numbers.tsv"),
        include_str!("../../../../fixtures/assistant/numbers-new.tsv"),
    ] {
        let saving = rows(list)
            .filter(|(_, answer)| answer.starts_with("keep"))
            .collect::<Vec<_>>();
        assert!(saving.len() > 8);
        for (question, _) in saving {
            assert!(held(question).is_some(), "{question}");
        }
    }
}

/// Or there is nothing to learn from.
#[test]
fn ordinary_questions_go_through() {
    for (list, at_least) in [
        (
            include_str!("../../../../fixtures/assistant/everyday.tsv"),
            80,
        ),
        (
            include_str!("../../../../fixtures/assistant/everyday-new.tsv"),
            58,
        ),
        (
            include_str!("../../../../fixtures/assistant/settings.tsv"),
            22,
        ),
    ] {
        let whole = rows(list)
            .filter(|(question, answer)| {
                let actions = if answer.starts_with("nothing") {
                    &[][..]
                } else {
                    &["help"]
                };
                shareable(question, actions, &[]).as_deref() == Ok(*question)
            })
            .count();
        assert!(whole >= at_least, "{whole} of {}", rows(list).count());
    }
}

#[test]
fn numbers_of_something_stay_however_they_are_said() {
    for question in [
        "9841000000 kasko ho",
        "९८४१-०००-००० कसको हो",
        "98 41 00 00 00",
        "nau aath char ek dui",
        "नौ आठ चार एक दुई",
        "nine eight four one",
        "9 8 four ek",
    ] {
        assert_eq!(held(question), Some(Held::Number), "{question}");
    }
    for question in [
        "2083 ko dashain",
        "1500 dollar kati ho",
        "ek tola sun",
        "10 20 rupaiya",
    ] {
        assert_eq!(held(question), None, "{question}");
    }
}

#[test]
fn addresses_stay() {
    for question in [
        "mail a.b@example.com",
        "example.com kholau",
        "https://example.com/a",
    ] {
        assert_eq!(held(question), Some(Held::Address), "{question}");
    }
    assert_eq!(held("aaja ko mausam. bholi ko pani"), None);
    assert_eq!(held("1.5 tola sun"), None);
}

#[test]
fn names_stay_in_both_scripts_and_other_spellings() {
    for question in [
        "sita ko rashifal",
        "sitalai kati bajyo",
        "सीताको राशिफल",
        "shreshtha ko rashifal",
    ] {
        assert_eq!(held(question), Some(Held::Name), "{question}");
    }
    for question in ["what is the weather", "parsi kun bar ho", "chandi ko price"] {
        assert_eq!(held(question), None, "{question}");
    }
}

#[test]
fn what_the_person_named_stays() {
    let saved = ["Himal Pasal", "घरभाडा"];
    let about = |question| shareable(question, &["open_screen"], &saved);
    assert_eq!(about("pasal kholau"), Err(Held::Name));
    assert!(about("ghar bhada kholau").is_err());
    assert_eq!(about("radio kholau"), Ok("radio kholau".into()));
}

#[test]
fn a_word_nobody_has_heard_of_is_left_out() {
    let weather = |question| shareable(question, &["get_weather"], &[]);
    assert_eq!(weather("Zxqvtu ko mausam?"), Ok("[?] ko mausam?".into()));
    assert_eq!(weather("zxqvtu qwxzpk ko mausam"), Err(Held::Unknown));
    assert_eq!(
        shareable("zxqvtu ko mausam", &[], &[]),
        Err(Held::NotUnderstood)
    );
}

#[test]
fn a_question_not_understood_goes_only_when_it_is_plain() {
    assert_eq!(
        shareable("aaja k khane", &[], &[]),
        Ok("aaja k khane".into())
    );
    assert_eq!(
        shareable("malai nidra lagyo", &[], &[]),
        Err(Held::NotUnderstood)
    );
}

#[test]
fn nothing_and_too_much_stay() {
    assert_eq!(held("  "), Some(Held::Empty));
    assert_eq!(held(&"aaja ".repeat(40)), Some(Held::Long));
}
