//! Notices when Sajilo stops answering.
//!
//! A freeze can't report itself: the app is stuck, and then it is closed. So a
//! thread of its own asks the main one to answer every [`CHECK_EVERY`]. While
//! it doesn't, a note on disk says so, and goes away when it answers again.
//! A note still there at the next start means Sajilo was closed while stuck,
//! and is reported then; see `commands::error_report`.
//!
//! An open menu or a system dialog can hold the main thread too. Those end,
//! and take the note with them, so neither passes for a freeze.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::Duration;

use tauri::ipc::Invoke;
use tauri::{AppHandle, Wry};

/// Seldom enough that waking the main thread costs a laptop nothing, often
/// enough to be there before someone gives up and force-quits.
const CHECK_EVERY: Duration = Duration::from_secs(5);

/// The command the main thread is running, if it is running one.
static COMMAND: Mutex<Option<String>> = Mutex::new(None);
static NOTE: OnceLock<PathBuf> = OnceLock::new();
static QUITTING: AtomicBool = AtomicBool::new(false);

/// `handler`, remembering which command it is running: one that isn't async
/// runs on the main thread, and is the likeliest thing to hold it.
pub fn naming_commands(
    handler: impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static,
) -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static {
    move |invoke| {
        let command = invoke.message.command().to_owned();
        let outer = set_command(Some(command));
        let is_handled = handler(invoke);
        set_command(outer);
        is_handled
    }
}

fn set_command(command: Option<String>) -> Option<String> {
    std::mem::replace(
        &mut *COMMAND.lock().unwrap_or_else(PoisonError::into_inner),
        command,
    )
}

/// Starts watching, keeping the note at `note`.
pub fn watch(app: &AppHandle<Wry>, note: PathBuf) {
    if NOTE.set(note.clone()).is_err() {
        return;
    }
    let app = app.clone();
    let has_answered = Arc::new(AtomicBool::new(false));
    let ask = move |has_answered: &Arc<AtomicBool>| {
        has_answered.store(false, Ordering::Release);
        let has_answered = Arc::clone(has_answered);
        app.run_on_main_thread(move || has_answered.store(true, Ordering::Release))
            .is_ok()
    };
    // Without the thread nothing is watched, and nothing else changes.
    let _ = thread::Builder::new()
        .name("freeze-watch".to_owned())
        .spawn(move || {
            let mut is_noted = false;
            let mut has_started = false;
            let mut is_asked = ask(&has_answered);
            while is_asked {
                thread::sleep(CHECK_EVERY);
                if QUITTING.load(Ordering::Acquire) {
                    return;
                }
                let is_answering = has_answered.load(Ordering::Acquire);
                has_started |= is_answering;
                keep_note(&note, is_answering, has_started, &mut is_noted);
                // One question at a time: a stuck thread would only be left
                // a pile of them to answer.
                if is_answering {
                    is_asked = ask(&has_answered);
                }
            }
        });
}

/// Writes the note when the main thread stops answering, and removes it when
/// it answers again.
fn keep_note(note: &Path, is_answering: bool, has_started: bool, is_noted: &mut bool) {
    if is_answering == *is_noted {
        if is_answering {
            let _ = fs::remove_file(note);
        } else {
            let command = COMMAND
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            let _ = fs::write(note, what_froze(command.as_deref(), has_started));
        }
        *is_noted = !is_answering;
    }
}

fn what_froze(command: Option<&str>, has_started: bool) -> String {
    match command {
        Some(command) => format!("Stopped answering while running `{command}`"),
        None if has_started => "Stopped answering".to_owned(),
        None => "Stopped answering while starting".to_owned(),
    }
}

/// Sajilo is closing as it should: from here on the main thread is not
/// expected to answer.
pub fn quitting() {
    QUITTING.store(true, Ordering::Release);
    if let Some(note) = NOTE.get() {
        let _ = fs::remove_file(note);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_stays_only_while_nothing_answers() {
        let note = std::env::temp_dir().join(format!("sajilo-freeze-{}", uuid::Uuid::new_v4()));
        let mut is_noted = false;
        keep_note(&note, true, true, &mut is_noted);
        assert!(!note.exists());
        keep_note(&note, false, true, &mut is_noted);
        keep_note(&note, false, true, &mut is_noted);
        assert_eq!(fs::read_to_string(&note).unwrap(), "Stopped answering");
        keep_note(&note, true, true, &mut is_noted);
        assert!(!note.exists());
    }

    #[test]
    fn a_freeze_says_what_was_running() {
        assert_eq!(
            what_froze(Some("get_notes"), true),
            "Stopped answering while running `get_notes`"
        );
        assert_eq!(what_froze(None, false), "Stopped answering while starting");
    }
}
