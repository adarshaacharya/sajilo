//! The engine that asks a small language model running on this computer.
//!
//! The model does one thing: it reads a request and names the action it asks
//! for, out of a list it is shown, with the user's own words for the details.
//! Everything else is Sajilo's. [`reading`] turns those words into days, times
//! and pages, [`super::meant`] checks the result against the user's plans, and
//! a change waits in [`super::gate`] for a yes.
//!
//! For development builds only, until there is a model to download: it is used
//! when these two name a llama.cpp server and a model file.
//!
//! ```sh
//! SAJILO_ASSISTANT_SERVER=/path/to/llama-server \
//! SAJILO_ASSISTANT_MODEL=/path/to/model.gguf bun run tauri dev
//! ```

mod asking;
mod changes;
#[cfg(feature = "speech")]
mod ears;
#[cfg(test)]
mod everyday;
#[cfg(test)]
mod pretend;
mod reading;
mod server;
#[cfg_attr(not(feature = "speech"), allow(dead_code))] // its tests need no microphone
#[cfg(any(test, feature = "speech"))]
mod spoken;
pub mod voice;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use asking::{Asker, Said, Shown, Trouble};
use server::{Patience, Server, Start};

#[cfg(feature = "speech")]
use super::Hearing;
use super::steps::{Reading, Step};
use super::{Engine, Request, Result, Speaking};

/// A slow computer reads the list of actions, the first time, in well under
/// this; an answer after that takes a second or so.
const ANSWERING: Duration = Duration::from_secs(90);
const PATIENCE: Patience = Patience {
    starting: Duration::from_secs(120),
    quiet: Duration::from_secs(5 * 60),
};
/// Asked as soon as the server is up, so that it has read the list of actions
/// by the time the user has typed something.
const FIRST: &str = "namaste";

pub struct Model {
    server: Arc<Server>,
    asker: Arc<Asker>,
    #[cfg(feature = "speech")]
    ears: Option<Arc<ears::Ears>>,
    voice: Option<voice::Voice>,
}

impl Model {
    /// The one the environment names, if it names one.
    pub fn from_env() -> Option<Self> {
        let path = |name| std::env::var_os(name).map(PathBuf::from);
        let start = server::llama(
            path("SAJILO_ASSISTANT_SERVER")?,
            path("SAJILO_ASSISTANT_MODEL")?,
        );
        let model = Self::new(start, PATIENCE, ANSWERING)
            .inspect_err(|error| eprintln!("The assistant's model can't be used: {error}"))
            .ok()?;
        #[cfg(feature = "speech")]
        if !cfg!(test)
            && let Some(ears) = model.ears.clone()
        {
            std::thread::spawn(move || ears.prepare());
        }
        Some(model)
    }

    fn new(start: Start, patience: Patience, answering: Duration) -> Result<Self> {
        Ok(Self {
            server: Arc::new(Server::new(start, patience)),
            asker: Arc::new(Asker::new(answering)?),
            #[cfg(feature = "speech")]
            ears: ears::Ears::from_env().map(Arc::new),
            voice: voice::Voice::from_env(),
        })
    }

    /// Asks, and once more if the server went away: it may have been stopped
    /// for being quiet just then, or have crashed. One that hangs is stopped,
    /// so the next question gets a fresh one; it isn't asked again now, since
    /// the user has waited long enough.
    fn ask(&self, request: &str, done: &[Step], shown: Shown) -> Result<Said> {
        let mut again = true;
        loop {
            let at = self.server.address()?;
            match self.asker.ask(&at, request, done, shown) {
                Ok(said) => return Ok(said),
                Err(trouble @ Trouble::Gone(_)) if again => {
                    // Never what was asked, only what went wrong.
                    eprintln!("Starting the assistant's model again. {trouble}");
                    again = false;
                    self.server.give_up_on(&at);
                }
                Err(trouble) => {
                    if !matches!(trouble, Trouble::Refused(_)) {
                        self.server.give_up_on(&at);
                    }
                    return Err(trouble.to_string());
                }
            }
        }
    }
}

impl Engine for Model {
    fn understand(&self, request: &Request) -> Result<Reading> {
        reading::understood(request, |text, shown| self.ask(text, &[], shown))
    }

    fn go_on(&self, request: &Request, done: &[Step]) -> Result<Reading> {
        reading::what_is_left(request, done, || self.ask(request.text, done, Shown::All))
    }

    fn wake(&self) {
        let (server, asker) = (Arc::clone(&self.server), Arc::clone(&self.asker));
        std::thread::spawn(move || {
            // Nobody is waiting for this. If it fails, the first real
            // question finds out and says so.
            if let Ok(at) = server.address() {
                let _ = asker.ask(&at, FIRST, &[], Shown::All);
            }
        });
    }

    fn rest(&self) {
        self.server.stop();
        #[cfg(feature = "speech")]
        if let Some(ears) = &self.ears {
            ears.rest();
        }
    }

    #[cfg(feature = "speech")]
    fn hearing(&self) -> Option<&dyn Hearing> {
        self.ears.as_deref().map(|ears| ears as &dyn Hearing)
    }

    fn speaking(&self) -> Option<&dyn Speaking> {
        self.voice.as_ref().map(|voice| voice as &dyn Speaking)
    }

    /// The file is on this computer already: the environment names it.
    fn is_complete(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod several;
#[cfg(test)]
mod tests;
