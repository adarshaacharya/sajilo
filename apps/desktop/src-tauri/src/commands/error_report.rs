//! Tells Sajilo's developer what broke, without being asked.
//!
//! An error that only shows on one person's computer can't be fixed from "it
//! doesn't work", so what broke is sent as it happens: a screen that failed to
//! draw, a link or an update that failed, a crash, a freeze, a source that
//! answers with something Sajilo can't read. Each report is the error and
//! where in the code it came from, the app version, the system, and how Sajilo
//! was installed.
//!
//! Nobody looks a report over before it goes, so [`clean`] takes out what
//! could be about the person: addresses of sites, email addresses, their files
//! and folders, long numbers, anything not in English letters. It carries no
//! install id, so it can't be joined to the daily count either.
//!
//! The same error goes once a day, and [`MAX_PER_DAY`] at most. One that can't
//! be sent waits for the next hourly refresh. Who switched the count off when
//! there was a switch for it sends nothing here.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};

use chrono::Utc;
use regex::Regex;
use sajilo_providers::ProviderError;
use sajilo_providers::error::watch_changed_sources;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, Wry};

use super::telemetry;
use crate::system::{computer, freeze};
use crate::{db, prefs};

const ENDPOINT: &str = "https://sajilo-telemetry.adarshx.workers.dev/v1/error";
const SOURCE_NAME: &str = "Sajilo error reports";
const MAX_PER_DAY: usize = 10;
/// Of those, how many can be about sources: several going at once must not
/// leave a crash unreported.
const MAX_SOURCES_PER_DAY: usize = 5;
/// What the endpoint accepts; see `apps/telemetry/src/errors.ts`.
const MAX_MESSAGE: usize = 500;
const MAX_TRACE: usize = 3_000;
const CRASH_FILE: &str = "last-crash.txt";
const FREEZE_FILE: &str = "last-freeze.txt";

/// Reading the outbox, changing it and writing it back must not interleave.
static OUTBOX_LOCK: Mutex<()> = Mutex::new(());
static SENDING: AtomicBool = AtomicBool::new(false);

/// Where an error was caught.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    /// A screen failed to draw.
    Screen,
    /// Anything in the web UI nobody caught.
    Script,
    Link,
    Update,
    /// A panic in the shell.
    Crash,
    /// Closed while it wasn't answering.
    Freeze,
    /// A site or service that no longer answers as Sajilo expects.
    Source,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct ErrorReport {
    version: String,
    /// "Ubuntu 24.04".
    system: String,
    /// "appimage" matters on Linux: it runs with libraries of its own.
    package: String,
    place: Place,
    message: String,
    trace: String,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Outbox {
    day: String,
    /// Errors already reported on `day`.
    reported: Vec<String>,
    /// How many of them were about sources.
    #[serde(default)]
    sources: usize,
    waiting: Vec<ErrorReport>,
}

impl Outbox {
    /// Takes a report, unless today has already had it or had enough.
    fn add(&mut self, report: ErrorReport, today: &str) -> bool {
        if self.day != today {
            today.clone_into(&mut self.day);
            self.reported.clear();
            self.sources = 0;
        }
        let error = format!("{:?} {}", report.place, report.message);
        let is_source = report.place == Place::Source;
        if self.reported.len() >= MAX_PER_DAY
            || self.waiting.len() >= MAX_PER_DAY
            || self.reported.contains(&error)
            || (is_source && self.sources >= MAX_SOURCES_PER_DAY)
        {
            return false;
        }
        self.reported.push(error);
        self.sources += usize::from(is_source);
        self.waiting.push(report);
        true
    }
}

#[tauri::command]
pub fn report_error(app: AppHandle<Wry>, place: Place, message: String, trace: Option<String>) {
    report(&app, place, &message, trace.as_deref().unwrap_or_default());
}

/// Notes an error and sends it in the background. Never fails or waits: this
/// runs when something has already gone wrong.
pub fn report(app: &AppHandle<Wry>, place: Place, message: &str, trace: &str) {
    if cfg!(debug_assertions) {
        eprintln!("[error report, not sent in development] {place:?}: {message}\n{trace}");
        return;
    }
    if !telemetry::enabled(app) {
        return;
    }
    let report = ErrorReport {
        version: app.package_info().version.to_string(),
        system: computer::system().unwrap_or_default(),
        package: package().to_owned(),
        place,
        message: clean(message, MAX_MESSAGE),
        trace: clean(trace, MAX_TRACE),
    };
    let today = Utc::now().date_naive().to_string();
    if update_outbox(app, |outbox| outbox.add(report, &today)) {
        tauri::async_runtime::spawn(send_waiting(app.clone()));
    }
}

const fn package_for(is_linux: bool, is_appimage: bool) -> &'static str {
    match (is_linux, is_appimage) {
        (false, _) => "app",
        (true, true) => "appimage",
        (true, false) => "package",
    }
}

fn package() -> &'static str {
    package_for(
        cfg!(target_os = "linux"),
        std::env::var_os("APPIMAGE").is_some(),
    )
}

/// Sends what is waiting, now and from the hourly refresh. Stops at the first
/// one that doesn't get through; the rest would not either.
pub async fn send_waiting(app: AppHandle<Wry>) {
    if SENDING.swap(true, Ordering::Acquire) {
        return;
    }
    if telemetry::enabled(&app) {
        let client = sajilo_providers::HttpClient::new();
        while let Some(report) = read_outbox(&app).waiting.into_iter().next() {
            let sent = client.post_json(SOURCE_NAME, ENDPOINT, &report).await;
            if !is_done(&sent) {
                break;
            }
            update_outbox(&app, |outbox| {
                outbox.waiting.retain(|other| *other != report);
            });
        }
    }
    SENDING.store(false, Ordering::Release);
}

/// Got through, or refused for what it is and so never will.
const fn is_done(sent: &Result<(), ProviderError>) -> bool {
    matches!(
        sent,
        Ok(())
            | Err(ProviderError::Status {
                status: 400 | 413 | 422,
                ..
            })
    )
}

fn read_outbox(app: &AppHandle<Wry>) -> Outbox {
    db::get_json(app, prefs::ERROR_REPORTS)
        .ok()
        .flatten()
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default()
}

fn update_outbox<T>(app: &AppHandle<Wry>, change: impl FnOnce(&mut Outbox) -> T) -> T {
    let _guard = OUTBOX_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut outbox = read_outbox(app);
    let result = change(&mut outbox);
    let _ = db::set_json(app, prefs::ERROR_REPORTS, &json!(outbox));
    result
}

/* ----------------------------------------------------------------- crashes */

fn note_file(app: &AppHandle<Wry>, name: &str) -> Option<PathBuf> {
    Some(db::database_file(app).ok()?.with_file_name(name))
}

/// Reports the crash that ended the last run, and notes the next one.
///
/// A panic is only written to a file, on the thread it happened on: that
/// thread may hold the database, and the app may be about to close.
pub fn watch_crashes(app: &AppHandle<Wry>) {
    let Some(file) = note_file(app, CRASH_FILE) else {
        return;
    };
    report_crash(app, &file);
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        let message = panic
            .payload_as_str()
            .unwrap_or("panicked without a message");
        let place = panic.location().map_or_else(String::new, |location| {
            format!("{}:{}", code_path(location.file()), location.line())
        });
        let _ = fs::write(&file, format!("{place}\n{message}"));
        usual(panic);
    }));
}

/// Reports a crash noted since the last look: a thread can panic without the
/// app closing, so the hourly refresh asks too.
pub fn report_last_crash(app: &AppHandle<Wry>) {
    if let Some(file) = note_file(app, CRASH_FILE) {
        report_crash(app, &file);
    }
}

fn report_crash(app: &AppHandle<Wry>, file: &Path) {
    let Ok(noted) = fs::read_to_string(file) else {
        return;
    };
    let _ = fs::remove_file(file);
    let (place, message) = noted.split_once('\n').unwrap_or(("", &noted));
    report(app, Place::Crash, message, place);
}

/// Reports the freeze the last run was closed in, and watches for the next.
pub fn watch_freezes(app: &AppHandle<Wry>) {
    let Some(file) = note_file(app, FREEZE_FILE) else {
        return;
    };
    if let Ok(noted) = fs::read_to_string(&file) {
        let _ = fs::remove_file(&file);
        report(app, Place::Freeze, &noted, "");
    }
    freeze::watch(app, file);
}

/* ----------------------------------------------------------------- sources */

/// Reports each source that answers with something Sajilo can't read, or
/// whose address is gone. Being offline is neither.
pub fn watch_sources(app: &AppHandle<Wry>) {
    let app = app.clone();
    watch_changed_sources(move |source, what| {
        report(&app, Place::Source, &source_message(source, what), "");
    });
}

/// "WorldLink: invalid type: string [value], expected f64".
///
/// A parser quotes the value it tripped over, which on a bill can be a name or
/// a customer number, so every value goes; the name of a missing field stays.
/// So does where in the response it was: that differs each time, and would
/// make one fault look like many.
fn source_message(source: &str, what: &str) -> String {
    let p = &*PATTERNS;
    let what = what.split(" at line ").next().unwrap_or_default();
    let what = p.string_value.replace_all(what, "[value]");
    let what = p.value.replace_all(&what, |found: &regex::Captures| {
        if found.get(1).is_some() {
            found[0].to_owned()
        } else {
            "[value]".to_owned()
        }
    });
    format!("{source}: {what}")
}

/// A source file from its crate on: the rest is the folder it was built in.
fn code_path(file: &str) -> &str {
    ["/registry/src/", "\\registry\\src\\"]
        .iter()
        .find_map(|registry| {
            let (_, inside) = file.split_once(registry)?;
            inside.split_once(['/', '\\']).map(|(_, path)| path)
        })
        .unwrap_or(file)
}

/* ---------------------------------------------------------------- cleaning */

/// Hosts whose addresses say where in Sajilo, not where a person went.
const OWN_HOSTS: [&str; 4] = ["localhost", "tauri.localhost", "sajilo.fyi", "github.com"];

static PATTERNS: LazyLock<Patterns> = LazyLock::new(Patterns::new);

struct Patterns {
    email: Regex,
    url: Regex,
    path: Regex,
    quoted: Regex,
    code: Regex,
    string_value: Regex,
    value: Regex,
    id: Regex,
    number: Regex,
    foreign: Regex,
}

impl Patterns {
    fn new() -> Self {
        let regex = |pattern: &str| Regex::new(pattern).expect("a fixed pattern compiles");
        Self {
            email: regex(r"[\w.+%-]+@[\w-]+(?:\.[\w-]+)+"),
            url: regex(r#"https?://([^\s/:"'`)<>]+)[^\s"'`)<>]*"#),
            // Up to a quote, a bracket or the ": " an error's reason follows.
            path: regex(
                r#"(?:/Users/|/home/|/root/|/Volumes/|/media/|/run/media/|/mnt/|\b[A-Za-z]:\\|\\\\)(?:[^\r\n"'`):]|:\S)*"#,
            ),
            quoted: regex(r#""([^"\n]*)"|`([^`\n]*)`|\B'([^'\n]*)'"#),
            code: regex(r"^[\w.:()/$\[\]-]{1,60}$"),
            // To the last quote: the value may hold quotes of its own.
            string_value: regex(r#"(?s)".*""#),
            value: regex(r"(field )?`[^`]*`"),
            id: regex(r"[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}"),
            // Shorter ones are line and column numbers.
            number: regex(r"\d{8,}"),
            foreign: regex(r"[^\n\x20-\x7e]+"),
        }
    }
}

/// `text` without what could be about the person, and no longer than `limit`.
fn clean(text: &str, limit: usize) -> String {
    let p = &*PATTERNS;
    // Both quote the text they tripped over, which may be a note.
    let text = text.split(" of `").next().unwrap_or_default();
    let is_json = text.contains("JSON") || text.contains("nexpected token");
    let text = if is_json {
        text.split(['"', '\'', '`']).next().unwrap_or_default()
    } else {
        text
    };
    let text = p.email.replace_all(text, "[email]");
    let text = p.url.replace_all(&text, |found: &regex::Captures| {
        if OWN_HOSTS.contains(&&found[1]) {
            found[0].split(['?', '#']).next().unwrap_or("").to_owned()
        } else {
            "[link]".to_owned()
        }
    });
    let text = p.path.replace_all(&text, "[path]");
    let text = p.quoted.replace_all(&text, |found: &regex::Captures| {
        let inside = found.iter().skip(1).flatten().next();
        if inside.is_some_and(|inside| p.code.is_match(inside.as_str())) {
            found[0].to_owned()
        } else {
            "[text]".to_owned()
        }
    });
    let text = p.id.replace_all(&text, "[id]");
    let text = p.number.replace_all(&text, "[number]");
    let text = p.foreign.replace_all(&text, "?");
    text.trim().chars().take(limit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(message: &str) -> ErrorReport {
        ErrorReport {
            version: "0.1.52".to_owned(),
            system: "Ubuntu 24.04".to_owned(),
            package: "appimage".to_owned(),
            place: Place::Link,
            message: message.to_owned(),
            trace: String::new(),
        }
    }

    fn cleaned(text: &str) -> String {
        clean(text, MAX_MESSAGE)
    }

    #[test]
    fn what_finds_the_fault_is_kept() {
        for text in [
            "xdg-open: symbol lookup error: /usr/lib/libgio-2.0.so.0: undefined symbol: g_task_set_static_name",
            "/usr/bin/xdg-open ended with exit status: 127",
            "undefined is not an object (evaluating 'a.items.length')",
            "render@tauri://localhost/assets/index-Bx1.js:12:1234567",
            "at t (http://tauri.localhost/assets/index-Bx1.js:12:34567)",
            "called `Option::unwrap()` on a `None` value",
        ] {
            assert_eq!(cleaned(text), text);
        }
    }

    #[test]
    fn what_is_about_the_person_is_not() {
        for (text, kept) in [
            (
                "no app for https://mail.example.com/u/0?id=7: failed",
                "no app for [link] failed",
            ),
            ("mailto:sita@example.com.np failed", "mailto:[email] failed"),
            (
                "could not write /Users/sita rai/My citizenship.pdf: No space left (os error 28)",
                "could not write [path]: No space left (os error 28)",
            ),
            (
                r"open C:\Users\sita\Desktop\a.db: Access is denied. (os error 5)",
                "open [path]: Access is denied. (os error 5)",
            ),
            (
                "unknown note \"call the bank today\"",
                "unknown note [text]",
            ),
            ("no BOID 1301670000123456", "no BOID [number]"),
            (
                "no note 407488fe-960a-43b5-a265-8fd0e9200b8f",
                "no note [id]",
            ),
            ("bad name नागरिकता here", "bad name ? here"),
            (
                "byte index 5 is not a char boundary; it is inside 'x' (bytes 3..6) of `my secret`",
                "byte index 5 is not a char boundary; it is inside 'x' (bytes 3..6)",
            ),
            (
                "Unexpected token 'h', \"hunter2\" is not valid JSON",
                "Unexpected token",
            ),
        ] {
            assert_eq!(cleaned(text), kept);
        }
    }

    #[test]
    fn a_long_one_is_cut() {
        assert_eq!(clean(&"a ".repeat(900), MAX_MESSAGE).len(), MAX_MESSAGE);
    }

    #[test]
    fn the_same_error_goes_once_a_day() {
        let mut outbox = Outbox::default();
        assert!(outbox.add(report("a"), "2026-12-29"));
        assert!(!outbox.add(report("a"), "2026-12-29"));
        assert!(outbox.add(report("b"), "2026-12-29"));
        assert!(outbox.add(report("a"), "2026-12-30"));
    }

    #[test]
    fn a_day_has_a_limit() {
        let mut outbox = Outbox::default();
        let taken = (0..50)
            .filter(|n| outbox.add(report(&format!("error {n}")), "2026-12-29"))
            .count();
        assert_eq!(taken, MAX_PER_DAY);
    }

    #[test]
    fn sources_leave_room_for_a_crash() {
        let mut outbox = Outbox::default();
        let taken = (0..50)
            .filter(|n| {
                let source = ErrorReport {
                    place: Place::Source,
                    ..report(&format!("source {n}"))
                };
                outbox.add(source, "2026-12-29")
            })
            .count();
        assert_eq!(taken, MAX_SOURCES_PER_DAY);
        assert!(outbox.add(report("a crash"), "2026-12-29"));
    }

    #[test]
    fn a_source_is_reported_without_what_it_answered() {
        for (what, kept) in [
            (
                r#"invalid type: string "Sita \"S\" Rai", expected f64 at line 1 column 52"#,
                "NEA: invalid type: string [value], expected f64",
            ),
            (
                "invalid type: integer `4021`, expected a string at line 3 column 9",
                "NEA: invalid type: integer [value], expected a string",
            ),
            (
                "missing field `price` at line 1 column 7",
                "NEA: missing field `price`",
            ),
            ("no bill table", "NEA: no bill table"),
        ] {
            assert_eq!(cleaned(&source_message("NEA", what)), kept);
        }
    }

    #[test]
    fn only_a_report_that_can_never_go_is_given_up() {
        let status = |status| {
            Err(ProviderError::Status {
                source_name: SOURCE_NAME,
                status,
            })
        };
        assert!(is_done(&Ok(())));
        assert!(is_done(&status(422)));
        assert!(!is_done(&status(404)));
        assert!(!is_done(&status(500)));
    }

    #[test]
    fn a_crash_is_placed_without_the_build_folder() {
        assert_eq!(
            code_path(
                "/Users/runner/.cargo/registry/src/index.crates.io-1949cf8c/tao-0.34.0/src/lib.rs"
            ),
            "tao-0.34.0/src/lib.rs"
        );
        assert_eq!(
            code_path("apps/desktop/src-tauri/src/db.rs"),
            "apps/desktop/src-tauri/src/db.rs"
        );
    }

    #[test]
    fn an_appimage_says_so() {
        assert_eq!(package_for(true, true), "appimage");
        assert_eq!(package_for(true, false), "package");
        assert_eq!(package_for(false, false), "app");
    }
}
