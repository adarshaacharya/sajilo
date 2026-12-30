//! One request, one thing at a time.
//!
//! "What is the electricity bill, and remind me on the day it is due" takes
//! two actions, and the second needs what the first finds. So the engine names
//! an action, Sajilo does it, the engine reads what came of it and names the
//! next, until it says that nothing is left. This is the loop called `ReAct`
//! (<https://arxiv.org/abs/2210.03629>).
//!
//! It only keeps count. What an action may do is checked in
//! [`super::meant`] each time, and every change waits in [`super::gate`] for
//! a yes of its own. That also holds for what a result says: a headline is
//! somebody else's text, and the most it can lead to is a card the user turns
//! down.

use std::collections::VecDeque;

use serde_json::{Map, Value};

use super::meant::Understood;

/// So many replies of the engine to one request. A few are enough for anything
/// people ask; past that it goes round in circles.
const MOST_REPLIES: usize = 8;
/// A result longer than this isn't worth the time it takes to read.
const LONGEST: usize = 1500;
/// What is known of something only the user can see, on a page of its own.
const SHOWN: &str = r#"{"shown": "on a page"}"#;

/// An action as the engine named it, with whatever it filled in.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    pub name: String,
    pub args: Map<String, Value>,
}

/// The actions of one reply, and what came of each.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Step {
    pub calls: Vec<Call>,
    /// As the engine reads them: JSON, in the order of `calls`.
    pub results: Vec<String>,
}

/// Something to put before the user, and the actions behind it. Several look-ups
/// of one kind are answered together.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub calls: Vec<Call>,
    pub understood: Understood,
}

impl Part {
    /// Something no action is behind, so nothing can come after it.
    pub const fn alone(understood: Understood) -> Self {
        Self {
            calls: Vec::new(),
            understood,
        }
    }
}

/// What an engine made of a request, or of what is left of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The words that were understood: the user's own, or the same in the
    /// other script.
    pub text: String,
    /// In the order said. None when nothing is left to do.
    pub parts: Vec<Part>,
}

impl Reading {
    pub fn alone(text: &str, understood: Understood) -> Self {
        Self {
            text: text.to_owned(),
            parts: vec![Part::alone(understood)],
        }
    }
}

/// How far a request is.
#[derive(Debug)]
pub struct Steps {
    text: String,
    done: Vec<Step>,
    /// Every action the engine named, also one that came to nothing.
    named: Vec<String>,
    /// Named, and waiting for the one on screen.
    left: VecDeque<Part>,
    /// How many of the last reply's actions the user is looking at.
    on_screen: usize,
    replies: usize,
    over: bool,
}

impl Steps {
    pub fn new(reading: Reading) -> Self {
        let mut steps = Self {
            text: String::new(),
            done: Vec::new(),
            named: Vec::new(),
            left: VecDeque::new(),
            on_screen: 0,
            replies: 0,
            over: false,
        };
        steps.add(reading);
        steps
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Every kind of thing the request was taken for, once each. A plan that
    /// isn't there counts too: the request named it.
    pub fn named(&self) -> &[String] {
        &self.named
    }

    pub fn done(&self) -> &[Step] {
        &self.done
    }

    /// Takes in a reply. An action that was named before ends the request:
    /// small models repeat themselves, and doing it twice is never right.
    pub fn add(&mut self, reading: Reading) {
        self.replies += 1;
        self.text = reading.text;
        for part in &reading.parts {
            let missing = matches!(part.understood, Understood::Instead { .. });
            let names = part.calls.iter().map(|call| call.name.as_str());
            for name in names.chain(missing.then_some("change_plan")) {
                if !self.named.iter().any(|known| known == name) {
                    self.named.push(name.to_owned());
                }
            }
        }
        let known = |call: &Call| self.done.iter().any(|step| step.calls.contains(call));
        let new = reading
            .parts
            .into_iter()
            .take_while(|part| !part.calls.iter().any(known));
        self.left = new.collect();
        if self.left.iter().any(|part| !part.calls.is_empty()) {
            self.done.push(Step::default());
        }
    }

    /// The next thing to put before the user.
    pub fn next_part(&mut self) -> Option<Understood> {
        let part = self.left.pop_front()?;
        self.on_screen = part.calls.len();
        // Where the user is told that it wasn't understood, it ends. The
        // engine would only try the same again in other words.
        let lost = matches!(
            part.understood,
            Understood::Unclear | Understood::Beyond | Understood::Several
        );
        if part.calls.is_empty() || lost {
            self.left.clear();
            self.on_screen = 0;
            self.over = true;
        } else if let Some(step) = self.done.last_mut() {
            step.calls.extend(part.calls);
        }
        Some(part.understood)
    }

    /// What came of the thing on screen, one result for each action behind it.
    pub fn came_to(&mut self, results: Vec<String>) {
        let Some(step) = self.done.last_mut() else {
            return;
        };
        let known = results
            .into_iter()
            .map(|result| {
                if result.is_empty() || result.len() > LONGEST {
                    SHOWN.to_owned()
                } else {
                    result
                }
            })
            .chain(std::iter::repeat_with(|| SHOWN.to_owned()));
        step.results
            .extend(known.take(std::mem::take(&mut self.on_screen)));
    }

    /// Whether the engine is to be asked what comes next.
    pub fn goes_on(&self) -> bool {
        !self.over
            && self.left.is_empty()
            && self.replies < MOST_REPLIES
            && self.done.last().is_some_and(|step| {
                !step.calls.is_empty() && step.calls.len() == step.results.len()
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(name: &str) -> Call {
        Call {
            name: name.to_owned(),
            args: Map::new(),
        }
    }

    fn part(name: &str) -> Part {
        Part {
            calls: vec![call(name)],
            understood: Understood::Help,
        }
    }

    fn reading(parts: Vec<Part>) -> Reading {
        Reading {
            text: "bill ra note".to_owned(),
            parts,
        }
    }

    #[test]
    fn it_does_all_that_was_named_before_it_asks_again() {
        let mut steps = Steps::new(reading(vec![part("get_bill"), part("add_note")]));
        assert_eq!(steps.next_part(), Some(Understood::Help));
        assert!(!steps.goes_on());
        steps.came_to(vec!["1".to_owned()]);
        assert!(!steps.goes_on(), "a note is still to be shown");
        assert_eq!(steps.next_part(), Some(Understood::Help));
        assert!(!steps.goes_on(), "and nothing is known of it yet");
        steps.came_to(vec!["2".to_owned()]);
        assert!(steps.goes_on());
        let [step] = steps.done() else {
            panic!("both were in one reply");
        };
        assert_eq!(step.calls, [call("get_bill"), call("add_note")]);
        assert_eq!(step.results, ["1", "2"]);

        steps.add(reading(vec![part("add_plan")]));
        assert_eq!(steps.next_part(), Some(Understood::Help));
        steps.came_to(vec!["3".to_owned()]);
        assert_eq!(steps.done().len(), 2);
        steps.add(reading(vec![]));
        assert_eq!(steps.next_part(), None);
    }

    #[test]
    fn nothing_is_done_twice() {
        let mut steps = Steps::new(reading(vec![part("log_water")]));
        steps.next_part();
        steps.came_to(vec!["{}".to_owned()]);
        steps.add(reading(vec![part("log_water"), part("add_note")]));
        assert_eq!(steps.next_part(), None);
    }

    #[test]
    fn it_ends_after_a_few_replies() {
        let mut steps = Steps::new(reading(vec![part("0")]));
        let mut asked = 1;
        loop {
            steps.next_part();
            steps.came_to(vec!["{}".to_owned()]);
            if !steps.goes_on() {
                break;
            }
            steps.add(reading(vec![part(&asked.to_string())]));
            asked += 1;
        }
        assert_eq!(asked, MOST_REPLIES);
    }

    #[test]
    fn nothing_comes_after_what_no_action_is_behind() {
        let mut steps = Steps::new(Reading::alone("hajur", Understood::Unclear));
        assert_eq!(steps.next_part(), Some(Understood::Unclear));
        steps.came_to(vec!["{}".to_owned()]);
        assert!(!steps.goes_on());
    }

    #[test]
    fn it_ends_where_a_step_makes_no_sense() {
        let lost = Part {
            understood: Understood::Beyond,
            ..part("add_plan")
        };
        let mut steps = Steps::new(reading(vec![part("get_bill"), lost, part("add_note")]));
        steps.next_part();
        steps.came_to(vec!["{}".to_owned()]);
        assert_eq!(steps.next_part(), Some(Understood::Beyond));
        steps.came_to(vec!["{}".to_owned()]);
        assert_eq!(steps.next_part(), None);
        assert!(!steps.goes_on());
    }

    #[test]
    fn what_is_not_known_is_said_to_be_shown() {
        let mut steps = Steps::new(reading(vec![Part {
            calls: vec![call("a"), call("b"), call("c")],
            understood: Understood::Help,
        }]));
        steps.next_part();
        steps.came_to(vec![String::new(), "x".repeat(LONGEST + 1)]);
        assert_eq!(steps.done()[0].results, [SHOWN, SHOWN, SHOWN]);
        assert!(steps.goes_on());
    }
}
