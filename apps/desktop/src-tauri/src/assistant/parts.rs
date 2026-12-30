//! What the assistant needs on this computer, and getting it here.
//!
//! None of it comes with Sajilo: it is large, and only for those who ask. Each
//! part is one file in its own folder, there whole or not at all. While it
//! comes down it has another name, so a broken-off download goes on where it
//! stopped, also after a restart, and is never taken for a finished one.
//!
//! Where the parts come from is a [`Source`]. No released build has one yet.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use sajilo_api::assistant::{AssistantDownload, AssistantPart, AssistantParts};
use serde::{Deserialize, Serialize};

use AssistantPart::{Hears, ManVoice, Understands, WomanVoice};

type Result<T> = std::result::Result<T, String>;

const MB: u64 = 1024 * 1024;
/// How long to wait before asking again when the internet is away.
const RETRY: Duration = Duration::from_secs(5);
/// Which parts are wanted, which voice, and what was said to the offer.
const NOTE: &str = "parts.json";

/// Where the parts are downloaded from.
pub trait Source: Send + Sync {
    fn size(&self, part: AssistantPart) -> u64;

    /// Bytes free where `folder` is. A disk that won't say is not refused
    /// here; a write that fails says so later.
    fn room(&self, folder: &Path) -> u64 {
        folder
            .ancestors()
            .find(|folder| folder.exists())
            .and_then(|folder| fs4::available_space(folder).ok())
            .unwrap_or(u64::MAX)
    }

    /// Adds what is missing to the file at `to`, which may already hold the
    /// beginning, and calls `more` as it grows. Before saying it is done it
    /// checks that the file is the one that was meant. Returns soon after
    /// `stop` is set.
    fn fetch(
        &self,
        part: AssistantPart,
        to: &Path,
        stop: &AtomicBool,
        more: &dyn Fn(),
    ) -> std::result::Result<(), Broke>;
}

/// Why a download ended early.
#[derive(Debug, PartialEq, Eq)]
pub enum Broke {
    Stopped,
    Offline,
    Other(String),
}

/// What outlives a restart.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Note {
    agreed_at: Option<chrono::DateTime<chrono::Utc>>,
    voice: Option<AssistantPart>,
    queue: Vec<AssistantPart>,
    paused: bool,
    /// Said no to it, or had it and removed it: not offered again.
    declined: bool,
    /// Asked it something and got an answer.
    met: bool,
}

struct Now {
    note: Note,
    download: AssistantDownload,
    /// Everything asked for since nothing was on its way, for one percentage.
    batch: Vec<AssistantPart>,
    /// What didn't fit.
    refused: Vec<AssistantPart>,
    /// Ends the download that is running.
    stop: Arc<AtomicBool>,
    /// The last thing said to `changed`, so it only hears of differences.
    told: Option<AssistantParts>,
}

impl Now {
    fn voice(&self) -> AssistantPart {
        self.note.voice.unwrap_or(ManVoice)
    }
}

pub struct Parts {
    folder: PathBuf,
    source: &'static dyn Source,
    now: Mutex<Now>,
    /// Woken when a wait for the internet should end.
    woken: Condvar,
    /// Held by whoever writes or removes files: one at a time.
    files: Mutex<()>,
    changed: Box<dyn Fn(&AssistantParts) + Send + Sync>,
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

const fn file(part: AssistantPart) -> &'static str {
    match part {
        Understands => "understands",
        Hears => "hears",
        ManVoice => "man-voice",
        WomanVoice => "woman-voice",
    }
}

const fn is_voice(part: AssistantPart) -> bool {
    matches!(part, ManVoice | WomanVoice)
}

fn percent(done: u64, all: u64) -> u8 {
    u8::try_from(done * 100 / all.max(1)).map_or(100, |percent| percent.min(100))
}

impl Parts {
    /// Opens the folder. `changed` hears every change, from any thread.
    pub fn open(
        folder: PathBuf,
        source: &'static dyn Source,
        changed: impl Fn(&AssistantParts) + Send + Sync + 'static,
    ) -> Self {
        let mut note: Note = fs::read(folder.join(NOTE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        note.queue.retain(|part| !folder.join(file(*part)).exists());
        let download = match (note.queue.is_empty(), note.paused) {
            (true, _) => AssistantDownload::Idle,
            (false, true) => AssistantDownload::Paused,
            (false, false) => AssistantDownload::Running,
        };
        Self {
            now: Mutex::new(Now {
                batch: note.queue.clone(),
                note,
                download,
                refused: Vec::new(),
                stop: Arc::default(),
                told: None,
            }),
            folder,
            source,
            woken: Condvar::new(),
            files: Mutex::new(()),
            changed: Box::new(changed),
        }
    }

    pub fn has(&self, part: AssistantPart) -> bool {
        self.folder.join(file(part)).is_file()
    }

    fn partial(&self, part: AssistantPart) -> PathBuf {
        self.folder.join(format!("{}.part", file(part)))
    }

    /// Bytes of a part that are here, finished or not.
    fn here(&self, part: AssistantPart) -> u64 {
        if self.has(part) {
            return self.source.size(part);
        }
        fs::metadata(self.partial(part))
            .map_or(0, |file| file.len())
            .min(self.source.size(part))
    }

    fn still_needed(&self, parts: &[AssistantPart]) -> u64 {
        parts
            .iter()
            .map(|part| self.source.size(*part) - self.here(*part))
            .sum()
    }

    /// What is still missing before everything works.
    fn rest(&self, now: &Now) -> Vec<AssistantPart> {
        let mut rest = vec![Understands, Hears];
        if !self.has(ManVoice) && !self.has(WomanVoice) {
            rest.push(now.voice());
        }
        rest.retain(|part| !self.has(*part));
        rest
    }

    fn shown(&self, now: &Now) -> AssistantParts {
        let have: Vec<_> = [Understands, Hears, ManVoice, WomanVoice]
            .into_iter()
            .filter(|part| self.has(*part))
            .collect();
        let sizes = |parts: &[AssistantPart]| -> u64 {
            parts.iter().map(|part| self.source.size(*part)).sum()
        };
        let no_space = now.download == AssistantDownload::NoSpace;
        let room = if no_space {
            self.source.room(&self.folder)
        } else {
            0
        };
        AssistantParts {
            agreed: now.note.agreed_at.is_some(),
            complete: self.rest(now).is_empty(),
            queue: now.note.queue.clone(),
            download: now.download,
            percent: percent(
                now.batch.iter().map(|part| self.here(*part)).sum(),
                sizes(&now.batch),
            ),
            part_percent: now
                .note
                .queue
                .first()
                .map_or(0, |part| percent(self.here(*part), self.source.size(*part))),
            voice: now.voice(),
            short_mb: no_space.then(|| {
                let short = self.still_needed(&now.refused).saturating_sub(room);
                u32::try_from(short.div_ceil(MB)).unwrap_or(u32::MAX).max(1)
            }),
            fits_typing: no_space
                && !self.has(Understands)
                && self.still_needed(&[Understands]) <= room,
            on_disk_mb: u32::try_from(sizes(&have).div_ceil(MB)).unwrap_or(u32::MAX),
            offer: have.is_empty()
                && now.note.queue.is_empty()
                && !now.note.declined
                && !now.note.met,
            first: !now.note.met,
            have,
        }
    }

    pub fn state(&self) -> AssistantParts {
        self.shown(&lock(&self.now))
    }

    /// Tells the pages, if what they show is any different.
    fn tell(&self) {
        let shown = {
            let mut now = lock(&self.now);
            let shown = self.shown(&now);
            if now.told.as_ref() == Some(&shown) {
                return;
            }
            now.told = Some(shown.clone());
            shown
        };
        (self.changed)(&shown);
    }

    fn keep(&self, note: &Note) -> Result<()> {
        fs::create_dir_all(&self.folder).map_err(|error| error.to_string())?;
        let bytes = serde_json::to_vec(note).map_err(|error| error.to_string())?;
        fs::write(self.folder.join(NOTE), bytes).map_err(|error| error.to_string())
    }

    /// Starts downloading one part, or with `None` whatever is missing. Every
    /// part but understanding brings understanding along, first.
    ///
    /// Nothing is downloaded before the terms were agreed to, now or earlier.
    pub fn get(self: &Arc<Self>, part: Option<AssistantPart>, agreed: bool) -> Result<()> {
        let begin = {
            let mut now = lock(&self.now);
            if !agreed && now.note.agreed_at.is_none() {
                return Err("The terms and privacy page has to be agreed to first.".to_owned());
            }
            now.note.agreed_at.get_or_insert_with(chrono::Utc::now);
            if let Some(voice) = part.filter(|part| is_voice(*part)) {
                now.note.voice = Some(voice);
            }
            let mut wanted = match part {
                Some(Understands) => vec![Understands],
                Some(part) => vec![Understands, part],
                None => self.rest(&now),
            };
            wanted.retain(|part| !self.has(*part) && !now.note.queue.contains(part));
            let idle = now.note.queue.is_empty();
            let all: Vec<_> = now.note.queue.iter().chain(&wanted).copied().collect();
            if wanted.is_empty() {
                false
            } else if self.still_needed(&all) > self.source.room(&self.folder) {
                if idle {
                    now.refused = wanted;
                    now.download = AssistantDownload::NoSpace;
                } else {
                    return Err("There is not enough space for that.".to_owned());
                }
                false
            } else {
                if idle {
                    now.batch.clear();
                    now.note.paused = false;
                    now.download = AssistantDownload::Running;
                }
                now.batch.extend(&wanted);
                now.note.queue = all;
                idle
            }
        };
        let kept = self.keep(&lock(&self.now).note.clone());
        if begin && kept.is_ok() {
            self.begin();
        }
        self.tell();
        kept
    }

    /// Goes on with what an earlier run of the app was downloading.
    pub fn go_on(self: &Arc<Self>) {
        if lock(&self.now).download == AssistantDownload::Running {
            self.begin();
        }
    }

    pub fn pause(&self) -> Result<()> {
        self.halt(|now| {
            if !now.note.queue.is_empty() {
                now.note.paused = true;
                now.download = AssistantDownload::Paused;
            }
        })
    }

    /// Goes on after a pause or a failure.
    pub fn resume(self: &Arc<Self>) -> Result<()> {
        let stopped = matches!(
            lock(&self.now).download,
            AssistantDownload::Paused | AssistantDownload::Failed
        );
        if !stopped {
            return Ok(());
        }
        self.halt(|now| {
            now.note.paused = false;
            now.download = AssistantDownload::Running;
        })?;
        self.begin();
        Ok(())
    }

    /// Stops the download and forgets what had arrived of unfinished parts.
    /// Also puts away the message that there is no room.
    pub fn cancel(&self) -> Result<()> {
        self.halt(|now| {
            now.note.queue.clear();
            now.note.paused = false;
            now.batch.clear();
            now.refused.clear();
            now.download = AssistantDownload::Idle;
            if let Some(voice) = now.note.voice
                && !self.has(voice)
            {
                now.note.voice = self.a_voice();
            }
        })?;
        let _files = lock(&self.files);
        for part in [Understands, Hears, ManVoice, WomanVoice] {
            let _ = fs::remove_file(self.partial(part));
        }
        self.tell();
        Ok(())
    }

    fn a_voice(&self) -> Option<AssistantPart> {
        [ManVoice, WomanVoice]
            .into_iter()
            .find(|part| self.has(*part))
    }

    fn halt(&self, then: impl FnOnce(&mut Now)) -> Result<()> {
        let note = {
            let mut now = lock(&self.now);
            now.stop.store(true, Ordering::SeqCst);
            now.stop = Arc::default();
            then(&mut now);
            now.note.clone()
        };
        self.woken.notify_all();
        self.tell();
        self.keep(&note)
    }

    /// Removes a part. Without understanding the others do nothing, so they
    /// go with it. Not while something is on its way.
    pub fn remove(&self, part: AssistantPart) -> Result<()> {
        let _files = lock(&self.files);
        {
            let mut now = lock(&self.now);
            if !now.note.queue.is_empty() {
                return Err("Something is still being downloaded.".to_owned());
            }
            let gone: &[AssistantPart] = match part {
                Understands => &[Hears, ManVoice, WomanVoice, Understands],
                Hears => &[Hears],
                ManVoice => &[ManVoice],
                WomanVoice => &[WomanVoice],
            };
            for part in gone.iter().filter(|part| self.has(**part)) {
                fs::remove_file(self.folder.join(file(*part)))
                    .map_err(|error| error.to_string())?;
            }
            if !self.has(now.voice()) {
                now.note.voice = self.a_voice();
            }
            now.note.declined |= part == Understands;
            self.keep(&now.note)?;
        }
        self.tell();
        Ok(())
    }

    /// Speaks in a voice that is here, or in place of the other one that is
    /// still to come.
    pub fn speak_as(self: &Arc<Self>, voice: AssistantPart) -> Result<()> {
        let other = match voice {
            ManVoice => WomanVoice,
            WomanVoice => ManVoice,
            Understands | Hears => return Err("That isn't a voice.".to_owned()),
        };
        if self.has(voice) {
            return self.note(|note| note.voice = Some(voice));
        }
        if !lock(&self.now).note.queue.contains(&other) {
            return Err("That voice isn't on this computer.".to_owned());
        }
        self.halt(|now| {
            now.note.voice = Some(voice);
            let Now { note, batch, .. } = now;
            for part in note.queue.iter_mut().chain(batch) {
                if *part == other {
                    *part = voice;
                }
            }
        })?;
        {
            let _files = lock(&self.files);
            let _ = fs::remove_file(self.partial(other));
        }
        if matches!(
            lock(&self.now).download,
            AssistantDownload::Running | AssistantDownload::Offline
        ) {
            self.begin();
        }
        Ok(())
    }

    /// The offer was seen, and the answer was no.
    pub fn decline(&self) -> Result<()> {
        self.note(|note| note.declined = true)
    }

    /// It answered something. Only counts once it is here.
    pub fn met(&self) -> Result<()> {
        if lock(&self.now).note.met || !self.has(Understands) {
            return Ok(());
        }
        self.note(|note| note.met = true)
    }

    fn note(&self, change: impl FnOnce(&mut Note)) -> Result<()> {
        {
            let mut now = lock(&self.now);
            change(&mut now.note);
            self.keep(&now.note)?;
        }
        self.tell();
        Ok(())
    }

    fn begin(self: &Arc<Self>) {
        let parts = Arc::clone(self);
        let stop = Arc::clone(&lock(&self.now).stop);
        std::thread::spawn(move || parts.run(&stop));
    }

    /// Downloads the queue, one part after the other, until it is empty or
    /// `stop` is set. A run that was stopped may still be finishing its last
    /// write; `files` makes this one wait for it.
    fn run(&self, stop: &AtomicBool) {
        let _files = lock(&self.files);
        loop {
            let part = lock(&self.now).note.queue.first().copied();
            let Some(part) = part.filter(|_| !stop.load(Ordering::SeqCst)) else {
                return;
            };
            let to = self.partial(part);
            let result = self
                .source
                .fetch(part, &to, stop, &|| {
                    self.set(stop, AssistantDownload::Running);
                    self.tell();
                })
                .and_then(|()| {
                    fs::rename(&to, self.folder.join(file(part)))
                        .map_err(|error| Broke::Other(error.to_string()))
                });
            match result {
                Ok(()) => self.arrived(part),
                Err(Broke::Stopped) => return,
                Err(Broke::Offline) => {
                    self.set(stop, AssistantDownload::Offline);
                    self.tell();
                    let now = lock(&self.now);
                    let _ = self
                        .woken
                        .wait_timeout_while(now, RETRY, |_| !stop.load(Ordering::SeqCst));
                }
                Err(Broke::Other(error)) => {
                    eprintln!("sajilo: assistant download: {error}");
                    self.set(stop, AssistantDownload::Failed);
                    self.tell();
                    return;
                }
            }
        }
    }

    /// Says how it goes, unless this run was stopped meanwhile.
    fn set(&self, stop: &AtomicBool, download: AssistantDownload) {
        let mut now = lock(&self.now);
        if !stop.load(Ordering::SeqCst) {
            now.download = download;
        }
    }

    fn arrived(&self, part: AssistantPart) {
        {
            let mut now = lock(&self.now);
            now.note.queue.retain(|queued| *queued != part);
            if now.note.queue.is_empty() {
                now.batch.clear();
                now.note.paused = false;
                now.download = AssistantDownload::Idle;
            }
            if let Err(error) = self.keep(&now.note) {
                eprintln!("sajilo: assistant download: {error}");
            }
        }
        self.tell();
    }
}

/// Where this build gets the parts from.
#[cfg(debug_assertions)]
pub fn source() -> Option<&'static dyn Source> {
    Some(&super::stand_in::StandIn)
}

/// Where this build gets the parts from: nowhere yet.
#[cfg(not(debug_assertions))]
pub const fn source() -> Option<&'static dyn Source> {
    None
}

// With the stand-in as the source, which a release build doesn't have.
#[cfg(all(test, debug_assertions))]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::super::stand_in::StandIn;
    use super::*;

    /// A folder of its own for each test, gone afterwards.
    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            let folder =
                std::env::temp_dir().join(format!("sajilo-parts-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn parts(&self) -> Arc<Parts> {
            Arc::new(Parts::open(self.0.clone(), &StandIn, |_| {}))
        }

        fn mark(&self, name: &str, on: bool) {
            let mark = self.0.join(name);
            if on {
                fs::write(mark, "").unwrap();
            } else {
                fs::remove_file(mark).unwrap();
            }
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn until(parts: &Parts, download: AssistantDownload) -> AssistantParts {
        for _ in 0..500 {
            let state = parts.state();
            if state.download == download {
                return state;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("still {:?}, not {download:?}", parts.state());
    }

    #[test]
    fn nothing_is_downloaded_before_the_terms_are_agreed_to() {
        let folder = Folder::new();
        let parts = folder.parts();
        assert!(parts.get(None, false).is_err());
        assert!(parts.state().queue.is_empty());
        parts.get(None, true).unwrap();
        until(&parts, AssistantDownload::Idle);
        // Once is enough, also after a restart.
        assert!(folder.parts().state().agreed);
    }

    #[test]
    fn one_button_brings_everything_with_one_voice() {
        let folder = Folder::new();
        let parts = folder.parts();
        parts.get(None, true).unwrap();
        let state = until(&parts, AssistantDownload::Idle);
        assert_eq!(state.have, [Understands, Hears, ManVoice]);
        assert!(state.complete);
        assert_eq!(state.on_disk_mb, 10);
    }

    #[test]
    fn a_part_alone_brings_understanding_first() {
        let folder = Folder::new();
        folder.mark("offline", true);
        let parts = folder.parts();
        parts.get(Some(WomanVoice), true).unwrap();
        let state = until(&parts, AssistantDownload::Offline);
        assert_eq!(state.queue, [Understands, WomanVoice]);
        assert_eq!(state.voice, WomanVoice);
        folder.mark("offline", false);
        parts.pause().unwrap();
        parts.resume().unwrap();
        let state = until(&parts, AssistantDownload::Idle);
        assert_eq!(state.have, [Understands, WomanVoice]);
        assert!(!state.complete, "it can't hear yet");
    }

    #[test]
    fn a_broken_off_download_goes_on_where_it_was() {
        let folder = Folder::new();
        folder.mark("offline", true);
        let half = usize::try_from(StandIn.size(Understands) / 2).unwrap();
        fs::write(folder.0.join("understands.part"), vec![7; half]).unwrap();
        let parts = folder.parts();
        parts.get(Some(Understands), true).unwrap();
        let state = until(&parts, AssistantDownload::Offline);
        assert_eq!((state.percent, state.part_percent), (50, 50));
        assert!(state.have.is_empty(), "half a file is not a part");
        parts.pause().unwrap();

        // The app is closed and opened again.
        let parts = folder.parts();
        assert_eq!(parts.state().download, AssistantDownload::Paused);
        folder.mark("offline", false);
        parts.resume().unwrap();
        until(&parts, AssistantDownload::Idle);
        let whole = fs::read(folder.0.join("understands")).unwrap();
        assert_eq!(whole.len() as u64, StandIn.size(Understands));
        assert_eq!(whole[half - 1], 7, "the first half was kept");
    }

    #[test]
    fn a_full_disk_is_said_before_anything_is_downloaded() {
        let folder = Folder::new();
        folder.mark("full", true);
        let parts = folder.parts();
        parts.get(None, true).unwrap();
        let state = parts.state();
        assert_eq!(state.download, AssistantDownload::NoSpace);
        assert_eq!((state.short_mb, state.fits_typing), (Some(4), true));
        assert!(!folder.0.join("understands.part").exists());
        folder.mark("full", false);
        parts.get(None, true).unwrap();
        assert!(until(&parts, AssistantDownload::Idle).complete);
    }

    #[test]
    fn cancelling_leaves_nothing_half_done() {
        let folder = Folder::new();
        folder.mark("offline", true);
        fs::write(folder.0.join("understands.part"), "half").unwrap();
        let parts = folder.parts();
        parts.get(None, true).unwrap();
        until(&parts, AssistantDownload::Offline);
        parts.cancel().unwrap();
        let state = parts.state();
        assert_eq!(state.download, AssistantDownload::Idle);
        assert!(state.queue.is_empty());
        assert!(!folder.0.join("understands.part").exists());
    }

    #[test]
    fn it_is_offered_until_there_is_an_answer() {
        let folder = Folder::new();
        let parts = folder.parts();
        assert!(parts.state().offer);
        parts.met().unwrap();
        assert!(parts.state().first, "nothing is here that could answer");
        parts.decline().unwrap();
        assert!(!folder.parts().state().offer, "also after a restart");

        // Removed is a no as well, and what was asked before stays known.
        let folder = Folder::new();
        let parts = folder.parts();
        parts.get(None, true).unwrap();
        assert!(!parts.state().offer, "it is on its way");
        assert!(until(&parts, AssistantDownload::Idle).first);
        parts.met().unwrap();
        assert!(!parts.state().first);
        parts.remove(Understands).unwrap();
        assert!(!parts.state().offer);
    }

    #[test]
    fn another_voice_can_be_chosen_while_it_downloads() {
        let folder = Folder::new();
        folder.mark("offline", true);
        let parts = folder.parts();
        parts.get(None, true).unwrap();
        until(&parts, AssistantDownload::Offline);
        parts.speak_as(WomanVoice).unwrap();
        let state = parts.state();
        assert_eq!(state.queue, [Understands, Hears, WomanVoice]);
        assert_eq!(state.voice, WomanVoice);
        folder.mark("offline", false);
        // Paused, it stays so.
        parts.pause().unwrap();
        parts.speak_as(ManVoice).unwrap();
        assert_eq!(parts.state().download, AssistantDownload::Paused);
        parts.speak_as(WomanVoice).unwrap();
        parts.resume().unwrap();
        let state = until(&parts, AssistantDownload::Idle);
        assert_eq!(state.have, [Understands, Hears, WomanVoice]);
        assert!(state.complete);
    }

    #[test]
    fn removing_understanding_removes_the_rest() {
        let folder = Folder::new();
        let parts = folder.parts();
        parts.get(None, true).unwrap();
        until(&parts, AssistantDownload::Idle);
        parts.get(Some(WomanVoice), false).unwrap();
        assert_eq!(until(&parts, AssistantDownload::Idle).voice, WomanVoice);
        parts.remove(WomanVoice).unwrap();
        assert_eq!(parts.state().voice, ManVoice, "the one still here");
        assert!(parts.speak_as(WomanVoice).is_err());
        parts.remove(Understands).unwrap();
        let state = parts.state();
        assert!(state.have.is_empty());
        assert_eq!(state.on_disk_mb, 0);
    }

    #[test]
    fn pages_hear_only_of_differences() {
        static TOLD: AtomicUsize = AtomicUsize::new(0);
        let folder = Folder::new();
        let parts = Arc::new(Parts::open(folder.0.clone(), &StandIn, |_| {
            TOLD.fetch_add(1, Ordering::SeqCst);
        }));
        parts.get(Some(Understands), true).unwrap();
        until(&parts, AssistantDownload::Idle);
        std::thread::sleep(Duration::from_millis(50));
        let told = TOLD.load(Ordering::SeqCst);
        parts.tell();
        assert_eq!(TOLD.load(Ordering::SeqCst), told);
    }
}
