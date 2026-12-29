//! The assistant: understands a request, typed or spoken, and names the one
//! thing Sajilo should do about it.
//!
//! What does the understanding is an [`Engine`]. The window, the commands and
//! every check on what an answer may do sit on this side of it and don't know
//! which engine is behind them, so one can be swapped for another here, in
//! [`engine`], and nowhere else.
//!
//! No engine ships yet. A released build has none, and then there is no
//! button, tray item, setting or shortcut either: every one of them asks
//! [`engine`] first. A development build has a stand-in that knows a few
//! fixed sentences ([`stand_in`]), so the window can be tried and tested.

pub mod gate;
pub mod meant;
pub mod parts;
#[cfg(debug_assertions)]
mod stand_in;

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use sajilo_api::assistant::AssistantHeard;
use sajilo_core::NepaliDate;

use meant::Understood;

type Result<T> = std::result::Result<T, String>;

/// Turns a request into something Sajilo can do.
///
/// It only says what was meant. It never saves, changes or deletes anything
/// itself, and never supplies a fact: a price, a date or a time comes from
/// Sajilo's own data, after this has said which one was asked for. What it
/// says is checked in [`meant`], and a change waits in [`gate`] for a yes.
pub trait Engine: Send + Sync {
    /// Reads one request, in Nepali or English letters. `today` is Nepal's,
    /// for "tomorrow" and "Friday". May take seconds: called off the main
    /// thread.
    fn understand(&self, request: &str, today: NepaliDate) -> Result<Understood>;

    /// How it takes a spoken request, if it can.
    fn hearing(&self) -> Option<&dyn Hearing> {
        None
    }

    /// Whether it only pretends to understand.
    fn is_stand_in(&self) -> bool {
        false
    }
}

/// Turns speech into the words that were said.
pub trait Hearing: Send + Sync {
    /// Listens until the speaker stops, or `ends` says to. Called off the
    /// main thread. What was recorded doesn't outlive the call.
    fn hear(&self, ends: &Ends) -> Result<AssistantHeard>;
}

/// The engine this build has.
#[cfg(debug_assertions)]
pub fn engine() -> Option<&'static dyn Engine> {
    Some(&stand_in::StandIn)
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
