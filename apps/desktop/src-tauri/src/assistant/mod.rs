//! The assistant: understands a request, typed or spoken, and names what
//! Sajilo should do about it, one thing after the other ([`steps`]).
//!
//! What does the understanding is an [`Engine`]. The window, the commands and
//! every check on what an answer may do sit on this side of it and don't know
//! which engine is behind them, so one can be swapped for another here, in
//! [`engine`], and nowhere else.
//!
//! No engine ships yet. A released build has none, and then there is no
//! button, tray item, setting or shortcut either: every one of them asks
//! [`engine`] first. A development build has the model ([`model`]) when it is
//! told where one is, and otherwise a stand-in that knows a few fixed
//! sentences ([`stand_in`]), so the window can be tried and tested.

#[cfg(feature = "speech")]
pub mod clip;
pub mod deeds;
pub mod gate;
pub mod meant;
pub mod microphone;
#[cfg(debug_assertions)]
mod model;
pub mod numbers;
pub mod own;
pub mod parts;
pub mod releases;
pub mod sharing;
#[cfg(debug_assertions)]
mod stand_in;
pub mod steps;

#[cfg(debug_assertions)]
use std::sync::OnceLock;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use sajilo_api::assistant::{AssistantHeard, AssistantMicrophone, AssistantPart};
use sajilo_core::NepaliDate;
use sajilo_core::planner::{DayPlan, PlanTime};

use parts::{Files, Tried};
use steps::{Reading, Step};

type Result<T> = std::result::Result<T, String>;

/// One request, and what it takes to read it.
pub struct Request<'a> {
    /// As the user wrote or said it, in Nepali or English letters.
    pub text: &'a str,
    /// Nepal's, for "tomorrow" and "Friday".
    pub today: NepaliDate,
    /// Nepal's, for "in two hours".
    pub time: PlanTime,
    /// What the user has saved, to know whether a plan to change is there.
    pub plans: &'a [DayPlan],
}

/// Turns a request into something Sajilo can do.
///
/// It only says what was meant. It never saves, changes or deletes anything
/// itself, and never supplies a fact: a price, a date or a time comes from
/// Sajilo's own data, after this has said which one was asked for. What it
/// says is checked in [`meant`], and a change waits in [`gate`] for a yes.
pub trait Engine: Send + Sync {
    /// Reads one request. May take seconds: called off the main thread.
    fn understand(&self, request: &Request) -> Result<Reading>;

    /// What is left of the request after `done`: see [`steps`]. The request
    /// is in the words of the last [`Reading`]. Nothing, for an engine that
    /// does one thing at a time.
    fn go_on(&self, request: &Request, done: &[Step]) -> Result<Reading> {
        let _ = done;
        Ok(Reading {
            text: request.text.to_owned(),
            parts: Vec::new(),
        })
    }

    /// The window opened, so a request is likely soon. Returns at once.
    fn wake(&self) {}

    /// Sajilo is closing: let go of everything.
    fn rest(&self) {}

    /// How it takes a spoken request, if it can.
    fn hearing(&self) -> Option<&dyn Hearing> {
        None
    }

    /// How it says an answer aloud, if it can.
    fn speaking(&self) -> Option<&dyn Speaking> {
        None
    }

    /// Whether a new release of `part` works, before it takes the place of the
    /// one in use. May take a minute, and gives up soon after `stop` says so.
    fn try_out(
        &self,
        part: AssistantPart,
        files: &Files,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Tried {
        let _ = (part, files, stop);
        Tried::Works
    }

    /// Whether it has all it needs to understand, with nothing to download.
    fn is_complete(&self) -> bool {
        false
    }

    /// Which model it is, in small letters, figures, `-` and `.`.
    fn name(&self) -> String {
        "none".to_owned()
    }

    /// Whether it only pretends to understand.
    fn is_stand_in(&self) -> bool {
        false
    }
}

/// Turns speech into the words that were said.
pub trait Hearing: Send + Sync {
    /// Listens until the speaker stops, or `ends` says to, and tells `now`
    /// what the microphone does. Called off the main thread.
    fn hear(&self, ends: &Ends, now: &dyn Fn(AssistantMicrophone)) -> Result<Heard>;
}

/// What a [`Hearing`] heard.
#[derive(Debug)]
pub struct Heard {
    pub came_to: AssistantHeard,
    /// The voice, 16,000 samples a second. Only ever in memory, and let go of
    /// at once unless the question may be shared; see [`sharing`].
    pub sound: Option<Vec<f32>>,
}

impl From<AssistantHeard> for Heard {
    fn from(came_to: AssistantHeard) -> Self {
        Self {
            came_to,
            sound: None,
        }
    }
}

/// Turns an answer, in Nepali, into a voice saying it.
pub trait Speaking: Send + Sync {
    /// A WAV file of `text`. Takes a moment: called off the main thread.
    fn say(&self, text: &str) -> Result<Vec<u8>>;
}

/// The engine this build has.
#[cfg(debug_assertions)]
pub fn engine() -> Option<&'static dyn Engine> {
    static MODEL: OnceLock<Option<model::Model>> = OnceLock::new();
    let model = MODEL.get_or_init(model::Model::from_env).as_ref();
    model
        .map(|model| model as &dyn Engine)
        .or(Some(&stand_in::StandIn))
}

/// The engine this build has: none yet.
#[cfg(not(debug_assertions))]
pub const fn engine() -> Option<&'static dyn Engine> {
    None
}

/// How the user ended a spoken request before it ended by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// Let go of the keys, or pressed them again: that was all of it.
    Finish,
    /// Closed the window or began to type: forget it.
    Cancel,
}

/// Tells a [`Hearing`] to stop.
#[derive(Default)]
pub struct Ends {
    end: Mutex<Option<End>>,
    changed: Condvar,
}

impl Ends {
    /// The first one counts: a cancel after a finish is only the window
    /// going away.
    pub fn end(&self, end: End) {
        self.end
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert(end);
        self.changed.notify_all();
    }

    /// Forgets an end that came before anything could be said.
    #[cfg(any(target_os = "macos", test))]
    pub fn start_over(&self) {
        *self.end.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Waits for the user to end it, for at most `time`.
    pub fn wait(&self, time: Duration) -> Option<End> {
        let end = self.end.lock().unwrap_or_else(PoisonError::into_inner);
        *self
            .changed
            .wait_timeout_while(end, time, |end| end.is_none())
            .unwrap_or_else(PoisonError::into_inner)
            .0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_way_it_ended_counts() {
        let ends = Ends::default();
        assert_eq!(ends.wait(Duration::ZERO), None);
        ends.end(End::Finish);
        ends.end(End::Cancel);
        assert_eq!(ends.wait(Duration::from_secs(60)), Some(End::Finish));
        ends.start_over();
        assert_eq!(ends.wait(Duration::ZERO), None);
        ends.end(End::Cancel);
        assert_eq!(ends.wait(Duration::ZERO), Some(End::Cancel));
    }

    #[test]
    fn a_waiting_listener_wakes_as_soon_as_it_is_ended() {
        let ends = Ends::default();
        std::thread::scope(|scope| {
            let listener = scope.spawn(|| ends.wait(Duration::from_secs(60)));
            ends.end(End::Cancel);
            assert_eq!(listener.join().unwrap(), Some(End::Cancel));
        });
    }
}
