//! Turns speech into words, as a program of its own.
//!
//! Sajilo starts it when someone begins to speak and ends it afterwards. The
//! library that does the work is C++ and reads files of hundreds of megabytes:
//! if it ever crashes, this program ends and Sajilo goes on.
//!
//! ```sh
//! sajilo-listener model.gguf [names.txt]
//! ```
//!
//! It is given sound on its input, again and again: the number of samples as
//! four bytes, then each as an `f32`, both little-endian, one channel at 16,000
//! a second. For each it writes one line of JSON, `{"text":"…"}` or
//! `{"error":"…"}`. The first line, `{"ready":true}`, comes once the model is
//! loaded. It ends when its input does, which is also how it notices that
//! Sajilo is gone.
//!
//! `sajilo-listener --check` says what it would run on, and needs no model.

use std::io::{self, ErrorKind, Read, Write};
use std::path::Path;
use std::process::ExitCode;

use serde_json::{Value, json};
use transcribe_cpp::{Model, RunOptions, Session};

/// In samples a second.
const RATE: usize = 16_000;
/// Longer than Sajilo ever listens. More than this is not sound but a mistake.
const LONGEST: usize = 120 * RATE;

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(model) = args.next() else {
        eprintln!("usage: sajilo-listener <model.gguf> [names.txt]");
        return ExitCode::FAILURE;
    };
    transcribe_cpp::disable_logging();
    if let Err(error) = transcribe_cpp::init_backends_default() {
        return failed(&error.to_string());
    }
    if model == "--check" {
        let on: Vec<_> = transcribe_cpp::devices()
            .into_iter()
            .map(|device| device.description)
            .collect();
        let answered = answer(&json!({ "devices": on }));
        return if answered.is_ok() && !on.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        };
    }
    let names = args.next();
    let mut listener = match Listener::load(Path::new(&model), names.as_deref().map(Path::new)) {
        Ok(listener) => listener,
        Err(error) => return failed(&error),
    };
    // Whoever asked is gone when an answer can't be written.
    match listener.answer_all() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => failed(&error.to_string()),
    }
}

fn failed(why: &str) -> ExitCode {
    let _ = answer(&json!({ "error": why }));
    ExitCode::FAILURE
}

fn answer(what: &Value) -> io::Result<()> {
    let mut to = io::stdout().lock();
    writeln!(to, "{what}")?;
    to.flush()
}

struct Listener {
    session: Session,
    options: RunOptions,
}

impl Listener {
    fn load(model: &Path, names: Option<&Path>) -> Result<Self, String> {
        let session = Model::load(model)
            .and_then(|model| model.session())
            .map_err(|error| error.to_string())?;
        // It hears without them too, only names less well.
        let names = names
            .and_then(|path| std::fs::read_to_string(path).ok())
            .unwrap_or_default();
        let mut listener = Self {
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
        };
        // Its first time takes most of a second, whatever it hears.
        let _ = listener.words(&vec![0.0; RATE / 2]);
        Ok(listener)
    }

    fn answer_all(&mut self) -> io::Result<()> {
        answer(&json!({ "ready": true }))?;
        let mut from = io::stdin().lock();
        while let Some(sound) = next(&mut from)? {
            answer(&match self.words(&sound) {
                Ok(text) => json!({ "text": text }),
                Err(error) => json!({ "error": error }),
            })?;
        }
        Ok(())
    }

    fn words(&mut self, sound: &[f32]) -> Result<String, String> {
        self.session
            .run(sound, &self.options)
            .map(|heard| heard.text.trim().to_owned())
            .map_err(|error| error.to_string())
    }
}

/// The next sound, or none when there are no more.
fn next(from: &mut impl Read) -> io::Result<Option<Vec<f32>>> {
    let mut many = [0; 4];
    match from.read_exact(&mut many) {
        Err(error) if error.kind() == ErrorKind::UnexpectedEof => return Ok(None),
        read => read?,
    }
    let many = usize::try_from(u32::from_le_bytes(many)).unwrap_or(usize::MAX);
    if many > LONGEST {
        return Err(io::Error::new(ErrorKind::InvalidData, "too much sound"));
    }
    let mut bytes = vec![0; many * 4];
    from.read_exact(&mut bytes)?;
    Ok(Some(
        bytes
            .chunks_exact(4)
            .map(|sample| f32::from_le_bytes([sample[0], sample[1], sample[2], sample[3]]))
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_comes_in_pieces_until_there_is_no_more() {
        let mut given = Vec::new();
        for sound in [&[0.5_f32, -1.0][..], &[]] {
            given.extend(u32::try_from(sound.len()).unwrap().to_le_bytes());
            given.extend(sound.iter().flat_map(|sample| sample.to_le_bytes()));
        }
        let mut given = given.as_slice();
        assert_eq!(next(&mut given).unwrap(), Some(vec![0.5, -1.0]));
        assert_eq!(next(&mut given).unwrap(), Some(Vec::new()));
        assert_eq!(next(&mut given).unwrap(), None);
    }

    #[test]
    fn what_is_cut_off_or_no_sound_at_all_is_an_error() {
        assert!(next(&mut &[2, 0, 0, 0, 1][..]).is_err());
        assert!(next(&mut &u32::MAX.to_le_bytes()[..]).is_err());
    }
}
