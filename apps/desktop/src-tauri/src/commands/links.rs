//! Saved links: the Links page's list, and the ways a link reaches it.
//!
//! Three layers, kept apart so another way in can be added without touching
//! the rest: whether text is a web address (`sajilo_core::notes::link`),
//! saving one (`crate::notes::save_link`, which knows only the database), and
//! here, where the text comes from. Today that is the clipboard and a paste.
//! "Save copied link" outside this page shows a card: see `link_card`.
//!
//! The clipboard is read only in Rust: here when the user picks "Save copied
//! link", and in `link_watch` when a link was just copied. It is never logged,
//! and the web layer has no way to read it: a window is only ever handed a web
//! address, saved or on offer.

use chrono::Utc;
use sajilo_api::links::{LinkSaved, LinksList, QuickLink};
use sajilo_core::notes::{LinkError, web_address};
use tauri::{AppHandle, Wry};

use super::notes::{changed, clock, connection};
use crate::notes;

type Result<T> = std::result::Result<T, String>;

/// Whether the Links page is switched on (Settings › Customize). On unless
/// switched off.
pub fn enabled(app: &AppHandle<Wry>) -> bool {
    crate::db::get_json(app, crate::prefs::LINKS_ENABLED)
        .ok()
        .flatten()
        .and_then(|value| value.as_bool())
        .unwrap_or(true)
}

#[tauri::command]
pub fn links_list(app: AppHandle<Wry>) -> Result<LinksList> {
    notes::links(&connection(&app)?, &clock(&app))
}

/// Saves `address` with `words`, in `folder` (the Links folder or one inside
/// it; none keeps a link already saved where it is). Also how the words and
/// the folder of a link just saved are changed: the same address, saved
/// again.
#[tauri::command]
pub fn links_save(
    app: AppHandle<Wry>,
    address: String,
    words: String,
    folder: Option<String>,
) -> Result<LinkSaved> {
    let saved = notes::save_link(
        &mut connection(&app)?,
        &address,
        &words,
        folder.as_deref(),
        Utc::now(),
    )?;
    changed(&app, Some(&saved.id));
    Ok(saved)
}

/// Edit on the Links page: a saved link's address, its words, or both.
#[tauri::command]
pub fn links_edit(
    app: AppHandle<Wry>,
    id: String,
    address: String,
    words: String,
) -> Result<LinkSaved> {
    let saved = notes::edit_link(&mut connection(&app)?, &id, &address, &words, Utc::now())?;
    changed(&app, Some(&saved.id));
    Ok(saved)
}

/// The text on the clipboard, if it holds text. Any failure (another app
/// holding the clipboard, a picture rather than text, no clipboard to reach)
/// reads as nothing copied. Call it off the main thread: on Linux a read on
/// the main thread can wait on the app itself.
pub(super) fn copied_text() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

/// Reads the clipboard and, if a link is on it, saves it.
fn save_copied(app: &AppHandle<Wry>) -> QuickLink {
    let nothing = QuickLink {
        saved: None,
        too_long: false,
    };
    let Some(text) = copied_text() else {
        return nothing;
    };
    match web_address(&text) {
        Err(LinkError::NotWeb) => nothing,
        Err(LinkError::TooLong) => QuickLink {
            saved: None,
            too_long: true,
        },
        Ok(address) => {
            let saved = connection(app)
                .and_then(|mut connection| {
                    notes::save_link(&mut connection, address, "", None, Utc::now())
                })
                .ok();
            if let Some(saved) = &saved {
                changed(app, Some(&saved.id));
                super::telemetry::record(app, "action.link-save");
            }
            QuickLink {
                saved,
                too_long: false,
            }
        }
    }
}

/// "Save copied link" on the Links page.
#[tauri::command]
pub async fn links_save_copied(app: AppHandle<Wry>) -> Result<QuickLink> {
    tauri::async_runtime::spawn_blocking(move || save_copied(&app))
        .await
        .map_err(|error| error.to_string())
}
