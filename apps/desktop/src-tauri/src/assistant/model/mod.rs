//! The engine that asks a small language model running on this computer.
//!
//! The model does one thing: it reads a request and names the action it asks
//! for, out of a list it is shown, with the user's own words for the details.
//! Everything else is Sajilo's. [`reading`] turns those words into days, times
//! and pages, [`super::meant`] checks the result against the user's plans, and
//! a change waits in [`super::gate`] for a yes.
//!
//! The program that runs it comes with Sajilo ([`super::programs`]) and the
//! model is downloaded ([`super::parts`]). A development build can be given a
//! model that wasn't:
//!
//! ```sh
//! SAJILO_ASSISTANT_SERVER=/path/to/llama-server \
//! SAJILO_ASSISTANT_MODEL=/path/to/model.gguf bun run tauri dev
//! ```
//!
//! With `SAJILO_ASSISTANT_TRAINED` too, that file is put on top of the model,
//! as in a release that has them apart, and with `SAJILO_ASSISTANT_LETTERS`
//! English words are shown in English letters; see [`super::english`].

mod asking;
mod changes;
mod deeds;
#[cfg(feature = "speech")]
mod ears;
#[cfg(test)]
mod everyday;
mod lists;
#[cfg(test)]
mod pretend;
mod reading;
pub mod server;
#[cfg_attr(not(feature = "speech"), allow(dead_code))] // its tests need no microphone
#[cfg(any(test, feature = "speech"))]
mod spoken;
mod turns;
pub mod voice;
#[cfg(test)]
mod written;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use asking::{Asker, Said, Shown, Trouble, Words};
use lists::Lists;
use sajilo_api::assistant::AssistantPart;
use sajilo_core::letters::{self, Word, Written};
use server::{Patience, Server, Start};
use turns::Turns;

use super::parts::{self, Files, Tried};
use super::programs::Program;
use super::steps::{Reading, Step};
#[cfg(feature = "speech")]
use super::{Ends, Heard, Hearing};
use super::{Engine, Request, Result, Speaking};

/// A slow computer reads the list of actions, the first time, in well under
/// this; an answer after that takes a second or so.
const ANSWERING: Duration = Duration::from_secs(90);
/// How long the words on screen wait to be written in English letters. A
/// graphics card needs a fifth of a second.
const LETTERS: Duration = Duration::from_secs(3);
const PATIENCE: Patience = Patience {
    starting: Duration::from_secs(120),
    quiet: Duration::from_secs(5 * 60),
};
/// Asked as soon as the server is up, so that it has read the list of actions
/// by the time the user has typed something.
const FIRST: &str = "namaste";
/// How long nobody has to have asked anything before the list that is seldom
/// needed is read. Without a graphics card that takes half a minute, in which
/// an answer would hardly get on.
const NOBODY_ASKS: Duration = Duration::from_secs(20);

/// Asked of a new release before it is used, with the action each one has to
/// name. Any model worth using gets them right, and one put together wrongly,
/// or for another Sajilo, does not.
const TRIAL: [(&str, &str); 3] = [
    ("आज कति गते हो", "day_info"),
    ("कतारमा अहिले कति बज्यो", "world_time"),
    ("भोलि बेलुका ५ बजे आमालाई फोन गर्नु छ", "add_plan"),
];

/// Says when to give up on a trial.
type Stop<'a> = &'a (dyn Fn() -> bool + Sync);

/// One release of the model, and the program that runs it.
struct Brain {
    server: Arc<Server>,
    asker: Arc<Asker>,
    lists: Lists,
    /// How many questions were asked and answered, together: odd while the
    /// model has one before it.
    asked: AtomicUsize,
    /// It can write English words in English letters.
    letters: bool,
}

impl Brain {
    fn new(start: Start, asker: Asker, patience: Patience, turns: Arc<Turns>) -> Self {
        Self {
            server: Arc::new(Server::new(start, patience, turns)),
            asker: Arc::new(asker),
            lists: Lists::not_kept(),
            asked: AtomicUsize::new(0),
            letters: false,
        }
    }

    /// llama.cpp's server with this model, which keeps what it made of the
    /// lists of actions in `folder`.
    fn llama(
        program: &Path,
        files: &Files,
        words: Words,
        folder: PathBuf,
        turns: Arc<Turns>,
    ) -> Result<Self> {
        let start = |lists| server::llama(program.to_owned(), files, lists);
        let lists = Lists::kept_in(
            folder,
            &start(None)(0, ""),
            &words.text(),
            files.trained.is_some(),
        );
        let start = start(lists.folder().map(Path::to_owned));
        Ok(Self {
            lists,
            letters: files.letters.is_some(),
            ..Self::new(
                start,
                Asker::new(words, files.letters.is_some(), ANSWERING)?,
                PATIENCE,
                turns,
            )
        })
    }

    fn of(program: &Path, files: &Files, turns: Arc<Turns>) -> Result<Self> {
        let words = files
            .words
            .as_deref()
            .map_or_else(Words::built_in, Words::read)?;
        let folder = files.model.with_file_name(parts::LISTS);
        Self::llama(program, files, words, folder, turns)
    }

    /// Asks, and once more if the server went away: it may have been stopped
    /// for being quiet just then, or have crashed. One that hangs is stopped,
    /// so the next question gets a fresh one; it isn't asked again now, since
    /// the user has waited long enough.
    fn ask(&self, request: &str, done: &[Step], shown: Shown) -> Result<Said> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let said = self.ask_twice(request, done, shown);
        self.asked.fetch_add(1, Ordering::SeqCst);
        said
    }

    /// Reads the list that is seldom needed, once and for all, when nobody
    /// has asked anything for a while.
    fn read_the_other_list(&self) {
        if self.lists.is_missing(Shown::NothingSaved) && self.left_alone(NOBODY_ASKS) {
            let _ = self.ask(FIRST, &[], Shown::NothingSaved);
        }
    }

    /// Waits until nobody has asked anything for `quiet`. False when the
    /// program was stopped meanwhile.
    fn left_alone(&self, quiet: Duration) -> bool {
        loop {
            let before = self.asked.load(Ordering::SeqCst);
            std::thread::sleep(quiet);
            if !self.server.is_running() {
                return false;
            }
            if before.is_multiple_of(2) && self.asked.load(Ordering::SeqCst) == before {
                return true;
            }
        }
    }

    fn ask_twice(&self, request: &str, done: &[Step], shown: Shown) -> Result<Said> {
        let mut again = true;
        loop {
            let at = self.server.address()?;
            let said = self
                .lists
                .ready(&self.asker, &at, shown)
                .and_then(|()| self.asker.ask(&at, request, done, shown));
            match said {
                Ok(said) => return Ok(said),
                // Whoever speaks now asks something else.
                Err(Trouble::Gone(_)) if self.server.makes_way() => {
                    return Err("Another request is being spoken.".to_owned());
                }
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

    /// See [`Engine::in_english_letters`]. Not worth more than a moment, and
    /// what was heard can be read as it is, so whatever goes wrong is let be.
    fn in_english_letters(&self, text: &str, heard: &[Word]) -> Option<Written> {
        let sentence = self.letters.then(|| letters::to_ask(text, heard))??;
        if self.server.makes_way() {
            return None;
        }
        self.asked.fetch_add(1, Ordering::SeqCst);
        let reply = self.server.address().and_then(|at| {
            self.asker
                .in_english_letters(LETTERS, &at, &sentence)
                .map_err(|trouble| trouble.to_string())
        });
        self.asked.fetch_add(1, Ordering::SeqCst);
        letters::checked(text, heard, &reply.ok()?)
    }

    /// Whether it answers, and rightly. `Later` says that it didn't answer at
    /// all, which can be the computer's fault. Leaves nothing running.
    fn try_out(&self, stop: Stop) -> (Tried, String) {
        let done = AtomicBool::new(false);
        std::thread::scope(|scope| {
            // Reading the model can take half a minute, and whoever opens the
            // window needs that memory now. Again and again, since a question
            // that is cut off starts it once more.
            scope.spawn(|| {
                while !done.load(Ordering::SeqCst) {
                    if stop() {
                        self.server.stop();
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            });
            let tried = self.answers(stop);
            done.store(true, Ordering::SeqCst);
            self.server.stop();
            tried
        })
    }

    fn answers(&self, stop: Stop) -> (Tried, String) {
        for (request, action) in TRIAL {
            if stop() {
                return (Tried::Later, "The window was opened.".to_owned());
            }
            match self.ask(request, &[], Shown::All) {
                Ok(said) if said.calls.first().is_some_and(|call| call.name == action) => {}
                Ok(_) => {
                    let why = format!("It doesn't name {action} when it should.");
                    return (Tried::Fails(why.clone()), why);
                }
                Err(why) => return (Tried::Later, why),
            }
        }
        (Tried::Works, String::new())
    }
}

/// Tries `new`. When it doesn't answer, `old` tells whose fault that is: if
/// that one still does, the new one is no good, and otherwise the computer may
/// just be out of memory.
fn better(new: &Brain, old: Option<Brain>, stop: Stop) -> Tried {
    match new.try_out(stop) {
        (Tried::Later, why) if !stop() => match old.map(|old| old.try_out(stop).0) {
            Some(Tried::Works) => Tried::Fails(why),
            _ => Tried::Later,
        },
        (tried, _) => tried,
    }
}

pub struct Model {
    /// The program that runs a downloaded model. Without it, the model is the
    /// one the environment named, and stays that.
    program: Option<PathBuf>,
    /// The release in use, once it was asked for, by the files it is made of.
    brain: Mutex<Option<(Files, Arc<Brain>)>>,
    turns: Arc<Turns>,
    #[cfg(feature = "speech")]
    ears: Option<Arc<ears::Ears>>,
    voice: Option<voice::Voice>,
}

impl Model {
    /// The one this Sajilo can run, with what was downloaded for it. Without
    /// the program there is none.
    pub fn here() -> Option<Self> {
        let program = Program::RunsTheModel.path()?;
        #[cfg(debug_assertions)]
        if let Some(model) = std::env::var_os("SAJILO_ASSISTANT_MODEL") {
            return Self::from_env(program, model.into());
        }
        Some(Self {
            program: Some(program),
            brain: Mutex::default(),
            turns: Arc::default(),
            #[cfg(feature = "speech")]
            ears: ears::Ears::downloaded().map(Arc::new),
            voice: voice::Voice::downloaded(),
        })
    }

    /// With the models the environment names.
    #[cfg(debug_assertions)]
    fn from_env(program: PathBuf, model: PathBuf) -> Option<Self> {
        let full = |path: PathBuf| std::path::absolute(&path).unwrap_or(path);
        let named = |name| std::env::var_os(name).map(|file| full(file.into()));
        let files = Files {
            model: full(model),
            trained: named("SAJILO_ASSISTANT_TRAINED"),
            letters: named("SAJILO_ASSISTANT_TRAINED")
                .and_then(|_| named("SAJILO_ASSISTANT_LETTERS")),
            ..Files::default()
        };
        let folder = std::env::temp_dir().join("sajilo-assistant-lists");
        let turns = Arc::<Turns>::default();
        let model = Words::built_in()
            .and_then(|words| {
                Brain::llama(&full(program), &files, words, folder, Arc::clone(&turns))
            })
            .map(|brain| Self::with(brain, turns))
            .inspect_err(|error| eprintln!("The assistant's model can't be used: {error}"))
            .ok()?;
        model.prepare_to_listen();
        Some(model)
    }

    #[cfg(test)]
    fn new(start: Start, patience: Patience, answering: Duration) -> Result<Self> {
        let asker = Asker::new(Words::built_in()?, false, answering)?;
        let turns = Arc::<Turns>::default();
        let brain = Brain::new(start, asker, patience, Arc::clone(&turns));
        Ok(Self::with(brain, turns))
    }

    #[cfg(debug_assertions)]
    fn with(brain: Brain, turns: Arc<Turns>) -> Self {
        Self {
            program: None,
            brain: Mutex::new(Some((Files::default(), Arc::new(brain)))),
            turns,
            #[cfg(feature = "speech")]
            ears: ears::Ears::from_env().map(Arc::new),
            voice: voice::Voice::from_env(),
        }
    }

    /// Once, so that the first request isn't kept waiting; see
    /// [`ears::Ears::prepare`]. Only a Mac has something to prepare. It is the
    /// one time that the listening program runs beside the model: whoever
    /// types shouldn't wait for it.
    #[allow(clippy::unused_self)] // without `speech`
    fn prepare_to_listen(&self) {
        #[cfg(all(feature = "speech", target_os = "macos"))]
        if !cfg!(test)
            && let Some(ears) = self.ears.clone()
        {
            std::thread::spawn(move || ears.prepare());
        }
    }

    fn held(&self) -> MutexGuard<'_, Option<(Files, Arc<Brain>)>> {
        self.brain.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The model to ask now. After an update that is another one, and the
    /// program with the old one ends here.
    fn brain(&self) -> Result<Arc<Brain>> {
        let mut held = self.held();
        let Some(program) = &self.program else {
            return held
                .as_ref()
                .map(|(_, brain)| Arc::clone(brain))
                .ok_or_else(|| "There is no model.".to_owned());
        };
        let files = parts::get()
            .and_then(|parts| parts.files(AssistantPart::Understands))
            .ok_or("Understanding isn't on this computer.")?;
        if let Some((of, brain)) = held.as_ref()
            && *of == files
        {
            return Ok(Arc::clone(brain));
        }
        let brain = Arc::new(Brain::of(program, &files, Arc::clone(&self.turns))?);
        *held = Some((files, Arc::clone(&brain)));
        Ok(brain)
    }

    fn ask(&self, request: &str, done: &[Step], shown: Shown) -> Result<Said> {
        self.brain()?.ask(request, done, shown)
    }

    /// Stops the program, if it runs. The next question starts it again.
    fn stop(&self) {
        let brain = self.held().as_ref().map(|(_, brain)| Arc::clone(brain));
        if let Some(brain) = brain {
            brain.server.stop();
        }
    }

    /// Runs `hears` with the model out of memory; see [`turns`].
    #[cfg(any(test, feature = "speech"))]
    fn without_the_model<T>(&self, hears: impl FnOnce() -> T) -> T {
        let turn = self.turns.hear();
        self.stop();
        let heard = hears();
        drop(turn);
        heard
    }

    /// Starts the model for what was heard, or for what is typed instead. The
    /// question itself comes at once, so nothing is asked first.
    #[cfg(feature = "speech")]
    fn go_on_after_hearing(&self) {
        let Ok(brain) = self.brain() else {
            return;
        };
        std::thread::spawn(move || {
            if brain.server.address().is_ok() {
                brain.read_the_other_list();
            }
        });
    }
}

#[cfg(feature = "speech")]
impl Hearing for Model {
    fn hear(
        &self,
        ends: &Ends,
        now: &dyn Fn(sajilo_api::assistant::AssistantMicrophone),
    ) -> Result<Heard> {
        let ears = self.ears.as_ref().ok_or("There is no listening program.")?;
        let heard = self.without_the_model(|| ears.hear(ends, now));
        self.go_on_after_hearing();
        heard
    }
}

/// As the server for shared questions takes a name; see
/// `apps/questions/src/batch.ts`.
fn plain(name: &str) -> String {
    let plain: String = name
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' {
                c
            } else {
                '-'
            }
        })
        .take(40)
        .collect();
    if plain.starts_with(|c: char| c.is_ascii_alphanumeric()) {
        plain
    } else {
        "unnamed".to_owned()
    }
}

impl Engine for Model {
    fn understand(&self, request: &Request) -> Result<Reading> {
        reading::understood(request, |text, shown| self.ask(text, &[], shown))
    }

    fn go_on(&self, request: &Request, done: &[Step]) -> Result<Reading> {
        reading::what_is_left(request, done, || self.ask(request.text, done, Shown::All))
    }

    fn in_english_letters(&self, text: &str, heard: &[Word]) -> Option<Written> {
        self.brain().ok()?.in_english_letters(text, heard)
    }

    fn wake(&self) {
        self.prepare_to_listen();
        let Ok(brain) = self.brain() else {
            return;
        };
        std::thread::spawn(move || {
            // Opened to speak: it starts when that was heard.
            if brain.server.makes_way() {
                return;
            }
            // Nobody is waiting for this. If it fails, the first real
            // question finds out and says so.
            // It asks even with the list in mind: most of the model is only
            // read from the disk once it is used.
            if brain.ask(FIRST, &[], Shown::All).is_ok() {
                brain.read_the_other_list();
            }
        });
    }

    fn rest(&self) {
        self.stop();
    }

    #[cfg(feature = "speech")]
    fn hearing(&self) -> Option<&dyn Hearing> {
        self.ears.as_ref().map(|_| self as &dyn Hearing)
    }

    fn speaking(&self) -> Option<&dyn Speaking> {
        self.voice
            .as_ref()
            .filter(|voice| voice.is_here())
            .map(|voice| voice as &dyn Speaking)
    }

    /// The version that was downloaded, or the name of the file the
    /// environment names.
    fn name(&self) -> String {
        let name = if self.program.is_some() {
            parts::get().and_then(|parts| parts.state().version)
        } else {
            std::env::var_os("SAJILO_ASSISTANT_MODEL")
                .and_then(|file| Some(Path::new(&file).file_stem()?.to_string_lossy().into()))
        };
        plain(&name.unwrap_or_default())
    }

    /// The file is on this computer already: the environment names it.
    fn is_complete(&self) -> bool {
        self.program.is_none()
    }

    fn try_out(&self, part: AssistantPart, files: &Files, stop: Stop) -> Tried {
        match part {
            AssistantPart::Understands => {
                let Some(program) = &self.program else {
                    return Tried::Later;
                };
                // The memory for two is more than many computers have.
                self.stop();
                match Brain::of(program, files, Arc::clone(&self.turns)) {
                    Ok(new) => {
                        let old =
                            parts::get()
                                .and_then(|parts| parts.files(part))
                                .and_then(|files| {
                                    Brain::of(program, &files, Arc::clone(&self.turns)).ok()
                                });
                        better(&new, old, stop)
                    }
                    Err(why) => Tried::Fails(why),
                }
            }
            #[cfg(feature = "speech")]
            AssistantPart::Hears => self.ears.as_ref().map_or(Tried::Later, |ears| {
                match self.without_the_model(|| ears.try_out(files)) {
                    Ok(()) => Tried::Works,
                    Err(why) => Tried::Fails(why),
                }
            }),
            // This build can't, so it has no use for it either.
            #[cfg(not(feature = "speech"))]
            AssistantPart::Hears => Tried::Works,
            AssistantPart::ManVoice | AssistantPart::WomanVoice => {
                let Some(program) = Program::Speaks.path() else {
                    return Tried::Later;
                };
                let files = files.clone();
                match voice::Voice::with(program, move || Some(files.clone())).say("नमस्ते")
                {
                    Ok(_) => Tried::Works,
                    Err(why) => Tried::Fails(why),
                }
            }
        }
    }
}

#[cfg(test)]
mod several;
#[cfg(test)]
mod tests;
