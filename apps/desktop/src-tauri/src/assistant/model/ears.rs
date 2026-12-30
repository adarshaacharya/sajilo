//! Takes a request from the microphone and turns it into words, on this
//! computer.
//!
//! Only with the `speech` feature, in a development build that is told where
//! the listening model is:
//!
//! ```sh
//! SAJILO_ASSISTANT_SPEECH=/path/to/speech.gguf \
//! SAJILO_ASSISTANT_NAMES=/path/to/names.txt   # optional: names it may hear, one a line
//! ```
//!
//! On a Mac the library needs macOS 10.15, and Tauri builds for older ones, so
//! set `bundle.macOS.minimumSystemVersion` to `11.0` for such a build. The app
//! also needs `NSMicrophoneUsageDescription`, and when it is signed with the
//! hardened runtime, the `com.apple.security.device.audio-input` entitlement:
//! without that one, macOS refuses the microphone and never asks.
//!
//! What was recorded is handed back with the words, only in memory, and
//! [`crate::commands::ask_sharing`] lets go of it unless it may be shared. The
//! model is loaded while the user speaks and let go of afterwards, so it takes
//! no memory in between.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::sync::{Mutex, PoisonError, TryLockError};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, StreamConfig};
use sajilo_api::assistant::{AssistantHeard, AssistantMicrophone, AssistantPart};
use transcribe_cpp::{Model, RunOptions, Session};

use super::spoken::{RATE, Sofar, Spoken, Sure};
use crate::assistant::parts::{self, Files};
use crate::assistant::{End, Ends, Heard, Hearing, Result};

/// How often it looks whether the request is over.
const LOOK: Duration = Duration::from_millis(40);
/// How often the window is told how loud it is.
const SHOW: Duration = Duration::from_millis(80);
/// How often it listens again to all that was said so far, to show the words.
/// Twice as often shows them sooner, and takes three times as many back.
const AGAIN: Duration = Duration::from_millis(400);
/// People press Send on their last word, and the microphone is a moment
/// behind: how much longer it listens after that.
const LAST_WORD: Duration = Duration::from_millis(200);
/// How long Sajilo waits, when it closes, for the model to be let go of. Only
/// a request being turned into words right then takes any of it.
const LETTING_GO: Duration = Duration::from_secs(5);

/// What the model is given to turn into words.
enum Said {
    /// While the user still speaks: only for the window to show.
    SoFar(Vec<f32>),
    All(Vec<f32>),
}

pub struct Ears {
    /// Asked each time: an update may have replaced them.
    files: Box<dyn Fn() -> Option<Files> + Send + Sync>,
    /// Held for as long as a model is loaded, so there is never a second one.
    loaded: Mutex<()>,
}

impl Ears {
    pub fn from_env() -> Option<Self> {
        let files = Files {
            model: std::env::var_os("SAJILO_ASSISTANT_SPEECH")?.into(),
            names: std::env::var_os("SAJILO_ASSISTANT_NAMES").map(PathBuf::from),
            ..Files::default()
        };
        Some(Self::with(move || Some(files.clone())))
    }

    /// With the listening model that was downloaded.
    pub fn downloaded() -> Self {
        Self::with(|| parts::get().and_then(|parts| parts.files(AssistantPart::Hears)))
    }

    fn with(files: impl Fn() -> Option<Files> + Send + Sync + 'static) -> Self {
        Self {
            files: Box::new(files),
            loaded: Mutex::new(()),
        }
    }

    /// Whether another listening model can be loaded.
    pub fn try_out(&self, files: &Files) -> Result<()> {
        let _loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        Listener::load(&files.model, files.names.as_deref()).map(|mut listener| listener.warm_up())
    }

    /// Loads the model once and lets go of it. The first time on a computer,
    /// and after an update of the library, a Mac builds what its graphics card
    /// runs, which takes about 20 seconds: better now than while someone waits
    /// for an answer. Any other time it takes a fraction of one.
    pub fn prepare(&self) {
        let _loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        // If it fails, the first real request says so.
        if let Some(files) = (self.files)()
            && let Ok(mut listener) = Listener::load(&files.model, None)
        {
            listener.warm_up();
        }
    }

    /// Waits until no model is loaded, once whoever listens was told to stop.
    /// On a Mac the library ends the program with a crash when one still is.
    pub fn rest(&self) {
        let since = Instant::now();
        while matches!(self.loaded.try_lock(), Err(TryLockError::WouldBlock))
            && since.elapsed() < LETTING_GO
        {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Loads the model and turns what was said into words, on `words` while it
    /// is still being said. The model is gone again when this returns. Not all
    /// of it comes if it was cancelled or nobody spoke.
    fn understand(
        &self,
        ends: &Ends,
        said: &Receiver<Said>,
        words: &Sender<String>,
    ) -> Result<Heard> {
        let _loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        if ends.wait(Duration::ZERO) == Some(End::Cancel) {
            return Ok(AssistantHeard::Cancelled.into());
        }
        let files = (self.files)().ok_or("Hearing isn't on this computer.")?;
        let mut listener = Listener::load(&files.model, files.names.as_deref())?;
        listener.warm_up();
        let mut sure = Sure::default();
        loop {
            match said.recv() {
                Ok(Said::SoFar(sound)) => {
                    // Not worth a word when it fails: all of it still comes.
                    if let Ok(AssistantHeard::Words { text }) = listener.words(&sound)
                        && let Some(text) = sure.hear(&text)
                    {
                        let _ = words.send(text.to_owned());
                    }
                }
                Ok(Said::All(sound)) => {
                    return Ok(Heard {
                        came_to: listener.words(&sound)?,
                        sound: Some(sound),
                    });
                }
                Err(_) => return Ok(AssistantHeard::Nothing.into()),
            }
        }
    }
}

/// A model ready to listen, and the names it may hear.
struct Listener {
    session: Session,
    options: RunOptions,
}

impl Listener {
    /// Reads two files, which can take a while or wait for the user's
    /// permission: never on the main thread.
    fn load(model: &Path, names: Option<&Path>) -> Result<Self> {
        transcribe_cpp::disable_logging();
        let session = Model::load(model)
            .and_then(|model| model.session())
            .map_err(|error| error.to_string())?;
        // It hears without them too, only names less well.
        let names = names
            .and_then(|path| std::fs::read_to_string(path).ok())
            .unwrap_or_default();
        Ok(Self {
            session,
            options: RunOptions {
                vocabulary: names
                    .lines()
                    .map(str::trim)
                    .filter(|name| !name.is_empty() && !name.starts_with('#'))
                    .map(str::to_owned)
                    .collect(),
                ..RunOptions::default()
            },
        })
    }

    /// Its first time takes most of a second, whatever it hears.
    fn warm_up(&mut self) {
        let _ = self.words(&vec![0.0; RATE as usize / 2]);
    }

    fn words(&mut self, sound: &[f32]) -> Result<AssistantHeard> {
        let text = self
            .session
            .run(sound, &self.options)
            .map_err(|error| error.to_string())?
            .text;
        let text = text.trim();
        Ok(if text.chars().any(char::is_alphanumeric) {
            AssistantHeard::Words {
                text: text.to_owned(),
            }
        } else {
            AssistantHeard::Nothing
        })
    }
}

impl Hearing for Ears {
    fn hear(&self, ends: &Ends, now: &dyn Fn(AssistantMicrophone)) -> Result<Heard> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or("There is no microphone.")?;
        let config = device
            .default_input_config()
            .map_err(|error| error.to_string())?;
        let (to, sounds) = channel();
        let format = config.sample_format();
        let config = StreamConfig::from(config);
        let stream = match format {
            SampleFormat::F32 => open::<f32>(&device, &config, to),
            SampleFormat::I16 => open::<i16>(&device, &config, to),
            SampleFormat::U16 => open::<u16>(&device, &config, to),
            SampleFormat::I32 => open::<i32>(&device, &config, to),
            other => Err(format!(
                "The microphone gives {other}, which can't be read."
            )),
        }?;
        stream.play().map_err(|error| error.to_string())?;

        // The model is loaded once the microphone hears, not while the user is
        // still being asked to allow it. The scope waits for it to be let go
        // of, whichever way this ends.
        std::thread::scope(|scope| {
            // Moved in here, so the microphone closes first, light and all.
            let stream = stream;
            let mut spoken = Spoken::new(config.sample_rate.0);
            let mut understanding: Option<(SyncSender<Said>, _)> = None;
            let (to_show, words) = channel();
            let (mut shown, mut heard) = (Instant::now(), Instant::now());
            loop {
                let end = ends.wait(LOOK);
                if end == Some(End::Finish) {
                    std::thread::sleep(LAST_WORD);
                }
                for sound in sounds.try_iter() {
                    spoken.add(&sound?);
                    if understanding.is_none() {
                        // Holds nothing: it takes a sound only when the model
                        // has time for one.
                        let (say, said) = sync_channel(0);
                        let to_show = to_show.clone();
                        let thread = scope.spawn(move || self.understand(ends, &said, &to_show));
                        understanding = Some((say, thread));
                    }
                }
                if understanding.is_some() && shown.elapsed() >= SHOW {
                    shown = Instant::now();
                    now(AssistantMicrophone::Hears {
                        loudness: spoken.loudness(),
                        voice: spoken.has_words(),
                        pause: spoken.pause(),
                    });
                }
                for text in words.try_iter() {
                    now(AssistantMicrophone::Words { text });
                }
                if let Some((say, _)) = &understanding
                    && spoken.has_words()
                    && heard.elapsed() >= AGAIN
                    && say.try_send(Said::SoFar(spoken.heard().to_vec())).is_ok()
                {
                    heard = Instant::now();
                }
                match (end, spoken.so_far()) {
                    (Some(End::Cancel), _) => return Ok(AssistantHeard::Cancelled.into()),
                    (Some(End::Finish), _) | (None, Sofar::Finished) => break,
                    (None, Sofar::Nobody) => return Ok(AssistantHeard::Nothing.into()),
                    (None, Sofar::Listening) => {}
                }
            }
            drop(stream);
            now(AssistantMicrophone::Closed);
            let Some((say, thread)) = understanding.filter(|_| spoken.has_words()) else {
                return Ok(AssistantHeard::Nothing.into());
            };
            // Only fails when the model couldn't be loaded, which it says.
            let _ = say.send(Said::All(spoken.into_sound()));
            thread
                .join()
                .map_err(|_| "The listening model stopped working.")?
        })
    }
}

/// Opens the microphone, sending what it hears as one channel.
fn open<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    to: Sender<Result<Vec<f32>>>,
) -> Result<cpal::Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels.max(1));
    let broken = to.clone();
    device
        .build_input_stream(
            config,
            move |samples: &[T], _| {
                let sound = samples
                    .chunks(channels)
                    .map(|frame| {
                        let sum: f32 = frame.iter().map(|sample| f32::from_sample(*sample)).sum();
                        sum / channels as f32
                    })
                    .collect();
                let _ = to.send(Ok(sound));
            },
            move |error| {
                let _ = broken.send(Err(error.to_string()));
            },
            None,
        )
        .map_err(|error| error.to_string())
}
