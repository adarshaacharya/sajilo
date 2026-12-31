//! The last spoken request, and the English words in it written in English
//! letters.
//!
//! The listening model writes everything in Nepali letters: "अफिसमा मिटिङ".
//! Where the user wants that, the assistant's model writes the English words
//! of it as English is written, and [`sajilo_core::letters`] decides which of
//! them count.
//!
//! This is only ever for the eye. What to do is worked out from the words as
//! they were heard, and so are names, days and everything looked up. What it
//! does change is the title of a new plan and the words of a new note, on
//! their card, before the user says yes to them.

use std::sync::OnceLock;

use sajilo_api::assistant::{AssistantAction, AssistantChange, AssistantReply};
use sajilo_core::letters::{Word, Written};
use sajilo_core::limits::{NOTE, TITLE, clip};

/// A spoken request, as it was heard.
pub struct Spoken {
    text: String,
    words: Vec<Word>,
    /// Once it was worked out: at most once, and only when it is needed.
    written: OnceLock<Option<Written>>,
}

impl Spoken {
    pub fn new(text: &str, words: Vec<Word>) -> Self {
        Self {
            text: text.trim().to_owned(),
            words,
            written: OnceLock::new(),
        }
    }

    /// The words as they were heard, if `request` is this one: like that, or
    /// as the window shows it.
    pub fn heard_as(&self, request: &str) -> Option<&str> {
        let request = request.trim();
        let shown = || self.written.get()?.as_ref().map(Written::line);
        (request == self.text || Some(request) == shown()).then_some(self.text.as_str())
    }

    /// With its English words in English letters: none when it has none, or
    /// they couldn't be made out. Whoever comes while `write` still works
    /// waits for it too.
    pub fn written(
        &self,
        write: impl FnOnce(&str, &[Word]) -> Option<Written>,
    ) -> Option<&Written> {
        self.written
            .get_or_init(|| write(&self.text, &self.words))
            .as_ref()
    }
}

/// What the user is about to save under words of their own.
fn own_words(reply: &mut AssistantReply) -> impl Iterator<Item = (&mut String, usize)> {
    let actions = match reply {
        AssistantReply::Act { action, .. } => std::slice::from_mut(action),
        AssistantReply::Unsure { choices } => choices,
        _ => &mut [],
    };
    actions.iter_mut().filter_map(|action| match action {
        AssistantAction::Change { change } => match change {
            AssistantChange::SavePlan { plan, .. } => Some((&mut plan.title, TITLE)),
            AssistantChange::AddNote { text, .. } => Some((text, NOTE)),
            _ => None,
        },
        _ => None,
    })
}

/// Whether `reply` has words that [`put_into`] could change.
pub fn has_own_words(reply: &mut AssistantReply) -> bool {
    own_words(reply).next().is_some()
}

/// Writes the same words the same way in what is about to be saved.
pub fn put_into(reply: &mut AssistantReply, written: &Written) {
    for (words, most) in own_words(reply) {
        *words = clip(&written.put_into(words), most);
    }
}

#[cfg(test)]
mod tests {
    use sajilo_api::assistant::AssistantPlan;
    use sajilo_core::NepaliDate;
    use sajilo_core::letters::{Reply, checked};
    use sajilo_core::planner::Recurrence;

    use super::*;

    const HEARD: &str = "भोलि तीन बजे अफिसमा मिटिङ छ";
    const SHOWN: &str = "भोलि तीन बजे office मा meeting छ";

    fn spoken() -> Spoken {
        let words = HEARD.split(' ').map(|word| Word {
            text: word.to_owned(),
            clear: true,
        });
        Spoken::new(HEARD, words.collect())
    }

    fn write(text: &str, heard: &[Word]) -> Option<Written> {
        let reply = Reply {
            text: SHOWN.to_owned(),
            pieces: vec![(SHOWN.len(), 1.0)],
        };
        checked(text, heard, &reply)
    }

    fn note(text: &str) -> AssistantAction {
        AssistantAction::Change {
            change: AssistantChange::AddNote {
                text: text.to_owned(),
                to: None,
                missing: Some("मिटिङ".to_owned()),
            },
        }
    }

    /// What is asked again from the window is what the window shows.
    #[test]
    fn the_line_on_screen_is_the_request_as_it_was_heard() {
        let spoken = spoken();
        assert_eq!(spoken.heard_as(SHOWN), None, "not written yet");
        assert_eq!(spoken.written(write).unwrap().line(), SHOWN);
        assert_eq!(spoken.heard_as(SHOWN), Some(HEARD));
        assert_eq!(spoken.heard_as(HEARD), Some(HEARD));
        assert_eq!(spoken.heard_as("office मा meeting"), None);
    }

    #[test]
    fn it_is_worked_out_once() {
        let spoken = spoken();
        assert!(spoken.written(|_, _| None).is_none());
        assert!(spoken.written(|_, _| unreachable!()).is_none());
    }

    #[test]
    fn only_what_the_user_words_is_written_so() {
        let written = spoken().written(write).unwrap().clone();
        let plan = AssistantPlan {
            title: "अफिसमा मिटिङ।".to_owned(),
            date: NepaliDate {
                year: 2083,
                month: 9,
                day: 17,
            },
            time: None,
            recurrence: Recurrence::None,
            reminder: None,
        };
        let choices = vec![
            note("मिटिङ राम्रो भयो"),
            AssistantAction::Change {
                change: AssistantChange::SavePlan {
                    plan,
                    check: Vec::new(),
                },
            },
        ];
        let mut reply = AssistantReply::Unsure { choices };
        assert!(has_own_words(&mut reply));
        put_into(&mut reply, &written);
        let AssistantReply::Unsure { choices } = reply else {
            unreachable!()
        };
        let AssistantAction::Change {
            change: AssistantChange::AddNote { text, missing, .. },
        } = &choices[0]
        else {
            unreachable!()
        };
        assert_eq!(text, "meeting राम्रो भयो");
        assert_eq!(missing.as_deref(), Some("मिटिङ"), "a name, as it was said");
        let AssistantAction::Change {
            change: AssistantChange::SavePlan { plan, .. },
        } = &choices[1]
        else {
            unreachable!()
        };
        assert_eq!(plan.title, "office मा meeting।");
    }
}
