//! Nepali typing: English letters to Nepali words, the user's own choice of
//! spelling, and Preeti to Unicode and back. `sajilo-core` does the reading;
//! `crate::typing_picks` keeps the choices.
//!
//! All off the main thread: the first word typed loads the word lists.

use std::collections::{BTreeMap, HashMap};

use sajilo_api::typing::TypingPiece;
use sajilo_core::tools::typing::{self, Picks, Reading};
use sajilo_core::tools::{self, PreetiMode};
use tauri::{AppHandle, Wry};

use crate::{db, typing_picks};

type Result<T> = std::result::Result<T, String>;

/// What the user has taught it. Typing goes on without if it can't be read.
fn learned(app: &AppHandle<Wry>) -> HashMap<String, String> {
    db::open(app)
        .and_then(|connection| typing_picks::all(&connection))
        .unwrap_or_default()
}

/// The typing tool's reading of `text`. `here` holds the spellings chosen for
/// single words of it, by their key.
#[tauri::command(async)]
#[allow(clippy::implicit_hasher)] // Tauri builds it from what the page sent.
pub fn typing_read(
    app: AppHandle<Wry>,
    text: String,
    keep_english: bool,
    here: BTreeMap<String, String>,
) -> Vec<TypingPiece> {
    let picks = Picks {
        learned: learned(&app),
        here,
    };
    tools::read_romanized(&text, keep_english, &picks)
        .into_iter()
        .map(|piece| {
            let (typed, key) = piece.word.map(|word| (word.typed, word.key)).unzip();
            TypingPiece {
                text: piece.text,
                typed,
                key,
            }
        })
        .collect()
}

/// The spellings the word typed as `typed` can be changed to.
#[tauri::command(async)]
pub fn typing_choices(typed: String, keep_english: bool) -> Vec<String> {
    typing::choices(&typed, keep_english)
}

/// Remembers the spelling chosen for a word.
#[tauri::command(async)]
pub fn typing_remember(
    app: AppHandle<Wry>,
    typed: String,
    spelling: String,
    keep_english: bool,
) -> Result<()> {
    typing_picks::remember(&db::open(&app)?, &typed, &spelling, keep_english)
}

/// How many spellings are remembered.
#[tauri::command(async)]
pub fn typing_remembered(app: AppHandle<Wry>) -> Result<u32> {
    typing_picks::count(&db::open(&app)?)
}

#[tauri::command(async)]
pub fn typing_forget(app: AppHandle<Wry>) -> Result<()> {
    typing_picks::forget_all(&db::open(&app)?)
}

/// Romanized Nepali to Devanagari for Notes: `mero naam` → `मेरो नाम`, with
/// English words left alone. With `finished` false only the words already
/// ended are turned. `before` is the line up to `text`, which a few words
/// depend on.
#[tauri::command(async)]
pub fn notes_transliterate(
    app: AppHandle<Wry>,
    text: String,
    finished: bool,
    before: Option<String>,
) -> String {
    let reading = Reading {
        keep_english: true,
        finished,
    };
    let picks = Picks {
        learned: learned(&app),
        ..Picks::default()
    };
    typing::read(&text, before.as_deref().unwrap_or(""), reading, &picks)
}

#[tauri::command(async)]
pub fn convert_preeti(text: String, mode: PreetiMode) -> String {
    tools::convert_preeti(&text, mode)
}

/// A name in English letters as Devanagari, letter by letter: a sign is found
/// by a name's first sound, so no word may be guessed or kept as English.
#[tauri::command]
pub fn spell_name(name: String) -> String {
    tools::nepali::transliterate(&name, true)
}
