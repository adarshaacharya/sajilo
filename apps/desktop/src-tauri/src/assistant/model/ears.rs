//! Takes a request from the microphone and turns it into words, on this
//! computer.
//!
//! The microphone is Sajilo's. The words come from a program of its own that
//! is given the sound, `engine/listener`, which says how the two talk. It runs
//! only while the user speaks, so it takes no memory in between, and the model
//! that understands the words ends meanwhile; see [`super::turns`].
//!
//! A development build can be given a listening model that wasn't downloaded,
//! beside the program (see [`programs`]):
//!
//! ```sh
//! SAJILO_ASSISTANT_SPEECH=/path/to/speech.gguf \
//! SAJILO_ASSISTANT_NAMES=/path/to/names.txt   # optional: names it may hear, one a line
//! ```
//!
//! On a Mac the app needs `NSMicrophoneUsageDescription` (`Info.plist`) and,
//! with the hardened runtime, the entitlement in `entitlements.plist`: without
//! that one, macOS refuses the microphone and never asks.
//!
//! What was recorded is handed back with the words, only in memory, and
//! [`crate::commands::ask_sharing`] lets go of it unless it may be shared.

use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
#[cfg(target_os = "macos")]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, StreamConfig};
use sajilo_api::assistant::{AssistantHeard, AssistantMicrophone, AssistantPart};
use sajilo_core::letters::{HEARD, Word};
use serde::Deserialize;

use super::spoken::{Sofar, Spoken, Sure};
use crate::assistant::parts::{self, Files};
use crate::assistant::programs::{self, Program};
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
const LAST_WORD: Duration = Duration::from_millis(300);
/// To read the model. The first time on a Mac it builds what the graphics card
/// runs, which takes about 20 seconds.
const LOADING: Duration = Duration::from_secs(90);
/// To turn the longest request into words, on a slow computer.
const HEARING: Duration = Duration::from_secs(60);

/// What the model is given to turn into words.
enum Said {
    /// While the user still speaks: only for the window to show.
    SoFar(Vec<f32>),
    All(Vec<f32>),
}

pub struct Ears {
    program: PathBuf,
    /// Asked each time: an update may have replaced them.
    files: Box<dyn Fn() -> Option<Files> + Send + Sync>,
    /// Held for as long as a model is loaded, so there is never a second one.
    loaded: Mutex<()>,
    #[cfg(target_os = "macos")]
    prepared: AtomicBool,
}

impl Ears {
    #[cfg(debug_assertions)]
    pub fn from_env() -> Option<Self> {
        let files = Files {
            model: std::env::var_os("SAJILO_ASSISTANT_SPEECH")?.into(),
            names: std::env::var_os("SAJILO_ASSISTANT_NAMES").map(PathBuf::from),
            ..Files::default()
        };
        Some(Self::with(Program::Listens.path()?, move || {
            Some(files.clone())
        }))
    }

    /// With the listening model that was downloaded.
    pub fn downloaded() -> Option<Self> {
        Some(Self::with(Program::Listens.path()?, || {
            parts::get().and_then(|parts| parts.files(AssistantPart::Hears))
        }))
    }

    fn with(program: PathBuf, files: impl Fn() -> Option<Files> + Send + Sync + 'static) -> Self {
        Self {
            program,
            files: Box::new(files),
            loaded: Mutex::new(()),
            #[cfg(target_os = "macos")]
            prepared: AtomicBool::new(false),
        }
    }

    /// Whether another listening model can be loaded.
    pub fn try_out(&self, files: &Files) -> Result<()> {
        let _loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        Listener::load(&self.program, files).map(drop)
    }

    /// Loads the model and lets go of it, once in a run of Sajilo and only when
    /// it is here. The first time on a computer, and after an update of the
    /// program, a Mac builds what its graphics card runs, which takes about 20
    /// seconds: better now than while someone waits for an answer. Any other
    /// time it takes a fraction of one.
    #[cfg(target_os = "macos")]
    pub fn prepare(&self) {
        let _loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        if self.prepared.load(Ordering::Relaxed) {
            return;
        }
        // If it fails, the first real request says so.
        if let Some(files) = (self.files)() {
            self.prepared.store(true, Ordering::Relaxed);
            let _ = Listener::load(&self.program, &files);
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
        let mut listener = Listener::load(&self.program, &files)?;
        let mut sure = Sure::default();
        loop {
            match said.recv() {
                Ok(Said::SoFar(sound)) => {
                    // Not worth a word when it fails: all of it still comes.
                    if let Ok((AssistantHeard::Words { text }, _)) = listener.words(&sound)
                        && let Some(text) = sure.hear(&text)
                    {
                        let _ = words.send(text.to_owned());
                    }
                }
                Ok(Said::All(sound)) => {
                    let (came_to, words) = listener.words(&sound)?;
                    return Ok(Heard {
                        came_to,
                        words,
                        sound: Some(sound),
                    });
                }
                Err(_) => return Ok(AssistantHeard::Nothing.into()),
            }
        }
    }
}

/// The program, with a model ready to listen. It ends with this.
struct Listener {
    program: Child,
    to: BufWriter<ChildStdin>,
    answers: Receiver<String>,
    /// From here on it heard a word clearly.
    sure_from: f64,
}

/// A line of what the program says.
#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    ready: bool,
    text: Option<String>,
    /// Each word, and how sure it is of the piece of it that it is least sure
    /// of, from 0 to 1.
    #[serde(default)]
    words: Vec<(String, f64)>,
    error: Option<String>,
}

impl Listener {
    /// Reads two files, which can take a while or wait for the user's
    /// permission: never on the main thread.
    fn load(program: &Path, files: &Files) -> Result<Self> {
        let mut command = Command::new(program);
        command
            .arg(&files.model)
            .args(&files.names)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut program = programs::start(&mut command)
            .map_err(|error| format!("The listening program couldn't be started: {error}"))?;
        let (Some(to), Some(from)) = (program.stdin.take(), program.stdout.take()) else {
            return Err("The listening program can't be talked to.".to_owned());
        };
        let (said, answers) = channel();
        // Ends with the program, whose last word this waits for.
        std::thread::spawn(move || {
            for line in BufReader::new(from).lines().map_while(std::io::Result::ok) {
                if said.send(line).is_err() {
                    break;
                }
            }
        });
        let listener = Self {
            program,
            to: BufWriter::new(to),
            answers,
            sure_from: files.sure_from.unwrap_or(HEARD),
        };
        if listener.answer(LOADING)?.ready {
            Ok(listener)
        } else {
            Err("The listening program isn't the one it should be.".to_owned())
        }
    }

    fn answer(&self, wait: Duration) -> Result<Answer> {
        let line = self.answers.recv_timeout(wait).map_err(|error| {
            match error {
                RecvTimeoutError::Timeout => "The listening program took too long.",
                RecvTimeoutError::Disconnected => "The listening program stopped working.",
            }
            .to_owned()
        })?;
        let answer: Answer = serde_json::from_str(&line).map_err(|error| error.to_string())?;
        match answer.error {
            Some(error) => Err(error),
            None => Ok(answer),
        }
    }

    fn words(&mut self, sound: &[f32]) -> Result<(AssistantHeard, Vec<Word>)> {
        self.give(sound)
            .map_err(|_| "The listening program stopped working.")?;
        let answer = self.answer(HEARING)?;
        let text = answer.text.unwrap_or_default();
        if !text.chars().any(char::is_alphanumeric) {
            return Ok((AssistantHeard::Nothing, Vec::new()));
        }
        let words = answer
            .words
            .into_iter()
            .map(|(text, sure)| Word {
                text,
                clear: sure >= self.sure_from,
            })
            .collect();
        let text = text.trim().to_owned();
        Ok((AssistantHeard::Words { text }, words))
    }

    fn give(&mut self, sound: &[f32]) -> std::io::Result<()> {
        let many = u32::try_from(sound.len()).unwrap_or(u32::MAX);
        self.to.write_all(&many.to_le_bytes())?;
        for sample in sound {
            self.to.write_all(&sample.to_le_bytes())?;
        }
        self.to.flush()
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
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
                if spoken.is_awake() && shown.elapsed() >= SHOW {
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

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// A listening program that is this shell script.
    fn listener(script: &str) -> Result<Listener> {
        let folder = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&folder).unwrap();
        let program = folder.join("listener");
        std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let files = Files {
            model: "speech.gguf".into(),
            names: Some("names.txt".into()),
            sure_from: Some(0.6),
            ..Files::default()
        };
        Listener::load(&program, &files)
    }

    #[test]
    fn it_is_given_the_sound_and_gives_back_the_words() {
        // Says what it was started with, and then how many bytes it was given.
        let mut listener = listener(
            r#"echo '{"ready":true}'
            bytes=$(head -c 12 | wc -c)
            echo "{\"text\":\" $* $((bytes)) \",\"words\":[[\"names\",0.5],[\"12\",0.6]]}"
            head -c 4 >/dev/null
            echo '{"text":" . "}'
            head -c 4 >/dev/null
            echo '{"error":"too loud"}'"#,
        )
        .unwrap();
        let words = AssistantHeard::Words {
            text: "speech.gguf names.txt 12".to_owned(),
        };
        let clear = [("names", false), ("12", true)].map(|(text, clear)| Word {
            text: text.to_owned(),
            clear,
        });
        assert_eq!(listener.words(&[0.5, -0.5]), Ok((words, clear.to_vec())));
        assert_eq!(
            listener.words(&[]),
            Ok((AssistantHeard::Nothing, Vec::new()))
        );
        assert_eq!(listener.words(&[]), Err("too loud".to_owned()));
        // It has ended by now, as after a crash.
        assert!(listener.words(&vec![0.5; 100_000]).is_err());
    }

    #[test]
    fn one_that_does_not_start_or_has_no_model_says_so() {
        assert_eq!(
            listener(r#"echo '{"error":"no such file"}'"#).err(),
            Some("no such file".to_owned())
        );
        assert!(listener("exit 1").is_err());
        assert!(listener("echo hello").is_err());
        assert!(listener(r#"echo '{"text":"hello"}'"#).is_err());
        assert!(Listener::load(Path::new("/nowhere/listener"), &Files::default()).is_err());
    }
}
