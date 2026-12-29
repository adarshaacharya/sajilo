//! Notices a link copied in any app, so the save card can offer to keep it.
//!
//! Off unless switched on, on the Links page or in Settings › System ›
//! Privacy, and on macOS and Windows only. It is the one place Sajilo looks at the clipboard without
//! being asked each time, so it looks at as little as it can:
//!
//! - Twice a second it asks the system for the clipboard's change number.
//!   That is a counter, not what was copied.
//! - When the number moves, macOS 15.4 and later is asked whether what is
//!   there looks like a web link, and answers without handing the text over.
//!   Only after a yes is it read. Older macOS and Windows have no such
//!   question, so there the text is read, checked and, if it isn't a link,
//!   dropped.
//! - What a password manager marked as secret is never looked at, and
//!   neither is anything copied inside Sajilo.
//! - Nothing is saved, logged or sent. A link is held in memory while its card
//!   is up, and saved only if the user presses Save.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager, Wry};

use crate::{db, prefs};

/// How often the change number is asked for.
const EVERY: Duration = Duration::from_millis(500);

/// Which watcher is the current one. Switching off, or on again, moves it
/// on, and a watcher that is no longer current stops.
static WATCH: AtomicU64 = AtomicU64::new(0);

/// Whether this system can notice a copied link at all. Wayland gives an app
/// in the background no dependable way to.
const fn supported() -> bool {
    cfg!(any(target_os = "macos", target_os = "windows"))
}

/// Whether copied links are offered. Off unless switched on.
fn enabled(app: &AppHandle<Wry>) -> bool {
    supported()
        && db::get_json(app, prefs::LINK_OFFER_ENABLED)
            .ok()
            .flatten()
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
}

/// Starts or stops watching to match the setting: at startup, when the
/// switch is flipped, and after a backup is restored.
pub fn sync(app: &AppHandle<Wry>) {
    let watch = WATCH.fetch_add(1, Ordering::SeqCst) + 1;
    if !enabled(app) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        // What is on the clipboard when watching starts is not offered.
        let mut seen = clipboard::change();
        while WATCH.load(Ordering::SeqCst) == watch {
            std::thread::sleep(EVERY);
            let now = clipboard::change();
            if now == seen {
                continue;
            }
            seen = now;
            if super::links::enabled(&app)
                && !copied_in_sajilo(&app)
                && clipboard::may_hold_link()
                && let Some(address) = copied_link()
            {
                // From this thread, not the main one: building a window
                // inside the event loop hangs on Windows.
                super::link_card::offer(&app, address);
            }
        }
    });
}

/// Whether one of Sajilo's own windows has the keyboard, so the copy was
/// made here: "Copy link" on a saved link shouldn't offer to save it again.
fn copied_in_sajilo(app: &AppHandle<Wry>) -> bool {
    app.webview_windows()
        .values()
        .any(|window| window.is_focused().unwrap_or(false))
}

/// The web address on the clipboard, if that is all there is on it.
fn copied_link() -> Option<String> {
    // The app that copied may still be holding the clipboard, on Windows.
    let text = (0..3).find_map(|_| {
        super::links::copied_text().or_else(|| {
            std::thread::sleep(Duration::from_millis(60));
            None
        })
    })?;
    sajilo_core::notes::web_address(&text)
        .ok()
        .map(ToOwned::to_owned)
}

#[cfg(target_os = "macos")]
mod clipboard {
    use std::ffi::{CStr, c_char, c_void};
    use std::sync::mpsc;
    use std::time::Duration;

    use block2::RcBlock;
    use objc2_app_kit::NSPasteboard;
    use objc2_foundation::{NSError, NSSet, NSString};

    /// Marks, by convention (nspasteboard.org), what a password manager or
    /// the like put on the clipboard and doesn't want read or remembered.
    const SECRET_TYPES: [&str; 2] = [
        "org.nspasteboard.ConcealedType",
        "org.nspasteboard.TransientType",
    ];

    unsafe extern "C" {
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }
    /// `RTLD_DEFAULT`: look in everything already loaded.
    const EVERYWHERE: *mut c_void = -2_isize as *mut c_void;

    pub fn change() -> i64 {
        NSPasteboard::generalPasteboard().changeCount() as i64
    }

    pub fn may_hold_link() -> bool {
        let board = NSPasteboard::generalPasteboard();
        !secret(&board) && looks_like_link(&board)
    }

    fn secret(board: &NSPasteboard) -> bool {
        board.types().is_some_and(|types| {
            SECRET_TYPES
                .iter()
                .any(|kind| types.containsObject(&NSString::from_str(kind)))
        })
    }

    /// The system's name for "this looks like a web link", where the system
    /// has one (macOS 15.4 and later). Looked up while running rather than
    /// linked, so the app still starts on a macOS that lacks it.
    fn link_pattern() -> Option<&'static NSString> {
        const NAME: &CStr = c"NSPasteboardDetectionPatternProbableWebURL";
        // SAFETY: `dlsym` with a valid C string; the symbol, when present,
        // is a constant `NSString *` that lives as long as the process.
        unsafe {
            let symbol = dlsym(EVERYWHERE, NAME.as_ptr()).cast::<*const NSString>();
            if symbol.is_null() {
                return None;
            }
            (*symbol).as_ref()
        }
    }

    /// The system's own answer, given without handing the text over. True
    /// where it has no such question, and reading is the only way to know.
    fn looks_like_link(board: &NSPasteboard) -> bool {
        let Some(pattern) = link_pattern() else {
            return true;
        };
        let (tell, told) = mpsc::channel();
        let answer = RcBlock::new(move |found: *mut NSSet<NSString>, _error: *mut NSError| {
            // SAFETY: the system passes a valid set, or null with an error.
            let any = unsafe { found.as_ref() }.is_some_and(|found| found.count() > 0);
            let _ = tell.send(any);
        });
        board.detectPatternsForPatterns_completionHandler(&NSSet::from_slice(&[pattern]), &answer);
        told.recv_timeout(Duration::from_secs(2)).unwrap_or(false)
    }
}

#[cfg(target_os = "windows")]
mod clipboard {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetClipboardSequenceNumber() -> u32;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn RegisterClipboardFormatW(name: *const u16) -> u32;
    }
    const CF_UNICODETEXT: u32 = 13;
    /// Formats a password manager adds so that clipboard watchers leave what
    /// it copied alone.
    const SECRET_FORMATS: [&str; 2] = [
        "ExcludeClipboardContentFromMonitorProcessing",
        "Clipboard Viewer Ignore",
    ];

    pub fn change() -> i64 {
        // SAFETY: takes nothing, returns a counter.
        i64::from(unsafe { GetClipboardSequenceNumber() })
    }

    fn has(format: u32) -> bool {
        // SAFETY: asks whether a format is present; reads nothing.
        format != 0 && unsafe { IsClipboardFormatAvailable(format) } != 0
    }

    pub fn may_hold_link() -> bool {
        let secret = SECRET_FORMATS.iter().any(|name| {
            let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            // SAFETY: `wide` is a NUL-terminated UTF-16 string that outlives the call.
            has(unsafe { RegisterClipboardFormatW(wide.as_ptr()) })
        });
        has(CF_UNICODETEXT) && !secret
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod clipboard {
    pub const fn change() -> i64 {
        0
    }

    pub const fn may_hold_link() -> bool {
        false
    }
}

/// Whether copied links are offered; None where this system can't, so
/// Settings shows no switch for it there.
#[tauri::command]
pub fn link_offer_enabled(app: AppHandle<Wry>) -> Option<bool> {
    supported().then(|| enabled(&app))
}

#[tauri::command]
pub fn set_link_offer_enabled(app: AppHandle<Wry>, enabled: bool) -> Result<(), String> {
    db::set_json(&app, prefs::LINK_OFFER_ENABLED, &serde_json::json!(enabled))?;
    sync(&app);
    Ok(())
}
