//! The lists of actions, read by the model once and then kept on the disk.
//!
//! Before the first question the model has to read what it can do, some 5,600
//! word pieces. A graphics card does that in a second or two, a processor
//! alone in half a minute, and the program is started anew for every few
//! questions. So what the model made of the list is saved, some 60 megabytes,
//! and put back at the next start in a fraction of a second.
//!
//! It is saved right after the list was read, before anything the user asked:
//! nothing of that is ever in these files.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, UNIX_EPOCH};

use sajilo_config::sha2::{Digest, Sha256};

use super::FIRST;
use super::asking::{Asker, Shown, Trouble};
use super::server::Address;

/// To read one on a slow computer. Less than a quiet program is kept for.
const READING: Duration = Duration::from_secs(4 * 60);

/// Where they are kept, and what they were made with.
struct Kept {
    folder: PathBuf,
    /// Another one for another model, program or list.
    made_with: String,
    /// The trained part is a file of its own, put on top of the model.
    on_top: bool,
}

/// The lists of one release of the model.
pub struct Lists {
    kept: Option<Kept>,
    /// For each list, the start of the program that has read it.
    ready: [Mutex<Option<Address>>; Shown::LISTS],
}

impl Lists {
    /// Reads them anew after every start.
    pub fn not_kept() -> Self {
        Self {
            kept: None,
            ready: Default::default(),
        }
    }

    /// Keeps them in `folder`. `command` is how the program is started, and
    /// `words` what the model is told.
    pub fn kept_in(folder: PathBuf, command: &Command, words: &str, on_top: bool) -> Self {
        if std::fs::create_dir_all(&folder).is_err() {
            return Self::not_kept();
        }
        Self {
            kept: Some(Kept {
                folder,
                made_with: made_with(command, words),
                on_top,
            }),
            ..Self::not_kept()
        }
    }

    pub fn folder(&self) -> Option<&Path> {
        self.kept.as_ref().map(|kept| kept.folder.as_path())
    }

    /// Whether the one for `shown` still has to be read for the first time.
    pub fn is_missing(&self, shown: Shown) -> bool {
        self.kept
            .as_ref()
            .is_some_and(|kept| !kept.folder.join(kept.file(shown)).is_file())
    }

    /// Sees to it that the program at `at` has the list for `shown` in mind.
    /// Whoever asks meanwhile waits, so no question gets into what is saved.
    pub fn ready(&self, asker: &Asker, at: &Address, shown: Shown) -> Result<(), Trouble> {
        let Some(kept) = &self.kept else {
            return Ok(());
        };
        let mut ready = self.ready[usize::from(shown.list())]
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if ready.as_ref() == Some(at) {
            return Ok(());
        }
        if !kept.put_back(asker, at, shown)? {
            asker.ask_within(READING, at, FIRST, &[], shown.list_alone())?;
            kept.save(asker, at, shown);
        }
        *ready = Some(at.clone());
        Ok(())
    }
}

impl Kept {
    fn file(&self, shown: Shown) -> String {
        format!("{}-{}", self.made_with, shown.list())
    }

    fn put_back(&self, asker: &Asker, at: &Address, shown: Shown) -> Result<bool, Trouble> {
        let file = self.file(shown);
        if !self.folder.join(&file).is_file() {
            return Ok(false);
        }
        // The program forgets a list when the part on top changes, and for it
        // the first request is such a change. So that one must be another.
        if self.on_top {
            asker.touch(at, shown)?;
        }
        let back = asker.list(at, shown, "restore", &file);
        if back.is_err() {
            // Never twice: it could be what makes the program stop.
            let _ = std::fs::remove_file(self.folder.join(file));
        }
        match back {
            Err(gone @ (Trouble::Gone(_) | Trouble::TooLong)) => Err(gone),
            back => Ok(back.is_ok()),
        }
    }

    /// If it can't be saved, the list is read again next time.
    fn save(&self, asker: &Asker, at: &Address, shown: Shown) {
        let file = self.file(shown);
        let half = format!("{file}.part");
        let saved = asker.list(at, shown, "save", &half).is_ok()
            && std::fs::rename(self.folder.join(&half), self.folder.join(file)).is_ok();
        // What an earlier release or a broken save left.
        for entry in std::fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name == half || (saved && !name.starts_with(&self.made_with)) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// A short name for everything that a kept list depends on: the program and
/// how it is started, the files it is given, and the words.
fn made_with(command: &Command, words: &str) -> String {
    let mut sum = Sha256::new();
    for part in std::iter::once(command.get_program()).chain(command.get_args()) {
        sum.update(part.as_encoded_bytes());
        sum.update([0]);
        // Looking inside would take as long as reading the list.
        if let Ok(file) = std::fs::metadata(part)
            && file.is_file()
        {
            let changed = file
                .modified()
                .ok()
                .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
                .unwrap_or_default();
            sum.update(file.len().to_le_bytes());
            sum.update(changed.as_nanos().to_le_bytes());
        }
    }
    sum.update(words);
    format!("{:x}", sum.finalize())[..24].to_owned()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::asking::Words;
    use super::super::pretend::{Answer, Asked, on_a_thread, word};
    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            Self(std::env::temp_dir().join(uuid::Uuid::new_v4().to_string()))
        }

        fn lists(&self, words: &str, on_top: bool) -> Lists {
            Lists::kept_in(self.0.clone(), &Command::new("server"), words, on_top)
        }

        fn files(&self) -> usize {
            std::fs::read_dir(&self.0).unwrap().count()
        }

        /// A server that saves here, and whether it takes a list back.
        fn server(&self, takes_back: bool) -> (Address, Arc<Mutex<Vec<Asked>>>) {
            let folder = self.0.clone();
            on_a_thread(move |asked| {
                if asked.path.ends_with("=restore") && !takes_back {
                    return Answer::Http(400, "{}".to_owned());
                }
                if asked.path.ends_with("=save") {
                    let body: serde_json::Value = serde_json::from_str(&asked.body).unwrap();
                    let file = folder.join(body["filename"].as_str().unwrap());
                    std::fs::write(file, "a list").unwrap();
                }
                word("none")
            })
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn asker() -> Asker {
        Asker::new(Words::built_in().unwrap(), false, Duration::from_secs(5)).unwrap()
    }

    fn paths(asked: &Mutex<Vec<Asked>>) -> Vec<String> {
        let asked = std::mem::take(&mut *asked.lock().unwrap());
        asked.into_iter().map(|asked| asked.path).collect()
    }

    const READ: &str = "/v1/chat/completions";

    #[test]
    fn a_list_is_read_once_and_put_back_after_the_next_start() {
        let folder = Folder::new();
        let (lists, asker) = (folder.lists("words", false), asker());
        assert!(lists.is_missing(Shown::All));
        let (at, asked) = folder.server(true);
        lists.ready(&asker, &at, Shown::AllAndHowSure).unwrap();
        assert_eq!(paths(&asked), [READ, "/slots/0?action=save"]);
        assert!(!lists.is_missing(Shown::All));
        lists.ready(&asker, &at, Shown::All).unwrap();
        assert!(paths(&asked).is_empty(), "it still has it in mind");
        // The other list is one of its own.
        lists.ready(&asker, &at, Shown::NothingSaved).unwrap();
        assert_eq!(paths(&asked), [READ, "/slots/1?action=save"]);

        let (at, asked) = folder.server(true);
        lists.ready(&asker, &at, Shown::All).unwrap();
        assert_eq!(paths(&asked), ["/slots/0?action=restore"]);
        assert_eq!(folder.files(), 2);
    }

    #[test]
    fn a_part_on_top_is_there_before_a_list_is_put_back() {
        let folder = Folder::new();
        let (lists, asker) = (folder.lists("words", true), asker());
        let (at, _) = folder.server(true);
        lists.ready(&asker, &at, Shown::All).unwrap();
        let (at, asked) = folder.server(true);
        lists.ready(&asker, &at, Shown::All).unwrap();
        assert_eq!(paths(&asked), ["/completion", "/slots/0?action=restore"]);
    }

    #[test]
    fn one_that_is_not_taken_back_is_read_again() {
        let folder = Folder::new();
        let (lists, asker) = (folder.lists("words", false), asker());
        let (at, _) = folder.server(true);
        lists.ready(&asker, &at, Shown::All).unwrap();
        let (at, asked) = folder.server(false);
        lists.ready(&asker, &at, Shown::All).unwrap();
        assert_eq!(
            paths(&asked),
            ["/slots/0?action=restore", READ, "/slots/0?action=save"]
        );
    }

    #[test]
    fn another_release_makes_its_own_and_the_old_ones_go() {
        let folder = Folder::new();
        let asker = asker();
        let (at, _) = folder.server(true);
        folder
            .lists("words", false)
            .ready(&asker, &at, Shown::All)
            .unwrap();
        let newer = folder.lists("other words", false);
        assert!(newer.is_missing(Shown::All));
        newer.ready(&asker, &at, Shown::All).unwrap();
        assert!(!newer.is_missing(Shown::All));
        assert_eq!(folder.files(), 1);
    }
}
