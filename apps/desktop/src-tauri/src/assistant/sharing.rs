//! Questions on their way to teach the assistant's models: which there are,
//! how each ended, and what waits on this computer for the next batch.
//!
//! Whether a question may go at all is decided in [`sajilo_core::sharing`],
//! before anything of it is written down. What passed waits in a folder of its
//! own, outside the database, so that it is never in a backup. It goes in one
//! batch a day and is then gone from here; what couldn't be sent in a week is
//! thrown away. Sending is in [`crate::commands::ask_sharing`].

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use chrono::NaiveDate;
use sajilo_core::sharing::{GAP, shareable};
use sajilo_core::sound::sound_words;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The server takes no more in one batch, or for one question; see
/// `apps/questions/src/batch.ts`.
const MOST_QUESTIONS: usize = 50;
const MOST_ACTIONS: usize = 8;
/// Of what is waiting. Past that something is asking by itself.
const MOST_WAITING: usize = 200;
const KEEP_DAYS: i64 = 7;
const NOTE: &str = "waiting.json";

/// How a request ended, which says whether it was understood.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ending {
    /// The answer was copied, or its page opened.
    Used,
    Saved,
    /// A change was turned down, or taken back.
    Cancelled,
    /// The same was asked in other words, and came to something else.
    Again,
    /// Read and closed, as far as anyone can tell.
    #[default]
    None,
}

/// A request, from when it was asked until nothing more can come of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Turn {
    pub text: String,
    /// The voice that said it, when it was spoken and sent as it was heard.
    pub sound: Option<Vec<f32>>,
    pub spoken: bool,
    /// The user's own names for people and things, for the check.
    pub names: Vec<String>,
    /// Which model it was asked, by [`super::Engine::name`].
    pub model: String,
    /// Every action it came to.
    actions: Vec<String>,
    /// Something came of it: an answer that never came says nothing.
    answered: bool,
    offered_change: bool,
    ending: Ending,
}

impl Turn {
    pub fn new(text: String, names: Vec<String>) -> Self {
        Self {
            text,
            names,
            ..Self::default()
        }
    }

    pub fn to(mut self, model: String) -> Self {
        self.model = model;
        self
    }

    pub fn said_aloud(mut self, sound: Option<Vec<f32>>) -> Self {
        self.spoken = true;
        self.sound = sound;
        self
    }

    /// Whether `next` is this request in other words: half of its words are
    /// the same, and it came to something else. "Tomorrow's weather" after
    /// "today's weather" is a new question.
    fn was_asked_again(&self, next: &Self) -> bool {
        let words = |turn: &Self| sound_words(&turn.text).into_iter().collect::<HashSet<_>>();
        let (mine, theirs) = (words(self), words(next));
        let same = mine.intersection(&theirs).count();
        self.actions != next.actions && same > 0 && same * 2 >= mine.len().min(theirs.len())
    }

    fn ended(mut self) -> Self {
        if self.ending == Ending::None && self.offered_change {
            self.ending = Ending::Cancelled;
        }
        self
    }
}

/// The request on screen, and the one before it, which waits to be told apart
/// from the same thing asked again.
#[derive(Debug, Default)]
pub struct Turns {
    now: Option<Turn>,
    before: Option<Turn>,
}

impl Turns {
    pub const fn new() -> Self {
        Self {
            now: None,
            before: None,
        }
    }

    /// Something else is asked. Hands back what is over by that.
    pub fn begin(&mut self, turn: Turn) -> Option<Turn> {
        let over = self.before.take();
        self.before = self.now.replace(turn);
        over.filter(|turn| turn.answered).map(Turn::ended)
    }

    /// Something came of the request on screen: `actions` are all it came to so
    /// far. Hands back the request before it, which is over now.
    pub fn came_to(&mut self, actions: Vec<String>, change: bool) -> Option<Turn> {
        let now = self.now.as_mut()?;
        now.answered = true;
        now.actions = actions;
        now.offered_change |= change;
        let mut before = self.before.take().filter(|turn| turn.answered)?;
        if before.ending == Ending::None && before.was_asked_again(now) {
            before.ending = Ending::Again;
        }
        Some(before.ended())
    }

    pub fn end_as(&mut self, ending: Ending) {
        if let Some(now) = &mut self.now {
            now.ending = ending;
        }
    }

    /// The window went away.
    pub fn close(&mut self) -> Vec<Turn> {
        [self.before.take(), self.now.take()]
            .into_iter()
            .flatten()
            .filter(|turn| turn.answered)
            .map(Turn::ended)
            .collect()
    }
}

/// A question that passed the check. In the words the server reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub question: String,
    pub actions: Vec<String>,
    pub ending: Ending,
    pub spoken: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Waiting {
    #[serde(flatten)]
    asked: Asked,
    /// The name of its clip's file.
    clip: Option<String>,
    model: String,
    day: NaiveDate,
}

/// Fixed once it is made, so that trying again can't store anything twice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Batch {
    id: String,
    waiting: Vec<Waiting>,
}

/// The voice behind a question the server has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clip {
    /// `sender/batch/position`
    pub belongs_to: String,
    file: String,
    day: NaiveDate,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Note {
    /// A random id used for nothing else.
    sender: Option<String>,
    waiting: Vec<Waiting>,
    batch: Option<Batch>,
    clips: Vec<Clip>,
    /// The last day a batch arrived, and the last the server wanted no more.
    arrived: Option<NaiveDate>,
    full: Option<NaiveDate>,
    /// Senders the server is still to forget. Kept until it has.
    forget: Vec<String>,
}

/// What the server said to a batch or a clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    Taken,
    /// It will never take this one.
    Never,
    /// Not today.
    Full,
    /// It couldn't be reached, or had trouble of its own.
    Later,
}

impl From<u16> for Said {
    fn from(status: u16) -> Self {
        match status {
            200..=299 => Self::Taken,
            429 => Self::Full,
            408 | 500.. => Self::Later,
            _ => Self::Never,
        }
    }
}

/// A batch as it is sent, but for what is the same for all of them.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Ready {
    pub sender: String,
    pub batch: String,
    pub model: String,
    pub questions: Vec<Asked>,
}

/// What waits on this computer.
pub struct Outbox {
    folder: PathBuf,
    note: Note,
}

impl Outbox {
    pub fn open(folder: PathBuf) -> Self {
        let note = fs::read(folder.join(NOTE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self { folder, note }
    }

    fn save(&self) -> Result<(), String> {
        let write = || {
            fs::create_dir_all(&self.folder)?;
            let new = self.folder.join("waiting.new");
            fs::write(&new, serde_json::to_vec(&self.note)?)?;
            fs::rename(new, self.folder.join(NOTE))
        };
        write().map_err(|error: std::io::Error| error.to_string())
    }

    /// Keeps `turn` for the next batch, if it may be shared. `clip` makes a
    /// file of its voice.
    pub fn add(
        &mut self,
        turn: Turn,
        today: NaiveDate,
        clip: impl FnOnce(&[f32]) -> Option<Vec<u8>>,
    ) {
        let actions: Vec<&str> = turn.actions.iter().map(String::as_str).collect();
        let names: Vec<&str> = turn.names.iter().map(String::as_str).collect();
        if self.note.waiting.len() >= MOST_WAITING || actions.len() > MOST_ACTIONS {
            return;
        }
        let Ok(question) = shareable(&turn.text, &actions, &names) else {
            return;
        };
        // A word left out of the text would still be heard.
        let clear = !question.contains(GAP) && !actions.is_empty();
        let clip = turn
            .sound
            .filter(|_| clear)
            .and_then(|sound| clip(&sound))
            .and_then(|file| {
                let name = format!("{}.ogg", Uuid::new_v4());
                fs::create_dir_all(&self.folder).ok()?;
                fs::write(self.folder.join(&name), file).ok()?;
                Some(name)
            });
        self.note.waiting.push(Waiting {
            asked: Asked {
                question,
                actions: turn.actions,
                ending: turn.ending,
                spoken: turn.spoken,
            },
            clip,
            model: turn.model,
            day: today,
        });
        // If it can't be written it is only lost.
        let _ = self.save();
    }

    /// Throws away what has waited too long, and clips nothing speaks of.
    fn tidy(&mut self, today: NaiveDate) {
        let fresh = |day: NaiveDate| (today - day).num_days() < KEEP_DAYS;
        self.note.waiting.retain(|waiting| fresh(waiting.day));
        self.note.clips.retain(|clip| fresh(clip.day));
        // All of it or none: what the server may already have is told apart by
        // its place in the batch.
        self.note
            .batch
            .take_if(|batch| !batch.waiting.iter().all(|waiting| fresh(waiting.day)));
        let _ = self.save();
        self.sweep();
    }

    fn sweep(&self) {
        let batch = self.note.batch.iter().flat_map(|batch| &batch.waiting);
        let known: HashSet<&str> = batch
            .chain(&self.note.waiting)
            .filter_map(|waiting| waiting.clip.as_deref())
            .chain(self.note.clips.iter().map(|clip| clip.file.as_str()))
            .collect();
        for file in fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let name = file.file_name();
            let name = name.to_string_lossy();
            if name.ends_with(".ogg") && !known.contains(&*name) {
                let _ = fs::remove_file(file.path());
            }
        }
    }

    /// The batch to send now, if one is due: one a day, and the same again
    /// until the server has said something to it.
    pub fn batch(&mut self, today: NaiveDate) -> Option<Ready> {
        self.tidy(today);
        if self.note.full == Some(today) {
            return None;
        }
        if self.note.batch.is_none() {
            if self.note.arrived == Some(today) || self.note.waiting.is_empty() {
                return None;
            }
            // Of one model: after an update the rest goes the next day.
            let model = &self.note.waiting[0].model;
            let most = self
                .note
                .waiting
                .iter()
                .take(MOST_QUESTIONS)
                .take_while(|waiting| waiting.model == *model)
                .count();
            self.note.batch = Some(Batch {
                id: Uuid::new_v4().to_string(),
                waiting: self.note.waiting.drain(..most).collect(),
            });
        }
        let sender = self
            .note
            .sender
            .get_or_insert_with(|| Uuid::new_v4().to_string())
            .clone();
        // Not without it being written down: it couldn't be deleted later.
        self.save().ok()?;
        self.note.batch.as_ref().map(|batch| Ready {
            sender,
            batch: batch.id.clone(),
            model: batch.waiting[0].model.clone(),
            questions: batch
                .waiting
                .iter()
                .map(|waiting| waiting.asked.clone())
                .collect(),
        })
    }

    pub fn batch_was(&mut self, id: &str, said: Said, today: NaiveDate) {
        match said {
            Said::Later => return,
            Said::Full => self.note.full = Some(today),
            Said::Taken | Said::Never => {
                let Some(batch) = self.note.batch.take_if(|batch| batch.id == id) else {
                    return;
                };
                self.note.arrived = Some(today);
                if let (Said::Taken, Some(sender)) = (said, &self.note.sender) {
                    let clips = batch.waiting.into_iter().enumerate();
                    self.note.clips.extend(clips.filter_map(|(at, waiting)| {
                        Some(Clip {
                            belongs_to: format!("{sender}/{id}/{at}"),
                            file: waiting.clip?,
                            day: waiting.day,
                        })
                    }));
                }
            }
        }
        let _ = self.save();
        self.sweep();
    }

    /// The next clip to send, and its sound.
    pub fn clip(&mut self, today: NaiveDate) -> Option<(Clip, Vec<u8>)> {
        if self.note.full == Some(today) {
            return None;
        }
        while let Some(clip) = self.note.clips.first().cloned() {
            if let Ok(sound) = fs::read(self.folder.join(&clip.file)) {
                return Some((clip, sound));
            }
            self.note.clips.remove(0);
        }
        None
    }

    pub fn clip_was(&mut self, clip: &Clip, said: Said, today: NaiveDate) {
        match said {
            Said::Later => return,
            Said::Full => self.note.full = Some(today),
            Said::Taken | Said::Never => self.note.clips.retain(|other| other != clip),
        }
        let _ = self.save();
        self.sweep();
    }

    /// Throws away what waits here.
    pub fn clear(&mut self) -> Result<(), String> {
        self.note.waiting.clear();
        self.note.batch = None;
        self.note.clips.clear();
        let saved = self.save();
        self.sweep();
        saved
    }

    /// Throws away what waits here, and has the server delete the rest. What is
    /// asked from now on goes under another id.
    pub fn forget(&mut self) -> Result<(), String> {
        self.note.forget.extend(self.note.sender.take());
        self.clear()
    }

    /// The first sender the server is still to forget.
    pub fn to_forget(&self) -> Option<String> {
        self.note.forget.first().cloned()
    }

    pub fn forgotten(&mut self, sender: &str) {
        self.note.forget.retain(|other| other != sender);
        let _ = self.save();
    }

    /// Whether there is anything to delete, here or on the server.
    pub fn has_shared(&self) -> bool {
        self.note.sender.is_some() || !self.note.waiting.is_empty() || !self.note.forget.is_empty()
    }
}

#[cfg(test)]
mod tests;
