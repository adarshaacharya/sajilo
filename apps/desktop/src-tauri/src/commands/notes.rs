//! The Notes tab's commands. Storage and its rules live in `crate::notes`;
//! these open the database, supply the time, Nepal's date and the language,
//! and hand the result to the page.

use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{Timelike, Utc};
use sajilo_api::notes::{
    NoteChanged, NoteDocument, NoteImage, NoteSaved, NoteSearchHit, NoteTask, NoteTrashed,
    NotesList,
};
use sajilo_core::NepaliDate;
use sajilo_core::calendar::bikram_sambat::nepali_date_from;
use tauri::{AppHandle, Emitter, Wry};

use crate::db;
use crate::notes::{self, Clock, Result};

/// Set once the Notes tables are seeded and the Trash emptied this run.
static READY: AtomicBool = AtomicBool::new(false);

pub(super) fn connection(app: &AppHandle<Wry>) -> Result<rusqlite::Connection> {
    let mut connection = db::open(app)?;
    if !READY.load(Ordering::SeqCst) {
        let now = Utc::now();
        notes::ensure_ready(&mut connection, crate::prefs::language(app), now)?;
        notes::purge_trash(&mut connection, now)?;
        READY.store(true, Ordering::SeqCst);
    }
    Ok(connection)
}

/// After a backup is restored the database is another one: Notes is made
/// ready again, so one from before Links gets its Links folder, and every
/// window reads its lists afresh.
pub fn after_restore(app: &AppHandle<Wry>) {
    READY.store(false, Ordering::SeqCst);
    changed(app, None);
}

/// Told to every window after a note changes: the popover's list, the Notes
/// window and a sticky of the same note each catch up. See [`NoteChanged`].
pub const CHANGED: &str = "sajilo://notes-changed";

/// Tells every window `id` changed (or folders or the Trash, with none).
pub(super) fn changed(app: &AppHandle<Wry>, id: Option<&str>) {
    let revision = id.and_then(|id| {
        connection(app)
            .ok()
            .and_then(|connection| notes::revision(&connection, id))
    });
    let _ = app.emit(
        CHANGED,
        NoteChanged {
            id: id.map(str::to_owned),
            revision,
        },
    );
}

/// Whether a note exists and is out of the Trash.
pub fn note_exists(app: &AppHandle<Wry>, id: &str) -> bool {
    connection(app).is_ok_and(|connection| notes::exists(&connection, id))
}

pub(super) fn clock(app: &AppHandle<Wry>) -> Clock {
    Clock {
        now: Utc::now(),
        today: sajilo_core::nepal_time::today(),
        language: crate::prefs::language(app),
    }
}

fn today_bs() -> Result<NepaliDate> {
    nepali_date_from(sajilo_core::nepal_time::today()).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn notes_list(app: AppHandle<Wry>) -> Result<NotesList> {
    notes::list(&connection(&app)?, &clock(&app))
}

#[tauri::command]
pub fn notes_open(app: AppHandle<Wry>, id: String) -> Result<NoteDocument> {
    notes::open_note(
        &connection(&app)?,
        &id,
        Utc::now(),
        crate::prefs::language(&app),
    )
}

#[tauri::command]
pub fn notes_save(
    app: AppHandle<Wry>,
    id: String,
    body: String,
    revision: u32,
) -> Result<NoteSaved> {
    let saved = notes::save_note(&mut connection(&app)?, &id, &body, revision, Utc::now())?;
    changed(&app, Some(&id));
    Ok(saved)
}

#[tauri::command]
pub fn notes_remember_cursor(app: AppHandle<Wry>, id: String, cursor: u32) -> Result<()> {
    notes::remember_cursor(&connection(&app)?, &id, cursor)
}

#[tauri::command]
pub fn notes_create(
    app: AppHandle<Wry>,
    folder_id: String,
    body: Option<String>,
) -> Result<String> {
    let id = notes::create_note(
        &mut connection(&app)?,
        &folder_id,
        body.as_deref().unwrap_or(""),
        Utc::now(),
    )?;
    changed(&app, Some(&id));
    Ok(id)
}

#[tauri::command]
pub fn notes_move(app: AppHandle<Wry>, id: String, folder_id: String) -> Result<()> {
    notes::move_note(&mut connection(&app)?, &id, &folder_id)?;
    changed(&app, Some(&id));
    Ok(())
}

#[tauri::command]
pub fn notes_pin(app: AppHandle<Wry>, id: String, pinned: bool) -> Result<()> {
    notes::pin_note(&connection(&app)?, &id, pinned, Utc::now())?;
    changed(&app, Some(&id));
    Ok(())
}

/// The most pinned notes one reorder takes; far more than anyone pins.
const MAX_REORDER: usize = 500;

#[tauri::command]
pub fn notes_reorder_pinned(app: AppHandle<Wry>, ids: Vec<String>) -> Result<()> {
    if ids.len() > MAX_REORDER {
        return Err("Too many notes to arrange at once.".to_owned());
    }
    notes::reorder_pinned(&mut connection(&app)?, &ids)?;
    changed(&app, None);
    Ok(())
}

#[tauri::command]
pub fn notes_trash(app: AppHandle<Wry>, id: String) -> Result<()> {
    notes::trash_note(&connection(&app)?, &id, Utc::now())?;
    // A note in the Trash isn't on the desktop any more.
    super::note_windows::unstick(&app, &id);
    changed(&app, Some(&id));
    Ok(())
}

#[tauri::command]
pub fn notes_restore(app: AppHandle<Wry>, id: String) -> Result<()> {
    notes::restore_note(&mut connection(&app)?, &id, Utc::now())?;
    changed(&app, Some(&id));
    Ok(())
}

/// Today's note's id, made if it isn't there yet.
#[tauri::command]
pub fn notes_today(app: AppHandle<Wry>) -> Result<String> {
    let language = crate::prefs::language(&app);
    notes::daily_note(&mut connection(&app)?, today_bs()?, language, Utc::now())
}

/// An image pasted or dropped into a note, as raw bytes in the body: scaled
/// down and kept as a JPEG, like a document's photo. The note then shows it
/// as `![](sajilo-image:<id>)`.
#[tauri::command]
pub async fn notes_image_add(
    app: AppHandle<Wry>,
    request: tauri::ipc::Request<'_>,
) -> Result<NoteImage> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("Expected the image bytes.".to_owned());
    };
    let bytes = bytes.clone();
    crate::commands::attachments::blocking(move || {
        let (full, _thumb, width, height) = crate::commands::attachments::prepare(&bytes)?;
        let id = notes::add_image(&connection(&app)?, &full, width, height, Utc::now())?;
        Ok(NoteImage { id, width, height })
    })
    .await
}

/// Images dropped onto a note or picked from disk, by path; at most a few
/// at once, the rest refused rather than filling the database by accident.
#[tauri::command]
pub async fn notes_image_add_paths(
    app: AppHandle<Wry>,
    paths: Vec<String>,
) -> Result<Vec<NoteImage>> {
    const MAX_AT_ONCE: usize = 10;
    crate::commands::attachments::blocking(move || {
        let connection = connection(&app)?;
        paths
            .iter()
            .take(MAX_AT_ONCE)
            .map(|path| {
                let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
                let (full, _thumb, width, height) = crate::commands::attachments::prepare(&bytes)?;
                let id = notes::add_image(&connection, &full, width, height, Utc::now())?;
                Ok(NoteImage { id, width, height })
            })
            .collect()
    })
    .await
}

/// A note's image, as JPEG bytes.
#[tauri::command]
pub fn notes_image(app: AppHandle<Wry>, id: String) -> Result<tauri::ipc::Response> {
    notes::image(&connection(&app)?, &id)?
        .map(tauri::ipc::Response::new)
        .ok_or_else(|| "This image is no longer kept.".to_owned())
}

/// Today's date as a note writes it (`Mangsir 29, 2083`, or in Nepali), for
/// the editor's "Today's date" command.
#[tauri::command]
pub fn notes_today_label(app: AppHandle<Wry>) -> Result<String> {
    let language = crate::prefs::language(&app);
    Ok(sajilo_core::notes::daily_title(today_bs()?, language))
}

/// Adds a line to today's note, under the time.
#[tauri::command]
pub fn notes_jot(app: AppHandle<Wry>, text: String) -> Result<String> {
    let now = sajilo_core::nepal_time::now();
    let minutes = now.hour() * 60 + now.minute();
    let language = crate::prefs::language(&app);
    let id = notes::jot(
        &mut connection(&app)?,
        &text,
        today_bs()?,
        minutes,
        language,
        Utc::now(),
    )?;
    changed(&app, Some(&id));
    Ok(id)
}

/// Adds a line to the end of a note: the quick note sent somewhere other
/// than today's note.
#[tauri::command]
pub fn notes_add_line(app: AppHandle<Wry>, id: String, text: String) -> Result<()> {
    notes::add_line(&mut connection(&app)?, &id, &text, Utc::now())?;
    changed(&app, Some(&id));
    Ok(())
}

#[tauri::command]
pub fn notes_search(
    app: AppHandle<Wry>,
    query: String,
    folder_id: Option<String>,
) -> Result<Vec<NoteSearchHit>> {
    let query = sajilo_core::limits::clip(&query, sajilo_core::limits::SEARCH);
    notes::search(&connection(&app)?, &query, folder_id.as_deref())
}

/// The note as plain text, for pasting into a message.
#[tauri::command]
pub fn notes_as_text(app: AppHandle<Wry>, id: String) -> Result<String> {
    notes::note_as_text(&connection(&app)?, &id)
}

/// Takes the ticked checklist items out of a note.
#[tauri::command]
pub fn notes_remove_ticked(app: AppHandle<Wry>, id: String, revision: u32) -> Result<NoteSaved> {
    let mut connection = connection(&app)?;
    let body = notes::open_note(&connection, &id, Utc::now(), crate::prefs::language(&app))?.body;
    let cleaned = sajilo_core::notes::remove_ticked(&body);
    let saved = notes::save_note(&mut connection, &id, &cleaned, revision, Utc::now())?;
    changed(&app, Some(&id));
    Ok(saved)
}

/// Every open checklist item across the notes, for the Tasks list.
#[tauri::command]
pub fn notes_tasks(app: AppHandle<Wry>) -> Result<Vec<NoteTask>> {
    notes::tasks(&connection(&app)?, &clock(&app))
}

/// Ticks or unticks a checklist item from the Tasks list. See
/// [`notes::toggle_task`].
#[tauri::command]
pub fn notes_task_toggle(
    app: AppHandle<Wry>,
    id: String,
    line: u32,
    text: String,
) -> Result<NoteSaved> {
    let saved = notes::toggle_task(&mut connection(&app)?, &id, line, &text, &clock(&app))?;
    changed(&app, Some(&id));
    Ok(saved)
}

/// What an `@word` just typed in a note becomes: `@tomorrow` the BS date it
/// means today (`Poush 7`), or none to leave it as typed.
#[tauri::command]
pub fn notes_due_words(app: AppHandle<Wry>, word: String) -> Option<String> {
    sajilo_core::notes::canonical_due(
        &word,
        sajilo_core::nepal_time::today(),
        crate::prefs::language(&app),
    )
}

#[tauri::command]
pub fn notes_create_folder(
    app: AppHandle<Wry>,
    name: String,
    parent: Option<String>,
) -> Result<String> {
    let id = notes::create_folder(&mut connection(&app)?, &name, parent.as_deref(), Utc::now())?;
    changed(&app, None);
    Ok(id)
}

#[tauri::command]
pub fn notes_rename_folder(app: AppHandle<Wry>, id: String, name: String) -> Result<()> {
    notes::rename_folder(&mut connection(&app)?, &id, &name, Utc::now())?;
    changed(&app, None);
    Ok(())
}

#[tauri::command]
pub fn notes_delete_folder(app: AppHandle<Wry>, id: String) -> Result<()> {
    notes::delete_folder(&connection(&app)?, &id, Utc::now())?;
    changed(&app, None);
    Ok(())
}

/// Romanized Nepali to Devanagari: `mero naam` → `मेरो नाम`. With `finished`
/// false only the words already ended are turned.
#[tauri::command]
pub fn notes_transliterate(text: String, finished: bool) -> String {
    sajilo_core::tools::nepali::transliterate(&text, finished)
}

#[tauri::command]
pub fn notes_trash_list(app: AppHandle<Wry>) -> Result<Vec<NoteTrashed>> {
    notes::trash(&connection(&app)?, Utc::now())
}

/// Deletes one note in the Trash for good, or empties it with no id.
#[tauri::command]
pub fn notes_delete_forever(app: AppHandle<Wry>, id: Option<String>) -> Result<()> {
    notes::delete_forever(&mut connection(&app)?, id.as_deref())?;
    changed(&app, None);
    Ok(())
}

/// Sets a reminder on a note: `when` is `hour` (an hour from now), `evening`
/// (6 PM, today or tomorrow if that's passed), `tomorrow` (9 AM), or `custom`
/// with a Gregorian `date` (`2026-12-20`) and `time` (`14:30`), both in
/// Nepal's time as the rest of Sajilo's days are. `line` narrows it to one
/// line of the note.
#[tauri::command]
pub fn notes_reminder_add(
    app: AppHandle<Wry>,
    id: String,
    when: String,
    date: Option<String>,
    time: Option<String>,
    line: Option<String>,
) -> Result<()> {
    let now = Utc::now();
    let at = reminder_time(&when, date.as_deref(), time.as_deref(), now)?;
    notes::add_reminder(&connection(&app)?, &id, line.as_deref(), at, now)?;
    crate::commands::notify::reschedule();
    changed(&app, Some(&id));
    Ok(())
}

#[tauri::command]
pub fn notes_reminder_remove(app: AppHandle<Wry>, reminder_id: String) -> Result<()> {
    let note = notes::remove_reminder(&connection(&app)?, &reminder_id)?;
    crate::commands::notify::reschedule();
    changed(&app, note.as_deref());
    Ok(())
}

/// Note reminders the scheduler may deliver.
pub fn pending_reminders(
    app: &AppHandle<Wry>,
    now: chrono::DateTime<Utc>,
) -> Vec<sajilo_core::notify::PlannedNotification> {
    connection(app)
        .map(|connection| notes::pending_reminders(&connection, now))
        .unwrap_or_default()
}

pub(super) fn reminder_time(
    when: &str,
    date: Option<&str>,
    time: Option<&str>,
    now: chrono::DateTime<Utc>,
) -> Result<chrono::DateTime<Utc>> {
    use chrono::{Duration, NaiveDate, Timelike};
    use sajilo_core::notify::at_nepal_time;
    let today = now
        .with_timezone(&sajilo_core::nepal_time::offset())
        .date_naive();
    let tomorrow = today.succ_opt().ok_or("No such day.")?;
    let invalid = || "That isn't a time Sajilo can remind you at.".to_owned();
    match when {
        "hour" => {
            // On the next five minutes, so it reads as a time someone would pick.
            let at = now + Duration::hours(1);
            let round = (5 - at.minute() % 5) % 5;
            Ok((at + Duration::minutes(i64::from(round)))
                .with_second(0)
                .and_then(|at| at.with_nanosecond(0))
                .unwrap_or(at))
        }
        "evening" => {
            let at = at_nepal_time(today, 18, 0).ok_or_else(invalid)?;
            if at > now {
                Ok(at)
            } else {
                at_nepal_time(tomorrow, 18, 0).ok_or_else(invalid)
            }
        }
        "tomorrow" => at_nepal_time(tomorrow, 9, 0).ok_or_else(invalid),
        "custom" => {
            let date = date
                .and_then(|date| NaiveDate::parse_from_str(date, "%Y-%m-%d").ok())
                .ok_or_else(invalid)?;
            let (hour, minute) = time
                .and_then(|time| time.split_once(':'))
                .and_then(|(hour, minute)| Some((hour.parse().ok()?, minute.parse().ok()?)))
                .filter(|(hour, minute): &(u32, u32)| *hour < 24 && *minute < 60)
                .ok_or_else(invalid)?;
            at_nepal_time(date, hour, minute).ok_or_else(invalid)
        }
        _ => Err(invalid()),
    }
}

/// Saves a note as a Markdown file where the user chose.
#[tauri::command]
pub async fn notes_export(app: AppHandle<Wry>, id: String, path: String) -> Result<()> {
    let connection = connection(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        notes::export_note(&connection, &id, std::path::Path::new(&path))
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Saves every note as Markdown files in a folder the user chose.
#[tauri::command]
pub async fn notes_export_all(app: AppHandle<Wry>, dir: String) -> Result<u32> {
    let connection = connection(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        notes::export_all(&connection, std::path::Path::new(&dir))
    })
    .await
    .map_err(|error| error.to_string())?
}
