//! Keeps the model and the listening program out of memory together.
//!
//! The model takes two gigabytes and more, the listening program most of one
//! more, and nobody needs both at the same moment: a request is heard first
//! and understood then. So the model ends when the microphone opens and starts
//! again when the last word is written down. Its file is still in the system's
//! own memory then, as long as nothing else needs that, and the start takes
//! about a second.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

#[derive(Default)]
pub struct Turns {
    /// How many listen: one more for a moment, when a request is begun again.
    hearing: Mutex<usize>,
    over: Condvar,
}

/// While this is held, no model starts.
#[cfg_attr(not(any(test, feature = "speech")), allow(dead_code))]
pub struct Hearing(Arc<Turns>);

impl Turns {
    /// Whoever takes this has to stop the model that runs.
    #[cfg_attr(not(any(test, feature = "speech")), allow(dead_code))]
    pub fn hear(self: &Arc<Self>) -> Hearing {
        *self.held() += 1;
        Hearing(Arc::clone(self))
    }

    pub fn is_hearing(&self) -> bool {
        *self.held() > 0
    }

    /// Waits until nobody listens.
    pub fn wait(&self) {
        drop(
            self.over
                .wait_while(self.held(), |hearing| *hearing > 0)
                .unwrap_or_else(PoisonError::into_inner),
        );
    }

    fn held(&self) -> MutexGuard<'_, usize> {
        self.hearing.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Hearing {
    fn drop(&mut self) {
        *self.0.held() -= 1;
        self.0.over.notify_all();
    }
}
