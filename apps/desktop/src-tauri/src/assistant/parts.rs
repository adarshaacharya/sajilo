//! What the assistant needs on this computer, getting it here, and keeping it
//! up to date.
//!
//! None of it comes with Sajilo: it is large, and only for those who ask. Each
//! part is a [`Release`] of one or more files. A file is kept under its own
//! hash, so two releases share what is the same in them, and a new one only
//! costs what is new. While a file comes down it has another name, so a
//! broken-off download goes on where it stopped, also after a restart, and is
//! never taken for a finished one.
//!
//! A part is here once the note says which release of it is in use. That is
//! the one thing an update changes, at its very end: until the new release is
//! whole and has been tried, the old one goes on working.
//!
//! Where the parts come from is a [`Source`].

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use sajilo_api::assistant::{
    AssistantDownload, AssistantPart, AssistantParts, AssistantToGet, AssistantUpdate,
    AssistantUpdateStep,
};
use sajilo_api::assistant_releases::{FileRole, Release, ReleaseFile};
use serde::{Deserialize, Serialize};

use AssistantPart::{Hears, ManVoice, Understands, WomanVoice};

type Result<T> = std::result::Result<T, String>;

/// As data packs and disks count it, and a thousand of them are a gigabyte.
const MB: u64 = 1_000_000;
/// How long to wait before asking again when the internet is away: at first,
/// and at most.
const RETRY: Duration = Duration::from_secs(5);
const RETRY_AT_MOST: Duration = Duration::from_secs(60);
/// The most an update may download without being asked. A phone's data pack
/// survives this much; a whole new model is several times larger, and waits
/// for a press.
const BY_ITSELF: u64 = 200 * MB;
/// How long an update rests after one that couldn't be had.
const REST: Duration = Duration::from_secs(24 * 60 * 60);
/// And after one that couldn't be tried, because the window was open or the
/// computer had no memory left for it.
const REST_TRIAL: Duration = Duration::from_secs(10 * 60);
/// How many releases that didn't work are remembered.
const FAILED: usize = 8;
/// Which releases are here, which parts are wanted, which voice, and what was
/// said to the offer.
const NOTE: &str = "parts.json";
/// A folder beside them, for what the model makes of its lists of actions. It
/// can always be made again.
pub const LISTS: &str = "lists";

/// Where the parts are downloaded from.
pub trait Source: Send + Sync {
    /// The release of `part` that this Sajilo should have now.
    fn release(&self, part: AssistantPart) -> Option<Release>;

    /// Bytes free where `folder` is. A disk that won't say is not refused
    /// here; a write that fails says so later.
    fn room(&self, folder: &Path) -> u64 {
        folder
            .ancestors()
            .find(|folder| folder.exists())
            .and_then(|folder| fs4::available_space(folder).ok())
            .unwrap_or(u64::MAX)
    }

    /// Whether this computer could use `part`. Can take half a minute: the
    /// system looks a program over before its first start.
    fn runs(&self, _part: AssistantPart, _folder: &Path) -> bool {
        true
    }

    /// Whether the user pays for what is downloaded, or may only have so much
    /// of it, as far as the computer knows.
    fn is_limited(&self, folder: &Path) -> bool;

    /// Adds what is missing to the file at `to`, which may already hold the
    /// beginning, and calls `more` as it grows. Before saying it is done it
    /// checks that the file is the one that was meant. Returns soon after
    /// `stop` is set.
    fn fetch(
        &self,
        file: &ReleaseFile,
        to: &Path,
        stop: &AtomicBool,
        more: &(dyn Fn() + Sync),
    ) -> std::result::Result<(), Broke>;
}

/// Why a download ended early.
#[derive(Debug, PartialEq, Eq)]
pub enum Broke {
    Stopped,
    Offline,
    Other(String),
}

/// What came of trying a new release.
#[derive(Debug, PartialEq, Eq)]
pub enum Tried {
    Works,
    /// This is not the moment, or nothing can be said about it now.
    Later,
    /// It is no good on this computer.
    Fails(String),
}

/// The files of one release, by what they are for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Files {
    pub model: PathBuf,
    pub trained: Option<PathBuf>,
    /// Only while the user wants what it does.
    pub letters: Option<PathBuf>,
    pub words: Option<PathBuf>,
    pub names: Option<PathBuf>,
    pub settings: Option<PathBuf>,
    /// See [`Release::sure_from`].
    pub sure_from: Option<f64>,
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
    /// The release of each part that is here and in use.
    here: BTreeMap<AssistantPart, Release>,
    /// The one before it, as far as it is small, to go back to without a
    /// download.
    before: BTreeMap<AssistantPart, Release>,
    /// What was tried and didn't work: not downloaded again.
    failed: Vec<Release>,
    /// Updates the user pressed the button for, until they are here: a large
    /// one can take longer than a day's work at the computer.
    asked: Vec<Release>,
    /// Those the user has seen and wants to hear no more of on Today.
    hidden: Vec<Release>,
    /// Small updates wait for a press too.
    updates_by_hand: bool,
    /// English words are shown in English letters.
    english_letters: bool,
}

impl Note {
    fn in_folder(folder: &Path) -> Self {
        fs::read(folder.join(NOTE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Whether a release kept here has a file by this name.
    fn uses(&self, sha256: &str) -> bool {
        self.here
            .values()
            .chain(self.before.values())
            .flat_map(|release| &release.files)
            .any(|file| file.sha256 == sha256)
    }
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
    /// What an update is doing, while one is.
    updating: Option<Updating>,
    /// Ends the update that is running.
    stop_update: Arc<AtomicBool>,
    /// After an update that came to nothing, none is begun by itself until
    /// then: a wrong file on a server would be downloaded every hour.
    update_after: Option<Instant>,
    /// The last thing said to `changed`, so it only hears of differences.
    told: Option<AssistantParts>,
}

#[derive(Clone)]
struct Updating {
    release: Release,
    /// Of what wasn't here when it began.
    all: u64,
    trying: bool,
    offline: bool,
}

impl Now {
    fn voice(&self) -> AssistantPart {
        self.note.voice.unwrap_or(ManVoice)
    }
}

type Changed = Box<dyn Fn(&AssistantParts) + Send + Sync>;
type Try = Box<dyn Fn(AssistantPart, &Files) -> Tried + Send + Sync>;

pub struct Parts {
    folder: PathBuf,
    source: &'static dyn Source,
    now: Mutex<Now>,
    /// Woken when a wait for the internet should end.
    woken: Condvar,
    /// Held by whoever writes or removes files: one at a time.
    files: Mutex<()>,
    changed: Changed,
    try_out: Try,
}

/// What is on this computer. Empty in a build without an engine.
static PARTS: OnceLock<Arc<Parts>> = OnceLock::new();

pub fn open_once(open: impl FnOnce() -> Parts) -> &'static Arc<Parts> {
    PARTS.get_or_init(|| Arc::new(open()))
}

pub fn get() -> Option<&'static Arc<Parts>> {
    PARTS.get()
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

fn is_among(releases: &[Release], release: &Release) -> bool {
    releases.iter().any(|one| one.is_same(release))
}

const PARTS_THERE_ARE: [AssistantPart; 4] = [Understands, Hears, ManVoice, WomanVoice];

const fn is_voice(part: AssistantPart) -> bool {
    matches!(part, ManVoice | WomanVoice)
}

fn percent(done: u64, all: u64) -> u8 {
    u8::try_from(done * 100 / all.max(1)).map_or(100, |percent| percent.min(100))
}

fn in_mb(bytes: u64) -> u32 {
    u32::try_from(bytes.div_ceil(MB)).unwrap_or(u32::MAX)
}

impl Parts {
    /// Opens the folder. `changed` hears every change, from any thread, and
    /// `try_out` says whether a new release works before it is used.
    pub fn open(
        folder: PathBuf,
        source: &'static dyn Source,
        changed: impl Fn(&AssistantParts) + Send + Sync + 'static,
        try_out: impl Fn(AssistantPart, &Files) -> Tried + Send + Sync + 'static,
    ) -> Self {
        let mut note = Note::in_folder(&folder);
        let whole = |release: &Release| {
            release
                .files
                .iter()
                .all(|file| folder.join(&file.sha256).is_file())
        };
        note.here.retain(|_, release| whole(release));
        note.before.retain(|_, release| whole(release));
        let here: Vec<_> = note.here.keys().copied().collect();
        note.queue.retain(|part| !here.contains(part));
        let download = match (note.queue.is_empty(), note.paused) {
            (true, _) => AssistantDownload::Idle,
            (false, true) => AssistantDownload::Paused,
            (false, false) => AssistantDownload::Running,
        };
        let parts = Self {
            now: Mutex::new(Now {
                batch: note.queue.clone(),
                note,
                download,
                refused: Vec::new(),
                stop: Arc::default(),
                updating: None,
                stop_update: Arc::default(),
                update_after: None,
                told: None,
            }),
            folder,
            source,
            woken: Condvar::new(),
            files: Mutex::new(()),
            changed: Box::new(changed),
            try_out: Box::new(try_out),
        };
        parts.tidy();
        parts
    }

    /// Removes files that no release here or on its way has: left by one that
    /// was replaced while a program still had them open, or never finished.
    fn tidy(&self) {
        let now = lock(&self.now);
        let coming: Vec<_> = PARTS_THERE_ARE
            .into_iter()
            .filter_map(|part| self.source.release(part))
            .collect();
        for name in fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
        {
            let sha256 = name.strip_suffix(".part").unwrap_or(&name);
            let is_ours = sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit());
            let is_coming = coming
                .iter()
                .flat_map(|release| &release.files)
                .any(|file| file.sha256 == sha256);
            if is_ours && !is_coming && !now.note.uses(sha256) {
                let _ = fs::remove_file(self.folder.join(name));
            }
        }
    }

    pub fn has(&self, part: AssistantPart) -> bool {
        lock(&self.now).note.here.contains_key(&part)
    }

    /// The files of a part that is here.
    pub fn files(&self, part: AssistantPart) -> Option<Files> {
        let now = lock(&self.now);
        let here = now.note.here.get(&part)?;
        // What the list says of the same files may have been put right since.
        let listed = self.source.release(part).filter(|new| new.is_same(here));
        Some(self.files_of(listed.as_ref().unwrap_or(here), now.note.english_letters))
    }

    /// The files of the voice answers are spoken in, if it is here.
    pub fn voice_files(&self) -> Option<Files> {
        let voice = lock(&self.now).voice();
        self.files(voice)
    }

    fn files_of(&self, release: &Release, english_letters: bool) -> Files {
        let at = |role| {
            release
                .file(role)
                .map(|file| self.folder.join(&file.sha256))
        };
        Files {
            model: at(FileRole::Model).unwrap_or_default(),
            trained: at(FileRole::Trained),
            letters: at(FileRole::Letters).filter(|_| english_letters),
            words: at(FileRole::Words),
            names: at(FileRole::Names),
            settings: at(FileRole::Settings),
            sure_from: release.sure_from,
        }
    }

    fn partial(&self, file: &ReleaseFile) -> PathBuf {
        self.folder.join(format!("{}.part", file.sha256))
    }

    /// Bytes of a release that are here, finished or not.
    fn bytes_here(&self, release: &Release) -> u64 {
        release
            .files
            .iter()
            .map(|file| {
                if self.folder.join(&file.sha256).is_file() {
                    return file.size;
                }
                fs::metadata(self.partial(file)).map_or(0, |part| part.len().min(file.size))
            })
            .sum()
    }

    fn missing(&self, release: &Release) -> u64 {
        release.size() - self.bytes_here(release)
    }

    /// How large a part is and how much of it is here: the release in use, or
    /// the one it would be.
    fn sizes(&self, note: &Note, part: AssistantPart) -> (u64, u64) {
        if let Some(release) = note.here.get(&part) {
            return (release.size(), release.size());
        }
        self.source.release(part).map_or((0, 0), |release| {
            (release.size(), self.bytes_here(&release))
        })
    }

    fn still_needed(&self, note: &Note, parts: &[AssistantPart]) -> u64 {
        parts
            .iter()
            .map(|part| self.sizes(note, *part))
            .map(|(all, here)| all - here)
            .sum()
    }

    /// What is still missing before everything works.
    fn rest(now: &Now) -> Vec<AssistantPart> {
        let here = &now.note.here;
        let mut rest = vec![Understands, Hears];
        if !here.contains_key(&ManVoice) && !here.contains_key(&WomanVoice) {
            rest.push(now.voice());
        }
        rest.retain(|part| !here.contains_key(part));
        rest
    }

    /// What asking for `part` brings, or with `None` whatever is missing.
    /// Every part but understanding brings understanding along, first.
    fn brings(now: &Now, part: Option<AssistantPart>) -> Vec<AssistantPart> {
        let mut parts = match part {
            Some(Understands) => vec![Understands],
            Some(part) => vec![Understands, part],
            None => Self::rest(now),
        };
        parts.retain(|part| !now.note.here.contains_key(part));
        parts
    }

    /// How much asking for `part` would download, or `None` if it can't be.
    fn to_get(&self, now: &Now, part: Option<AssistantPart>) -> Option<u32> {
        Self::brings(now, part)
            .into_iter()
            .map(|part| Some(self.missing(&self.source.release(part)?)))
            .sum::<Option<u64>>()
            .map(in_mb)
    }

    fn shown(&self, now: &Now) -> AssistantParts {
        let note = &now.note;
        let have: Vec<_> = note.here.keys().copied().collect();
        let no_space = now.download == AssistantDownload::NoSpace;
        let room = if no_space {
            self.source.room(&self.folder)
        } else {
            0
        };
        let (mut all, mut here) = (0, 0);
        for part in &now.batch {
            let (size, got) = self.sizes(note, *part);
            all += size;
            here += got;
        }
        AssistantParts {
            agreed: note.agreed_at.is_some(),
            complete: Self::rest(now).is_empty(),
            queue: note.queue.clone(),
            download: now.download,
            percent: percent(here, all),
            part_percent: note.queue.first().map_or(0, |part| {
                let (all, here) = self.sizes(note, *part);
                percent(here, all)
            }),
            voice: now.voice(),
            short_mb: no_space
                .then(|| in_mb(self.still_needed(note, &now.refused).saturating_sub(room)).max(1)),
            fits_typing: no_space
                && !have.contains(&Understands)
                && self.still_needed(note, &[Understands]) <= room,
            to_get: AssistantToGet {
                typing: self.to_get(now, Some(Understands)),
                speaking: self.to_get(now, Some(Hears)),
                everything: self.to_get(now, None),
            },
            on_disk_mb: in_mb(note.here.values().map(Release::size).sum()),
            offer: have.is_empty() && note.queue.is_empty() && !note.declined && !note.met,
            first: !note.met,
            version: note.here.get(&Understands).map(|one| one.version.clone()),
            update: self.update_shown(now),
            updates_itself: !note.updates_by_hand,
            english_letters: note
                .here
                .get(&Understands)
                .filter(|_| note.here.contains_key(&Hears))
                .and_then(|release| release.file(FileRole::Letters))
                .map(|_| note.english_letters),
            have,
        }
    }

    fn update_shown(&self, now: &Now) -> Option<AssistantUpdate> {
        if let Some(updating) = &now.updating {
            let missing = self.missing(&updating.release);
            return Some(AssistantUpdate {
                step: if updating.trying {
                    AssistantUpdateStep::Trying
                } else if updating.offline {
                    AssistantUpdateStep::WaitsForInternet
                } else {
                    AssistantUpdateStep::Running
                },
                mb: in_mb(missing),
                percent: percent(updating.all.saturating_sub(missing), updating.all),
                hidden: true,
            });
        }
        // Several at once are one update to the user.
        let newer = self.newer(&now.note);
        let missing: Vec<u64> = newer
            .iter()
            .map(|(_, release)| self.missing(release))
            .collect();
        let all: u64 = missing.iter().sum();
        // Nothing left to download: it is tried when the time is right, and
        // there is nothing for the user to do.
        if all == 0 {
            return None;
        }
        let step = if all > self.source.room(&self.folder) {
            AssistantUpdateStep::NoSpace
        } else if now.note.updates_by_hand || missing.iter().any(|size| *size > BY_ITSELF) {
            AssistantUpdateStep::Waits
        } else {
            AssistantUpdateStep::WaitsForInternet
        };
        Some(AssistantUpdate {
            step,
            mb: in_mb(all),
            percent: 0,
            hidden: newer
                .iter()
                .all(|(_, release)| is_among(&now.note.hidden, release)),
        })
    }

    /// Releases that should take the place of what is here.
    fn newer(&self, note: &Note) -> Vec<(AssistantPart, Release)> {
        note.here
            .iter()
            .filter_map(|(part, here)| {
                let new = self.source.release(*part)?;
                let is_new = !new.is_same(here) && !is_among(&note.failed, &new);
                is_new.then_some((*part, new))
            })
            .collect()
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
        // In one go: this says what is here, and half of it would say nothing.
        let half = self.folder.join("parts.json.part");
        fs::write(&half, bytes).map_err(|error| error.to_string())?;
        fs::rename(half, self.folder.join(NOTE)).map_err(|error| error.to_string())
    }

    /// Starts downloading one part, or with `None` whatever is missing, and
    /// what it [`Self::brings`] along.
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
            let mut wanted = Self::brings(&now, part);
            wanted.retain(|part| !now.note.queue.contains(part));
            if wanted
                .iter()
                .any(|part| self.source.release(*part).is_none())
            {
                return Err("There is nothing to download for that yet.".to_owned());
            }
            let idle = now.note.queue.is_empty();
            let all: Vec<_> = now.note.queue.iter().chain(&wanted).copied().collect();
            if wanted.is_empty() {
                false
            } else if self.still_needed(&now.note, &all) > self.source.room(&self.folder) {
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
                && !now.note.here.contains_key(&voice)
            {
                now.note.voice = Self::a_voice(&now.note);
            }
        })?;
        self.halt_update();
        let _files = lock(&self.files);
        for part in PARTS_THERE_ARE {
            self.forget_partial(part);
        }
        self.tell();
        Ok(())
    }

    fn a_voice(note: &Note) -> Option<AssistantPart> {
        [ManVoice, WomanVoice]
            .into_iter()
            .find(|part| note.here.contains_key(part))
    }

    /// Removes what had arrived of a part that isn't here.
    fn forget_partial(&self, part: AssistantPart) {
        for file in self
            .source
            .release(part)
            .iter()
            .flat_map(|release| &release.files)
        {
            let _ = fs::remove_file(self.partial(file));
            // A whole file of a part that isn't: nothing uses it either.
            if !lock(&self.now).note.uses(&file.sha256) {
                let _ = fs::remove_file(self.folder.join(&file.sha256));
            }
        }
    }

    /// Ends an update that is running, so that its files are free. What had
    /// arrived stays, and the next look goes on with it.
    fn halt_update(&self) {
        let mut now = lock(&self.now);
        now.stop_update.store(true, Ordering::SeqCst);
        now.stop_update = Arc::default();
        drop(now);
        self.woken.notify_all();
    }

    fn halt(&self, then: impl FnOnce(&mut Now)) -> Result<()> {
        let kept = {
            let mut now = lock(&self.now);
            now.stop.store(true, Ordering::SeqCst);
            now.stop = Arc::default();
            then(&mut now);
            // Before anyone else can change it: an update may be writing too.
            self.keep(&now.note)
        };
        self.woken.notify_all();
        self.tell();
        kept
    }

    /// Removes a part. Without understanding the others do nothing, so they
    /// go with it. Not while something is on its way.
    pub fn remove(&self, part: AssistantPart) -> Result<()> {
        if !lock(&self.now).note.queue.is_empty() {
            return Err("Something is still being downloaded.".to_owned());
        }
        self.halt_update();
        let _files = lock(&self.files);
        let gone: Vec<Release> = {
            let mut now = lock(&self.now);
            if !now.note.queue.is_empty() {
                return Err("Something is still being downloaded.".to_owned());
            }
            let parts: &[AssistantPart] = match part {
                Understands => &PARTS_THERE_ARE,
                Hears => &[Hears],
                ManVoice => &[ManVoice],
                WomanVoice => &[WomanVoice],
            };
            let mut gone = Vec::new();
            for part in parts {
                gone.extend(now.note.here.remove(part));
                gone.extend(now.note.before.remove(part));
                gone.extend(self.source.release(*part));
            }
            if !now.note.here.contains_key(&now.voice()) {
                now.note.voice = Self::a_voice(&now.note);
            }
            now.note.declined |= part == Understands;
            self.keep(&now.note)?;
            gone
        };
        let removed = self.discard(&gone);
        if part == Understands {
            let _ = fs::remove_dir_all(self.folder.join(LISTS));
        }
        self.tell();
        removed
    }

    /// Removes the files of `releases` that no other one uses.
    fn discard(&self, releases: &[Release]) -> Result<()> {
        let mut removed = Ok(());
        for file in releases.iter().flat_map(|release| &release.files) {
            if lock(&self.now).note.uses(&file.sha256) {
                continue;
            }
            let _ = fs::remove_file(self.partial(file));
            let whole = self.folder.join(&file.sha256);
            if whole.exists()
                && let Err(error) = fs::remove_file(whole)
            {
                removed = Err(error.to_string());
            }
        }
        removed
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
            self.forget_partial(other);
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
        let first = {
            let note = &lock(&self.now).note;
            !note.met && note.here.contains_key(&Understands)
        };
        if !first {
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
        // What was asked for goes before what comes by itself.
        self.halt_update();
        let parts = Arc::clone(self);
        let stop = Arc::clone(&lock(&self.now).stop);
        std::thread::spawn(move || parts.run(&stop));
    }

    /// Takes out of the queue what this computer can't use, and adds the rest
    /// to `runs`. Better now than after two gigabytes, and better here than
    /// while the button is pressed: it can take long.
    fn leave_out_what_cant_run(&self, stop: &AtomicBool, runs: &mut Vec<AssistantPart>) {
        let mut queue = lock(&self.now).note.queue.clone();
        queue.retain(|part| !runs.contains(part));
        for part in queue {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            if self.source.runs(part, &self.folder) {
                runs.push(part);
                continue;
            }
            {
                let mut now = lock(&self.now);
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                let Now { note, batch, .. } = &mut *now;
                // A voice is only left out; without understanding, nothing
                // else is of any use.
                note.queue
                    .retain(|queued| *queued != part && part != Understands);
                batch.retain(|asked| *asked != part);
                if note.queue.is_empty() {
                    batch.clear();
                    now.download = AssistantDownload::CantRun;
                }
                if let Err(error) = self.keep(&now.note) {
                    eprintln!("sajilo: assistant download: {error}");
                }
            }
            self.tell();
        }
    }

    /// Downloads the queue, one part after the other, until it is empty or
    /// `stop` is set.
    fn run(&self, stop: &AtomicBool) {
        let mut wait = RETRY;
        let mut runs = Vec::new();
        loop {
            // Without `files`, so that whoever cancels doesn't wait for it.
            self.leave_out_what_cant_run(stop, &mut runs);
            // A run that was stopped may still be finishing its last write.
            let _files = lock(&self.files);
            let part = lock(&self.now).note.queue.first().copied();
            let Some(part) = part.filter(|_| !stop.load(Ordering::SeqCst)) else {
                return;
            };
            let result = self
                .source
                .release(part)
                .ok_or_else(|| Broke::Other("it is no longer offered".to_owned()))
                .and_then(|release| {
                    self.bring(&release, stop, &|| {
                        self.set(stop, AssistantDownload::Running);
                        self.tell();
                    })?;
                    Ok(release)
                });
            match result {
                Ok(release) => {
                    wait = RETRY;
                    self.arrived(part, release);
                }
                Err(Broke::Stopped) => return,
                Err(Broke::Offline) => {
                    self.set(stop, AssistantDownload::Offline);
                    self.tell();
                    let now = lock(&self.now);
                    let _ = self
                        .woken
                        .wait_timeout_while(now, wait, |_| !stop.load(Ordering::SeqCst));
                    wait = (wait * 2).min(RETRY_AT_MOST);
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

    /// Downloads the files of a release that aren't here.
    fn bring(
        &self,
        release: &Release,
        stop: &AtomicBool,
        more: &(dyn Fn() + Sync),
    ) -> std::result::Result<(), Broke> {
        fs::create_dir_all(&self.folder).map_err(|error| Broke::Other(error.to_string()))?;
        for file in &release.files {
            let whole = self.folder.join(&file.sha256);
            if whole.is_file() {
                continue;
            }
            let half = self.partial(file);
            self.source.fetch(file, &half, stop, more)?;
            fs::rename(half, whole).map_err(|error| Broke::Other(error.to_string()))?;
        }
        Ok(())
    }

    /// Looks for newer releases of what is here, and gets the small ones in
    /// the background, and a large one that was asked for.
    pub fn update(self: &Arc<Self>) {
        let parts = Arc::clone(self);
        std::thread::spawn(move || {
            // Whoever has the files is busy with something more urgent, or
            // with this.
            if let Ok(_files) = parts.files.try_lock() {
                parts.run_updates();
            }
        });
    }

    /// Gets all there is now, however large it is.
    pub fn update_now(self: &Arc<Self>) -> Result<()> {
        self.ask_for_updates()?;
        self.update_soon();
        Ok(())
    }

    fn ask_for_updates(&self) -> Result<()> {
        self.note(|note| {
            let newer = self.newer(note);
            note.asked = newer.into_iter().map(|(_, release)| release).collect();
        })
    }

    /// Unlike [`Self::update`], waits for one that is about to end.
    fn update_soon(self: &Arc<Self>) {
        let parts = Arc::clone(self);
        std::thread::spawn(move || {
            let _files = lock(&parts.files);
            parts.run_updates();
        });
    }

    /// Stops the update that is running. What had arrived stays; a small one
    /// goes on by itself tomorrow.
    pub fn stop_update(&self) -> Result<()> {
        lock(&self.now).update_after = Some(Instant::now() + REST);
        let kept = self.note(|note| note.asked.clear());
        self.halt_update();
        kept
    }

    /// The user has seen that there is one, and isn't told on Today again.
    pub fn hide_update(&self) -> Result<()> {
        self.note(|note| {
            let newer = self.newer(note);
            note.hidden = newer.into_iter().map(|(_, release)| release).collect();
        })
    }

    /// Whether small updates come by themselves.
    pub fn update_itself(self: &Arc<Self>, itself: bool) -> Result<()> {
        self.note(|note| note.updates_by_hand = !itself)?;
        if itself {
            lock(&self.now).update_after = None;
        } else {
            self.halt_update();
        }
        // Also when it was switched off: one that was asked for goes on.
        self.update_soon();
        Ok(())
    }

    /// Whether English words are shown in English letters.
    pub fn write_english_letters(&self, english: bool) -> Result<()> {
        self.note(|note| note.english_letters = english)
    }

    /// For whoever holds `files`.
    fn run_updates(&self) {
        let stop = Arc::clone(&lock(&self.now).stop_update);
        while let Some((part, release)) = self.next_update() {
            let done = self.update_one(part, release, &stop);
            lock(&self.now).updating = None;
            self.tell();
            if !done {
                break;
            }
        }
        // Also where nothing was downloaded: there may be one to ask about.
        self.tell();
    }

    /// The next one to get now, if there is any.
    fn next_update(&self) -> Option<(AssistantPart, Release)> {
        let now = lock(&self.now);
        // Not before what is missing altogether.
        if !now.note.queue.is_empty() {
            return None;
        }
        let rested = now.update_after.is_none_or(|after| after <= Instant::now());
        let by_itself = rested && !now.note.updates_by_hand;
        let room = self.source.room(&self.folder);
        self.newer(&now.note).into_iter().find(|(_, release)| {
            let missing = self.missing(release);
            if missing == 0 {
                return rested;
            }
            missing <= room
                && (is_among(&now.note.asked, release)
                    || (by_itself && missing <= BY_ITSELF && !self.source.is_limited(&self.folder)))
        })
    }

    /// Gets one release, tries it and puts it in place of the old one. Not
    /// `true` when there is no point in going on now.
    fn update_one(&self, part: AssistantPart, release: Release, stop: &AtomicBool) -> bool {
        let updating = |trying, offline| {
            let mut now = lock(&self.now);
            let all = now
                .updating
                .as_ref()
                .map_or_else(|| self.missing(&release), |updating| updating.all);
            now.updating = Some(Updating {
                release: release.clone(),
                all,
                trying,
                offline,
            });
        };
        let mut wait = RETRY;
        loop {
            updating(false, false);
            self.tell();
            match self.bring(&release, stop, &|| self.tell()) {
                Ok(()) => break,
                Err(Broke::Stopped) => return false,
                Err(Broke::Offline) => {
                    let now = lock(&self.now);
                    // Nobody waits for one that comes by itself: the next look
                    // goes on with it.
                    if !is_among(&now.note.asked, &release) {
                        return false;
                    }
                    drop(now);
                    updating(false, true);
                    self.tell();
                    let now = lock(&self.now);
                    let _ = self
                        .woken
                        .wait_timeout_while(now, wait, |_| !stop.load(Ordering::SeqCst));
                    wait = (wait * 2).min(RETRY_AT_MOST);
                }
                Err(Broke::Other(error)) => {
                    eprintln!("sajilo: assistant update: {error}");
                    let mut now = lock(&self.now);
                    now.update_after = Some(Instant::now() + REST);
                    now.note.asked.retain(|asked| !asked.is_same(&release));
                    let _ = self.keep(&now.note);
                    return false;
                }
            }
        }
        updating(true, false);
        self.tell();
        let letters = lock(&self.now).note.english_letters;
        let tried = (self.try_out)(part, &self.files_of(&release, letters));
        if stop.load(Ordering::SeqCst) {
            return false;
        }
        match tried {
            Tried::Works => return self.replace(part, release),
            Tried::Later => {
                lock(&self.now).update_after = Some(Instant::now() + REST_TRIAL);
                return false;
            }
            Tried::Fails(error) => {
                eprintln!("sajilo: assistant update {}: {error}", release.version);
                let kept = {
                    let mut now = lock(&self.now);
                    let failed = &mut now.note.failed;
                    if failed.len() == FAILED {
                        failed.remove(0);
                    }
                    failed.push(release.clone());
                    self.keep(&now.note)
                };
                if let Err(error) = kept {
                    eprintln!("sajilo: assistant update: {error}");
                    return false;
                }
                let _ = self.discard(&[release]);
            }
        }
        true
    }

    /// Uses `release` from now on. What it replaces is kept if that is small,
    /// so that going back needs no download. `false` when that couldn't be
    /// written down, and the old one stays.
    fn replace(&self, part: AssistantPart, release: Release) -> bool {
        let gone = {
            let mut now = lock(&self.now);
            let mut note = now.note.clone();
            note.asked.retain(|asked| !asked.is_same(&release));
            let mut gone: Vec<Release> = note.before.remove(&part).into_iter().collect();
            if let Some(old) = note.here.insert(part, release.clone()) {
                let alone: u64 = old
                    .files
                    .iter()
                    .filter(|file| !release.files.iter().any(|new| new.sha256 == file.sha256))
                    .map(|file| file.size)
                    .sum();
                if alone <= BY_ITSELF {
                    note.before.insert(part, old);
                } else {
                    gone.push(old);
                }
            }
            if let Err(error) = self.keep(&note) {
                eprintln!("sajilo: assistant update: {error}");
                return false;
            }
            now.note = note;
            gone
        };
        // One that is still open stays until the next start; see `tidy`.
        let _ = self.discard(&gone);
        true
    }

    /// Says how it goes, unless this run was stopped meanwhile.
    fn set(&self, stop: &AtomicBool, download: AssistantDownload) {
        let mut now = lock(&self.now);
        if !stop.load(Ordering::SeqCst) {
            now.download = download;
        }
    }

    fn arrived(&self, part: AssistantPart, release: Release) {
        {
            let mut now = lock(&self.now);
            now.note.here.insert(part, release);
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

/// Where this build gets the parts from: the signed list, once there is
/// something in it, and in a development build otherwise the stand-in. Whoever
/// has the assistant in `folder` keeps it, even if the list should be empty.
pub fn source(folder: &Path) -> Option<&'static dyn Source> {
    use super::releases::Listed;
    if Listed.release(Understands).is_some() {
        return Some(&Listed);
    }
    if cfg!(debug_assertions) {
        #[cfg(debug_assertions)]
        return Some(&super::stand_in::StandIn);
    }
    Note::in_folder(folder)
        .here
        .contains_key(&Understands)
        .then_some(&Listed)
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
            Arc::new(Parts::open(
                self.0.clone(),
                &StandIn,
                |_| {},
                |_, _| Tried::Works,
            ))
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

    fn size(part: AssistantPart) -> u64 {
        StandIn.release(part).unwrap().size()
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
    fn the_size_is_said_before_the_download() {
        let folder = Folder::new();
        let parts = folder.parts();
        let to_get = |parts: &Parts| {
            let sizes = parts.state().to_get;
            (sizes.typing, sizes.speaking, sizes.everything)
        };
        assert_eq!(to_get(&parts), (Some(5), Some(9), Some(10)));
        parts.get(Some(Understands), true).unwrap();
        until(&parts, AssistantDownload::Idle);
        assert_eq!(to_get(&parts), (Some(0), Some(4), Some(5)));
        // What an earlier try left here isn't downloaded again.
        fs::write(folder.0.join("hears.part"), vec![0; 3_000_000]).unwrap();
        assert_eq!(to_get(&parts), (Some(0), Some(1), Some(2)));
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
        let half = usize::try_from(size(Understands) / 2).unwrap();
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
        assert_eq!(whole.len() as u64, size(Understands));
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
    fn a_computer_that_is_too_old_is_told_before_anything_is_downloaded() {
        let folder = Folder::new();
        folder.mark("too-old", true);
        let parts = folder.parts();
        parts.get(None, true).unwrap();
        let state = until(&parts, AssistantDownload::CantRun);
        assert!(state.queue.is_empty());
        assert!(!folder.0.join("understands.part").exists());
        // After an update of the system.
        folder.mark("too-old", false);
        parts.get(None, true).unwrap();
        assert!(until(&parts, AssistantDownload::Idle).complete);
    }

    #[test]
    fn a_voice_that_cannot_run_is_left_out() {
        let folder = Folder::new();
        folder.mark("no-voice", true);
        let parts = folder.parts();
        parts.get(None, true).unwrap();
        let state = until(&parts, AssistantDownload::Idle);
        assert_eq!(state.have, [Understands, Hears]);
        assert!(!state.complete);
        parts.get(None, true).unwrap();
        until(&parts, AssistantDownload::CantRun);
    }

    /// A Mac took 21 seconds to look the programs over before their first
    /// start, and until then the button seemed to do nothing.
    #[test]
    fn a_press_is_answered_before_the_programs_are_looked_over() {
        let folder = Folder::new();
        folder.mark("looks-it-over", true);
        let parts = folder.parts();
        let everything = [Understands, Hears, ManVoice];
        let since = Instant::now();
        // The second press changes nothing.
        for _ in 0..2 {
            parts.get(None, true).unwrap();
            let state = parts.state();
            assert_eq!(state.download, AssistantDownload::Running);
            assert_eq!(state.queue, everything);
        }
        parts.pause().unwrap();
        assert_eq!(parts.state().download, AssistantDownload::Paused);
        parts.resume().unwrap();
        parts.cancel().unwrap();
        assert_eq!(parts.state().download, AssistantDownload::Idle);
        parts.get(None, true).unwrap();
        assert_eq!(parts.state().queue, everything);
        assert!(since.elapsed() < Duration::from_secs(5));
        assert!(!folder.0.join("understands.part").exists());
        folder.mark("looks-it-over", false);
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
        let parts = Arc::new(Parts::open(
            folder.0.clone(),
            &StandIn,
            |_| {
                TOLD.fetch_add(1, Ordering::SeqCst);
            },
            |_, _| Tried::Works,
        ));
        parts.get(Some(Understands), true).unwrap();
        until(&parts, AssistantDownload::Idle);
        std::thread::sleep(Duration::from_millis(50));
        let told = TOLD.load(Ordering::SeqCst);
        parts.tell();
        assert_eq!(TOLD.load(Ordering::SeqCst), told);
    }

    /// Offers whatever release it is told to, in files the stand-in fills.
    #[derive(Default)]
    struct Shelf {
        offered: Mutex<Option<Release>>,
        fetched: Mutex<Vec<String>>,
    }

    impl Source for Shelf {
        fn release(&self, part: AssistantPart) -> Option<Release> {
            lock(&self.offered).clone().filter(|_| part == Understands)
        }

        fn is_limited(&self, folder: &Path) -> bool {
            StandIn.is_limited(folder)
        }

        fn room(&self, folder: &Path) -> u64 {
            StandIn.room(folder)
        }

        fn fetch(
            &self,
            file: &ReleaseFile,
            to: &Path,
            stop: &AtomicBool,
            more: &(dyn Fn() + Sync),
        ) -> std::result::Result<(), Broke> {
            lock(&self.fetched).push(file.sha256.clone());
            if file.sha256.starts_with("bad") {
                return Err(Broke::Other("not the file that was meant".to_owned()));
            }
            // The size is what the user is told; the file itself is small.
            let small = ReleaseFile {
                size: file.size.min(MB / 100),
                ..file.clone()
            };
            StandIn.fetch(&small, to, stop, more)
        }
    }

    /// A model with a trained part of its own.
    fn release(version: &str, model: (&str, u64), trained: (&str, u64)) -> Release {
        let file = |role, (name, mb): (&str, u64)| ReleaseFile {
            role,
            sha256: name.to_owned(),
            size: mb * MB,
            urls: Vec::new(),
        };
        Release {
            version: version.to_owned(),
            min_app: None,
            sure_from: None,
            files: vec![
                file(FileRole::Model, model),
                file(FileRole::Trained, trained),
            ],
        }
    }

    /// One that has 1.0, and what each trial of another one says.
    struct Updates {
        folder: Folder,
        shelf: &'static Shelf,
        parts: Arc<Parts>,
        says: Arc<Mutex<fn() -> Tried>>,
    }

    fn first() -> Release {
        release("1.0", ("base", 1900), ("trained-1", 97))
    }

    fn second() -> Release {
        release("1.1", ("base", 1900), ("trained-2", 97))
    }

    impl Updates {
        fn new() -> Self {
            let folder = Folder::new();
            let shelf: &'static Shelf = Box::leak(Box::default());
            let says: Arc<Mutex<fn() -> Tried>> = Arc::new(Mutex::new(|| Tried::Works));
            *lock(&shelf.offered) = Some(first());
            let told = Arc::clone(&says);
            let parts = Arc::new(Parts::open(
                folder.0.clone(),
                shelf,
                |_| {},
                move |_, _| lock(&told)(),
            ));
            parts.get(Some(Understands), true).unwrap();
            until(&parts, AssistantDownload::Idle);
            lock(&shelf.fetched).clear();
            Self {
                folder,
                shelf,
                parts,
                says,
            }
        }

        /// Offers this one and looks for updates, until that is over.
        fn offer(&self, release: Release, asked: bool) -> AssistantParts {
            *lock(&self.shelf.offered) = Some(release);
            if asked {
                self.parts.ask_for_updates().unwrap();
            }
            self.parts.run_updates();
            self.parts.state()
        }

        fn fetched(&self) -> Vec<String> {
            std::mem::take(&mut lock(&self.shelf.fetched))
        }

        fn has(&self, name: &str) -> bool {
            self.folder.0.join(name).exists()
        }
    }

    fn version(state: &AssistantParts) -> &str {
        state.version.as_deref().unwrap()
    }

    fn step(state: &AssistantParts) -> Option<AssistantUpdateStep> {
        state.update.as_ref().map(|update| update.step)
    }

    #[test]
    fn what_the_list_says_of_the_files_here_can_be_put_right() {
        let it = Updates::new();
        let sure_from = |release| {
            it.offer(release, false);
            it.parts.files(Understands).unwrap().sure_from
        };
        let with = |release: Release, sure| Release {
            sure_from: Some(sure),
            ..release
        };
        assert_eq!(sure_from(first()), None);
        assert_eq!(sure_from(with(first(), 0.9)), Some(0.9));
        assert!(it.fetched().is_empty());
        // Of other files, only once they are here.
        *lock(&it.shelf.offered) = Some(with(second(), 0.8));
        assert_eq!(it.parts.files(Understands).unwrap().sure_from, None);
        assert_eq!(sure_from(with(second(), 0.8)), Some(0.8));
    }

    #[test]
    fn a_small_update_comes_by_itself_and_only_what_is_new() {
        let it = Updates::new();
        let state = it.offer(second(), false);
        assert_eq!((version(&state), step(&state)), ("1.1", None));
        assert_eq!(it.fetched(), ["trained-2"]);
        let files = it.parts.files(Understands).unwrap();
        assert_eq!(files.model, it.folder.0.join("base"));
        assert_eq!(files.trained, Some(it.folder.0.join("trained-2")));

        // Back to the first, which is still here.
        let state = it.offer(first(), false);
        assert_eq!(version(&state), "1.0");
        assert!(it.fetched().is_empty());

        // Only one before the present one is kept.
        it.offer(second(), false);
        it.offer(release("1.2", ("base", 1900), ("trained-3", 97)), false);
        assert!(!it.has("trained-1") && it.has("trained-2") && it.has("trained-3"));
        let again = Parts::open(it.folder.0.clone(), it.shelf, |_| {}, |_, _| Tried::Works);
        assert_eq!(version(&again.state()), "1.2", "also after a restart");
        it.parts.remove(Understands).unwrap();
        for gone in ["base", "trained-2", "trained-3"] {
            assert!(!it.has(gone), "{gone}");
        }
    }

    #[test]
    fn a_large_update_waits_to_be_asked_for() {
        let it = Updates::new();
        let large = release("2.0", ("other-base", 1900), ("trained-4", 97));
        let state = it.offer(large.clone(), false);
        assert_eq!(version(&state), "1.0");
        assert_eq!(step(&state), Some(AssistantUpdateStep::Waits));
        assert_eq!(state.update.unwrap().mb, 1997);
        assert!(it.fetched().is_empty());
        let state = it.offer(large, true);
        assert_eq!((version(&state), step(&state)), ("2.0", None));
        assert!(!it.has("base"), "too large to keep for going back");
    }

    #[test]
    fn a_large_update_goes_on_until_it_is_here_or_stopped() {
        let it = Updates::new();
        let large = release("2.0", ("other-base", 1900), ("trained-4", 97));
        assert!(!it.offer(large.clone(), false).update.unwrap().hidden);
        it.parts.hide_update().unwrap();
        assert!(it.parts.state().update.unwrap().hidden, "also on Today");
        it.folder.mark("offline", true);
        let until = |wanted| {
            for _ in 0..500 {
                if step(&it.parts.state()) == wanted {
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("not {wanted:?}: {:?}", it.parts.state());
        };
        it.parts.update_now().unwrap();
        until(Some(AssistantUpdateStep::WaitsForInternet));
        it.parts.stop_update().unwrap();
        until(Some(AssistantUpdateStep::Waits));
        // Until that one has ended, it could be taken for the next.
        let ended = || drop(lock(&it.parts.files));
        ended();

        // Asked for, and then the app is closed.
        it.parts.update_now().unwrap();
        until(Some(AssistantUpdateStep::WaitsForInternet));
        it.parts.halt_update();
        ended();
        it.folder.mark("offline", false);
        let again = Arc::new(Parts::open(
            it.folder.0.clone(),
            it.shelf,
            |_| {},
            |_, _| Tried::Works,
        ));
        again.run_updates();
        assert_eq!(version(&again.state()), "2.0");
        assert!(lock(&again.now).note.asked.is_empty());
    }

    #[test]
    fn english_letters_are_offered_where_they_can_be_and_off_at_first() {
        let it = Updates::new();
        let hears = |note: &mut Note| {
            note.here.insert(Hears, first());
        };
        it.parts.note(hears).unwrap();
        assert_eq!(it.parts.state().english_letters, None, "not in 1.0");
        let mut release = second();
        release.files.push(ReleaseFile {
            role: FileRole::Letters,
            sha256: "letters".to_owned(),
            size: 48 * MB,
            urls: Vec::new(),
        });
        let state = it.offer(release, true);
        assert_eq!(state.english_letters, Some(false));
        let letters = || it.parts.files(Understands).unwrap().letters;
        assert_eq!(letters(), None);
        it.parts.write_english_letters(true).unwrap();
        assert_eq!(it.parts.state().english_letters, Some(true));
        assert_eq!(letters(), Some(it.folder.0.join("letters")));
        // Nothing is spoken, so there is nothing to write.
        it.parts
            .note(|note| {
                note.here.remove(&Hears);
            })
            .unwrap();
        assert_eq!(it.parts.state().english_letters, None);
    }

    #[test]
    fn a_limited_connection_and_a_switched_off_one_wait_too() {
        let it = Updates::new();
        it.folder.mark("limited", true);
        let state = it.offer(second(), false);
        assert_eq!(step(&state), Some(AssistantUpdateStep::WaitsForInternet));
        it.folder.mark("limited", false);
        it.parts.note(|note| note.updates_by_hand = true).unwrap();
        let state = it.offer(second(), false);
        assert_eq!(step(&state), Some(AssistantUpdateStep::Waits));
        assert!(!state.updates_itself && it.fetched().is_empty());
        assert_eq!(version(&it.offer(second(), true)), "1.1");
    }

    #[test]
    fn an_update_that_does_not_fit_leaves_what_is_here() {
        let it = Updates::new();
        it.folder.mark("full", true);
        for asked in [false, true] {
            let state = it.offer(second(), asked);
            assert_eq!(step(&state), Some(AssistantUpdateStep::NoSpace));
            assert_eq!(version(&state), "1.0");
        }
        assert!(it.fetched().is_empty());
    }

    #[test]
    fn one_that_does_not_work_is_never_used_or_downloaded_again() {
        let it = Updates::new();
        *lock(&it.says) = || Tried::Fails("it doesn't start".to_owned());
        let state = it.offer(second(), false);
        assert_eq!((version(&state), step(&state)), ("1.0", None));
        assert!(it.has("base") && it.has("trained-1") && !it.has("trained-2"));
        it.fetched();
        *lock(&it.says) = || Tried::Works;
        assert_eq!(version(&it.offer(second(), true)), "1.0");
        assert!(it.fetched().is_empty());
        // The next one is another matter.
        let state = it.offer(release("1.2", ("base", 1900), ("trained-3", 97)), false);
        assert_eq!(version(&state), "1.2");
    }

    #[test]
    fn one_that_could_not_be_tried_waits_with_its_files() {
        let it = Updates::new();
        *lock(&it.says) = || Tried::Later;
        let state = it.offer(second(), false);
        assert_eq!((version(&state), step(&state)), ("1.0", None));
        assert_eq!(it.fetched(), ["trained-2"]);
        *lock(&it.says) = || Tried::Works;
        assert_eq!(version(&it.offer(second(), false)), "1.0", "not at once");
        lock(&it.parts.now).update_after = None;
        assert_eq!(version(&it.offer(second(), false)), "1.1");
        assert!(it.fetched().is_empty());
    }

    #[test]
    fn a_wrong_file_is_not_downloaded_again_and_again() {
        let it = Updates::new();
        let bad = release("1.1", ("base", 1900), ("bad", 97));
        for _ in 0..3 {
            assert_eq!(version(&it.offer(bad.clone(), false)), "1.0");
        }
        assert_eq!(it.fetched(), ["bad"]);
        it.offer(bad, true);
        assert_eq!(it.fetched(), ["bad"], "asked for, it is tried again");
    }

    #[test]
    fn an_update_goes_on_where_the_internet_went_away() {
        let it = Updates::new();
        it.folder.mark("offline", true);
        let state = it.offer(second(), false);
        assert_eq!(
            (version(&state), state.download),
            ("1.0", AssistantDownload::Idle)
        );
        it.folder.mark("offline", false);
        assert_eq!(version(&it.offer(second(), false)), "1.1");
    }
}
