//! English words in English letters, with the real add-on:
//!
//! ```sh
//! SAJILO_ASSISTANT_SERVER=… SAJILO_ASSISTANT_MODEL=… \
//! SAJILO_ASSISTANT_TRAINED=… SAJILO_ASSISTANT_LETTERS=… \
//! cargo test -p sajilo-desktop write_the_recorded -- --ignored --nocapture
//! ```
//!
//! Goes through the sentences it was recorded with, and says where it writes
//! one in another way now. Another computer or another copy of the model can
//! change a few, so nothing fails: read what it prints.

use std::time::Instant;

use sajilo_core::letters::{HEARD, Word, Written};
use serde_json::Value;

use super::Model;
use super::everyday::fixture;
use crate::assistant::Engine;

#[test]
#[ignore = "needs the real model and its add-ons"]
fn write_the_recorded_sentences() {
    let model = Model::here().expect("SAJILO_ASSISTANT_SERVER and SAJILO_ASSISTANT_MODEL");
    // Starts the program, which nobody waits three seconds for.
    let first = vec![Word {
        text: "फोन".to_owned(),
        clear: true,
    }];
    while model.in_english_letters("फोन", &first).is_none() {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    let list = std::fs::read_to_string(fixture("letters.jsonl")).unwrap();
    let (mut same, mut took) = (0, Vec::new());
    for line in list.lines() {
        let case: Value = serde_json::from_str(line).unwrap();
        let text = case["t"].as_str().unwrap();
        let heard: Vec<Word> = text
            .split_whitespace()
            .enumerate()
            .map(|(at, word)| Word {
                text: word.to_owned(),
                clear: case["h"]
                    .get(at)
                    .is_none_or(|sure| sure.as_f64().unwrap() >= HEARD),
            })
            .collect();
        let asked = Instant::now();
        let written = model.in_english_letters(text, &heard);
        took.push(asked.elapsed());
        let now = written.as_ref().map_or(text, Written::line);
        let recorded = case["f"].as_str().unwrap_or(text);
        if now == recorded {
            same += 1;
        } else {
            println!("heard     {text}\nrecorded  {recorded}\nnow       {now}\n");
        }
    }
    took.sort();
    println!(
        "{same} of {} as recorded, {:?} each in the middle, {:?} at most",
        took.len(),
        took[took.len() / 2],
        took[took.len() - 1]
    );
    model.rest();
}
