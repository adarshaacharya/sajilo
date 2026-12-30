//! Says an answer aloud with a voice on this computer.
//!
//! The voice is Piper, a program of its own that is given the text and gives
//! back the sound. It has a stricter licence than Sajilo (GPL 3), so it is
//! never built in, only started. In a development build it is used when these
//! two name the program and a Nepali voice:
//!
//! ```sh
//! SAJILO_ASSISTANT_VOICE=/path/to/piper \
//! SAJILO_ASSISTANT_VOICE_MODEL=/path/to/voice.onnx
//! ```

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use sajilo_core::numerals::to_devanagari_digits;

use super::server::without_a_window;
use crate::assistant::parts::{self, Files};
use crate::assistant::{Result, Speaking};

/// An answer is one or two short sentences. One that takes longer than this
/// is no longer wanted.
const PATIENCE: Duration = Duration::from_secs(15);

pub struct Voice {
    program: PathBuf,
    /// Asked each time: the user may choose the other voice.
    files: Box<dyn Fn() -> Option<Files> + Send + Sync>,
}

impl Voice {
    pub fn from_env() -> Option<Self> {
        let model = std::env::var_os("SAJILO_ASSISTANT_VOICE_MODEL")?.into();
        let files = Files {
            model,
            ..Files::default()
        };
        Some(Self::with(Self::program()?, move || Some(files.clone())))
    }

    /// The voice that was downloaded and chosen, whichever that is.
    pub fn downloaded() -> Option<Self> {
        Some(Self::with(Self::program()?, || {
            parts::get().and_then(|parts| parts.voice_files())
        }))
    }

    pub fn with(
        program: PathBuf,
        files: impl Fn() -> Option<Files> + Send + Sync + 'static,
    ) -> Self {
        Self {
            program,
            files: Box::new(files),
        }
    }

    pub fn program() -> Option<PathBuf> {
        std::env::var_os("SAJILO_ASSISTANT_VOICE").map(PathBuf::from)
    }

    pub fn is_here(&self) -> bool {
        (self.files)().is_some()
    }
}

/// One line, which is what the voice takes at a time, with numbers it reads in
/// Nepali: it says `17` in English, and the parts of `१,५००` one by one.
fn as_read(text: &str) -> String {
    let text = to_devanagari_digits(text);
    let is_digit = |letter: Option<&char>| letter.is_some_and(|d| ('०'..='९').contains(d));
    let letters: Vec<char> = text.chars().collect();
    let joined: String = letters
        .iter()
        .enumerate()
        .filter(|(at, letter)| {
            **letter != ','
                || !(*at > 0 && is_digit(letters.get(at - 1)) && is_digit(letters.get(at + 1)))
        })
        .map(|(_, letter)| letter)
        .collect();
    joined.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Speaking for Voice {
    fn say(&self, text: &str) -> Result<Vec<u8>> {
        let text = as_read(text);
        if text.is_empty() {
            return Err("There is nothing to say.".to_owned());
        }
        let files = (self.files)().ok_or("There is no voice on this computer.")?;
        let mut command = Command::new(&self.program);
        command.arg("--model").arg(&files.model);
        // Otherwise it looks for one named like the model.
        if let Some(settings) = &files.settings {
            command.arg("--config").arg(settings);
        }
        command
            .args(["--output-file", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        without_a_window(&mut command);
        let mut running = command
            .spawn()
            .map_err(|error| format!("The voice couldn't be started: {error}"))?;
        // Dropped at once, which tells it that this was all.
        let given = running
            .stdin
            .take()
            .is_some_and(|mut to| writeln!(to, "{text}").is_ok());
        let sound = running.stdout.take().map(|mut from| {
            std::thread::spawn(move || {
                let mut sound = Vec::new();
                from.read_to_end(&mut sound).map(|_| sound)
            })
        });
        let since = Instant::now();
        let ended = loop {
            match running.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) if since.elapsed() < PATIENCE => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Ok(None) => break Err("The voice took too long.".to_owned()),
                Err(error) => break Err(error.to_string()),
            }
        };
        if ended.is_err() {
            let _ = running.kill();
            let _ = running.wait();
        }
        let status = ended?;
        let sound = sound
            .and_then(|reading| reading.join().ok()?.ok())
            .filter(|sound| given && status.success() && sound.starts_with(b"RIFF"));
        sound.ok_or_else(|| format!("The voice said nothing ({status})."))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    /// A voice that is this shell script.
    fn voice(script: &str) -> Voice {
        let folder = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir(&folder).unwrap();
        let program = folder.join("voice");
        std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let files = Files {
            model: "nepali.onnx".into(),
            ..Files::default()
        };
        Voice::with(program, move || Some(files.clone()))
    }

    #[test]
    fn it_is_given_the_text_on_one_line_and_gives_back_the_sound() {
        let said = voice(r#"printf 'RIFF %s|' "$*"; cat"#).say("पुस 14 गते,\n 1,500 रुपैयाँ।");
        assert_eq!(
            String::from_utf8(said.unwrap()).unwrap(),
            "RIFF --model nepali.onnx --output-file -|पुस १४ गते, १५०० रुपैयाँ।\n"
        );
    }

    #[test]
    fn one_that_fails_or_gives_something_else_is_an_error_not_noise() {
        for script in ["exit 1", "cat", "printf RIFF; exit 1", "true"] {
            assert!(voice(script).say("नमस्ते").is_err(), "{script}");
        }
        let nowhere = Voice::with("/nowhere/voice".into(), || Some(Files::default()));
        assert!(nowhere.say("नमस्ते").is_err());
        let removed = Voice::with("/nowhere/voice".into(), || None);
        assert!(!removed.is_here() && removed.say("नमस्ते").is_err());
        assert!(voice("cat").say(" \n").is_err());
    }
}
