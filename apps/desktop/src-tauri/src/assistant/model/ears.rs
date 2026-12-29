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
//! What was recorded is only ever in memory, and is gone when the words are
//! there. The model is loaded while the user speaks and let go of afterwards,
//! so it takes no memory in between.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, StreamConfig};
use sajilo_api::assistant::AssistantHeard;
use transcribe_cpp::{Model, RunOptions, Session};

use super::spoken::{Sofar, Spoken};
use crate::assistant::{End, Ends, Hearing, Result};

/// How often it looks whether the request is over.
const LOOK: Duration = Duration::from_millis(40);

pub struct Ears {
    model: PathBuf,
    names: Option<PathBuf>,
}

impl Ears {
    pub fn from_env() -> Option<Self> {
        Some(Self {
            model: std::env::var_os("SAJILO_ASSISTANT_SPEECH")?.into(),
            names: std::env::var_os("SAJILO_ASSISTANT_NAMES").map(PathBuf::from),
        })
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
    fn hear(&self, ends: &Ends, opened: &dyn Fn()) -> Result<AssistantHeard> {
        let (model, names) = (self.model.clone(), self.names.clone());
        let loading = std::thread::spawn(move || Listener::load(&model, names.as_deref()));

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

        let mut spoken = Spoken::new(config.sample_rate.0);
        let mut hears = false;
        loop {
            let end = ends.wait(LOOK);
            for sound in sounds.try_iter() {
                if !std::mem::replace(&mut hears, true) {
                    opened();
                }
                spoken.add(&sound?);
            }
            match (end, spoken.so_far()) {
                (Some(End::Cancel), _) => return Ok(AssistantHeard::Cancelled),
                (Some(End::Finish), _) | (None, Sofar::Finished) => break,
                (None, Sofar::Nobody) => return Ok(AssistantHeard::Nothing),
                (None, Sofar::Listening) => {}
            }
        }
        // Closes the microphone before anything else, light and all.
        drop(stream);
        if !spoken.has_words() {
            return Ok(AssistantHeard::Nothing);
        }
        loading
            .join()
            .map_err(|_| "The listening model couldn't be loaded.")??
            .words(&spoken.into_sound())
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
