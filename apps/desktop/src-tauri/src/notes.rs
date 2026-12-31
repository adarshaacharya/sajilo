//! Notes storage: every read and write of the notes tables, each change in
//! one transaction.
//!
//! The note's Markdown body is the one source of truth. Everything else
//! stored beside it (title, preview, counts, tags, links, the search index) is
//! derived from the body on each save, by `sajilo_core::notes`, so it can
//! always be rebuilt and never disagrees with the text. The schema and why
//! it is shaped so: `db::NOTES_TABLES`.
//!
//! Functions take a `Connection` rather than the app, so the tests run on an
//! in-memory database with the real schema.

use chrono::{DateTime, Duration, NaiveDate, SecondsFormat, Utc};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use sajilo_api::links::{LinkSaved, LinkSummary, LinksList};
use sajilo_api::notes::{
    NoteBacklink, NoteDocument, NoteFolder, NoteReminder, NoteSaved, NoteSearchHit, NoteSummary,
    NoteTask, NoteTextPart, NoteTrashed, NotesList,
};
use sajilo_core::focus::Language;
use sajilo_core::notes::{self as core, key};
use sajilo_core::notify::{PlannedNotification, ReminderKind};
use sajilo_core::{NepaliDate, limits};

pub type Result<T> = std::result::Result<T, String>;

/// How long a trashed note is kept before it's gone for good.
const TRASH_DAYS: i64 = 30;
/// A note keeps a version from before an edit at most this often, and this
/// many in all.
const REVISION_EVERY_MINUTES: i64 = 10;
const REVISIONS_KEPT: i64 = 50;
/// Reminders one note may hold, and how long one that went off is kept.
const REMINDERS_PER_NOTE: i64 = 20;
const REMINDER_KEPT_HOURS: i64 = 48;
/// Search results, at most.
const SEARCH_LIMIT: i64 = 30;

/// The Links folder's id. Every other folder's id is random; this one is
/// fixed, so the folder is found without a pointer kept anywhere that could
/// fall out of step with it. Saved links are the notes in it and in the
/// folders inside it (`parent_id`), and Notes lists none of them: they have a
/// page of their own.
pub const LINKS_FOLDER: &str = "links";
/// What the Links folder is called in the database, which only an export
/// shows (the page's name is the app's own word): the first of these no
/// folder of the user's has, then `Saved links 2` and on.
const LINKS_NAMES: [&str; 2] = ["Links", "Saved links"];
/// Whether folder `f` is the Links folder or one inside it, in SQL.
const IN_LINKS: &str = "(f.id = 'links' OR COALESCE(f.parent_id, '') = 'links')";

/// What "now" means for the list's headings: the time, Nepal's today, and the
/// language the headings are written in.
pub struct Clock {
    pub now: DateTime<Utc>,
    pub today: NaiveDate,
    pub language: Language,
}

fn stamp(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn sql(error: rusqlite::Error) -> String {
    error.to_string()
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Sets Notes up the first time: the Daily, Office and Personal folders and a
/// welcome note. Afterwards only makes sure the Daily and Links folders are
/// there, since the day's note and a saved link need them; folders the user
/// deleted stay deleted. Run again after a backup is restored: one from
/// before Links has no Links folder.
pub fn ensure_ready(
    connection: &mut Connection,
    language: Language,
    now: DateTime<Utc>,
) -> Result<()> {
    let tx = connection.transaction().map_err(sql)?;
    let seeded: Option<i64> = tx
        .query_row(
            "SELECT value FROM schema_meta WHERE key = 'notes_seeded'",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(sql)?;
    daily_folder(&tx, now)?;
    links_folder(&tx, now)?;
    if seeded.is_none() {
        let mut personal = String::new();
        for (position, name) in core::DEFAULT_FOLDERS.iter().enumerate() {
            let id = insert_folder(
                &tx,
                name,
                "user",
                None,
                i64::try_from(position).unwrap_or(0) + 1,
                now,
            )?;
            if *name == "Personal" {
                personal = id;
            }
        }
        let welcome = core::welcome_note(language);
        insert_note(&tx, &personal, welcome, None, now)?;
        tx.execute(
            "INSERT INTO schema_meta (key, value) VALUES ('notes_seeded', 1)",
            [],
        )
        .map_err(sql)?;
    }
    tx.commit().map_err(sql)
}

/// The Daily folder's id, made if it's missing.
fn daily_folder(tx: &Transaction, now: DateTime<Utc>) -> Result<String> {
    let existing: Option<String> = tx
        .query_row(
            "SELECT id FROM note_folders WHERE role = 'daily' AND deleted_at IS NULL",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(sql)?;
    existing.map_or_else(
        || insert_folder(tx, core::DAILY_FOLDER, "daily", None, 0, now),
        Ok,
    )
}

/// Makes sure the Links folder is there: made the first time, brought back
/// if it was ever deleted (an older version saw it as a folder like any
/// other).
fn links_folder(tx: &Transaction, now: DateTime<Utc>) -> Result<()> {
    let live: Option<bool> = tx
        .query_row(
            "SELECT deleted_at IS NULL FROM note_folders WHERE id = ?1",
            [LINKS_FOLDER],
            |row| row.get(0),
        )
        .optional()
        .map_err(sql)?;
    if live == Some(true) {
        return Ok(());
    }
    let name = free_links_name(tx, None)?;
    tx.execute(
        "INSERT INTO note_folders (id, name, name_key, role, position, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'user', 0, ?4, ?4)
         ON CONFLICT(id) DO UPDATE SET
             name = excluded.name, name_key = excluded.name_key, deleted_at = NULL",
        params![LINKS_FOLDER, name, key(&name), stamp(now)],
    )
    .map_err(sql)?;
    Ok(())
}

/// A name for the Links folder that no folder of the user's has, and that
/// isn't `taken` (a name about to become one of theirs).
fn free_links_name(tx: &Transaction, taken: Option<&str>) -> Result<String> {
    let mut candidates = LINKS_NAMES
        .iter()
        .map(|name| (*name).to_owned())
        .collect::<Vec<_>>();
    candidates.extend((2..).take(1000).map(|n| format!("{} {n}", LINKS_NAMES[1])));
    for name in candidates {
        let name_key = key(&name);
        if taken == Some(name_key.as_str()) {
            continue;
        }
        let used: bool = tx
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM note_folders
                 WHERE parent_id IS NULL AND name_key = ?1 AND deleted_at IS NULL AND id <> ?2)",
                params![name_key, LINKS_FOLDER],
                |row| row.get(0),
            )
            .map_err(sql)?;
        if !used {
            return Ok(name);
        }
    }
    Err("Could not name the Links folder.".to_owned())
}

/// Frees `name_key` for a folder of the user's when the Links folder holds
/// it. Nobody sees the Links folder's stored name, so it must never be the
/// reason "Links" can't be used: it moves to the next name instead.
fn yield_links_name(tx: &Transaction, name_key: &str) -> Result<()> {
    let held: Option<String> = tx
        .query_row(
            "SELECT name_key FROM note_folders WHERE id = ?1 AND deleted_at IS NULL",
            [LINKS_FOLDER],
            |row| row.get(0),
        )
        .optional()
        .map_err(sql)?;
    if held.as_deref() != Some(name_key) {
        return Ok(());
    }
    let name = free_links_name(tx, Some(name_key))?;
    tx.execute(
        "UPDATE note_folders SET name = ?2, name_key = ?3 WHERE id = ?1",
        params![LINKS_FOLDER, name, key(&name)],
    )
    .map_err(sql)?;
    Ok(())
}

fn insert_folder(
    tx: &Transaction,
    name: &str,
    role: &str,
    parent: Option<&str>,
    position: i64,
    now: DateTime<Utc>,
) -> Result<String> {
    let name = folder_name(name)?;
    if parent.is_none() {
        yield_links_name(tx, &key(&name))?;
    }
    let id = new_id();
    tx.execute(
        "INSERT INTO note_folders (id, parent_id, name, name_key, role, position, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        params![id, parent, name, key(&name), role, position, stamp(now)],
    )
    .map_err(folder_error)?;
    Ok(id)
}

/// A folder name as kept: trimmed, NFC, within the limit, not empty.
fn folder_name(name: &str) -> Result<String> {
    let name = limits::clip(&core::normalized(name), limits::FOLDER);
    if name.is_empty() {
        return Err("A folder needs a name.".to_owned());
    }
    Ok(name)
}

fn folder_error(error: rusqlite::Error) -> String {
    if error.to_string().contains("UNIQUE") {
        "There's already a folder with that name.".to_owned()
    } else {
        error.to_string()
    }
}

// ------------------------------------------------------------------ folders

/// A new folder: one of Notes' own, or with `parent` the Links folder, one
/// inside Links. Folders go one deep and nowhere else.
pub fn create_folder(
    connection: &mut Connection,
    name: &str,
    parent: Option<&str>,
    now: DateTime<Utc>,
) -> Result<String> {
    if parent.is_some_and(|parent| parent != LINKS_FOLDER) {
        return Err("A folder can't go inside that one.".to_owned());
    }
    let tx = connection.transaction().map_err(sql)?;
    let position: i64 = tx
        .query_row(
            "SELECT COALESCE(MAX(position), 0) + 1 FROM note_folders WHERE deleted_at IS NULL",
            [],
            |row| row.get(0),
        )
        .map_err(sql)?;
    let id = insert_folder(&tx, name, "user", parent, position, now)?;
    tx.commit().map_err(sql)?;
    Ok(id)
}

pub fn rename_folder(
    connection: &mut Connection,
    id: &str,
    name: &str,
    now: DateTime<Utc>,
) -> Result<()> {
    if id == LINKS_FOLDER {
        return Err("The Links folder keeps its name.".to_owned());
    }
    let name = folder_name(name)?;
    let tx = connection.transaction().map_err(sql)?;
    let top_level: Option<bool> = tx
        .query_row(
            "SELECT parent_id IS NULL FROM note_folders WHERE id = ?1 AND deleted_at IS NULL",
            [id],
            |row| row.get(0),
        )
        .optional()
        .map_err(sql)?;
    if top_level == Some(true) {
        yield_links_name(&tx, &key(&name))?;
    }
    let changed = tx
        .execute(
            "UPDATE note_folders SET name = ?2, name_key = ?3, updated_at = ?4
             WHERE id = ?1 AND deleted_at IS NULL",
            params![id, name, key(&name), stamp(now)],
        )
        .map_err(folder_error)?;
    if changed == 0 {
        return Err("That folder no longer exists.".to_owned());
    }
    tx.commit().map_err(sql)
}

/// Deletes an empty folder. One with notes in it is refused, so a click can
/// never throw notes away; the Daily and Links folders can't be deleted.
pub fn delete_folder(connection: &Connection, id: &str, now: DateTime<Utc>) -> Result<()> {
    if id == LINKS_FOLDER {
        return Err("The Links folder holds your saved links and stays.".to_owned());
    }
    let (role, notes): (String, i64) = connection
        .query_row(
            "SELECT f.role, (SELECT COUNT(*) FROM notes n WHERE n.folder_id = f.id AND n.deleted_at IS NULL)
             FROM note_folders f WHERE f.id = ?1 AND f.deleted_at IS NULL",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(sql)?
        .ok_or("That folder no longer exists.")?;
    if role == "daily" {
        return Err("The Daily folder holds each day's note and stays.".to_owned());
    }
    if notes > 0 {
        return Err("Move or delete the notes in this folder first.".to_owned());
    }
    connection
        .execute(
            "UPDATE note_folders SET deleted_at = ?2 WHERE id = ?1",
            params![id, stamp(now)],
        )
        .map_err(sql)?;
    Ok(())
}

// -------------------------------------------------------------------- notes

/// Adds a note. The body is stored as given (cut to the limit, NFC); title
/// and the rest are read from it.
fn insert_note(
    tx: &Transaction,
    folder_id: &str,
    body: &str,
    daily_bs: Option<&str>,
    now: DateTime<Utc>,
) -> Result<String> {
    let id = new_id();
    let body = clean_body(body);
    tx.execute(
        "INSERT INTO notes (id, folder_id, body, title, title_key, preview, daily_bs, created_at, updated_at)
         VALUES (?1, ?2, ?3, '', '', '', ?4, ?5, ?5)",
        params![id, folder_id, body, daily_bs, stamp(now)],
    )
    .map_err(sql)?;
    derive(tx, &id, &body)?;
    Ok(id)
}

fn clean_body(body: &str) -> String {
    core::normalized(body)
        .chars()
        .take(limits::NOTE_BODY)
        .collect()
}

/// Rewrites everything kept about a note from its body: title, preview,
/// counts, tags, links and its search entry.
fn derive(tx: &Transaction, id: &str, body: &str) -> Result<()> {
    let facts = core::facts(body);
    tx.execute(
        "UPDATE notes SET title = ?2, title_key = ?3, preview = ?4, word_count = ?5,
             open_tasks = ?6, done_tasks = ?7
         WHERE id = ?1",
        params![
            id,
            facts.title,
            key(&facts.title),
            facts.preview,
            facts.words,
            facts.open_tasks,
            facts.done_tasks
        ],
    )
    .map_err(sql)?;

    tx.execute("DELETE FROM note_tag_links WHERE note_id = ?1", [id])
        .map_err(sql)?;
    for tag in &facts.tags {
        tx.execute(
            "INSERT INTO note_tags (name, name_key, created_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(name_key) DO NOTHING",
            params![tag, key(tag), stamp(Utc::now())],
        )
        .map_err(sql)?;
        tx.execute(
            "INSERT OR IGNORE INTO note_tag_links (note_id, tag_id)
             SELECT ?1, id FROM note_tags WHERE name_key = ?2",
            params![id, key(tag)],
        )
        .map_err(sql)?;
    }
    tx.execute(
        "DELETE FROM note_tags WHERE id NOT IN (SELECT tag_id FROM note_tag_links)",
        [],
    )
    .map_err(sql)?;

    tx.execute("DELETE FROM note_links WHERE from_id = ?1", [id])
        .map_err(sql)?;
    for link in &facts.links {
        tx.execute(
            "INSERT OR IGNORE INTO note_links (from_id, target, target_key) VALUES (?1, ?2, ?3)",
            params![id, link, key(link)],
        )
        .map_err(sql)?;
    }

    tx.execute("DELETE FROM note_search WHERE note_id = ?1", [id])
        .map_err(sql)?;
    tx.execute(
        "INSERT INTO note_search (note_id, title, body, tags) VALUES (?1, ?2, ?3, ?4)",
        params![id, facts.title, body, facts.tags.join(" ")],
    )
    .map_err(sql)?;
    Ok(())
}

/// A new note in `folder_id`, with `body` (often empty).
pub fn create_note(
    connection: &mut Connection,
    folder_id: &str,
    body: &str,
    now: DateTime<Utc>,
) -> Result<String> {
    let tx = connection.transaction().map_err(sql)?;
    live_folder(&tx, folder_id)?;
    let id = insert_note(&tx, folder_id, body, None, now)?;
    tx.commit().map_err(sql)?;
    Ok(id)
}

fn live_folder(tx: &Transaction, folder_id: &str) -> Result<()> {
    let found: Option<i64> = tx
        .query_row(
            "SELECT 1 FROM note_folders WHERE id = ?1 AND deleted_at IS NULL",
            [folder_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(sql)?;
    found
        .map(|_| ())
        .ok_or_else(|| "That folder no longer exists.".to_owned())
}

/// Saves an edit. `revision` is the one the edit started from: if the note
/// has moved on since (saved from elsewhere), the save is refused rather than
/// overwriting newer text. Keeps the text from before the edit as a version,
/// at most every few minutes.
pub fn save_note(
    connection: &mut Connection,
    id: &str,
    body: &str,
    revision: u32,
    now: DateTime<Utc>,
) -> Result<NoteSaved> {
    let tx = connection.transaction().map_err(sql)?;
    let (current, old_body): (u32, String) = tx
        .query_row(
            "SELECT revision, body FROM notes WHERE id = ?1 AND deleted_at IS NULL",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(sql)?
        .ok_or("This note was deleted.")?;
    if current != revision {
        return Err(
            "This note changed since you opened it. Reopen it to see the latest.".to_owned(),
        );
    }
    let body = clean_body(body);
    if body == old_body {
        tx.commit().map_err(sql)?;
        return saved(connection, id);
    }
    keep_revision(&tx, id, &old_body, now)?;
    tx.execute(
        "UPDATE notes SET body = ?2, updated_at = ?3, revision = revision + 1 WHERE id = ?1",
        params![id, body, stamp(now)],
    )
    .map_err(sql)?;
    derive(&tx, id, &body)?;
    tx.commit().map_err(sql)?;
    saved(connection, id)
}

fn saved(connection: &Connection, id: &str) -> Result<NoteSaved> {
    connection
        .query_row(
            "SELECT revision, title FROM notes WHERE id = ?1",
            [id],
            |row| {
                Ok(NoteSaved {
                    id: id.to_owned(),
                    revision: row.get(0)?,
                    title: row.get(1)?,
                })
            },
        )
        .map_err(sql)
}

fn keep_revision(tx: &Transaction, id: &str, old_body: &str, now: DateTime<Utc>) -> Result<()> {
    if old_body.trim().is_empty() {
        return Ok(());
    }
    let last: Option<String> = tx
        .query_row(
            "SELECT MAX(created_at) FROM note_revisions WHERE note_id = ?1",
            [id],
            |row| row.get(0),
        )
        .map_err(sql)?;
    let due = last
        .and_then(|last| DateTime::parse_from_rfc3339(&last).ok())
        .is_none_or(|last| {
            now.signed_duration_since(last) >= Duration::minutes(REVISION_EVERY_MINUTES)
        });
    if !due {
        return Ok(());
    }
    tx.execute(
        "INSERT INTO note_revisions (note_id, body, created_at) VALUES (?1, ?2, ?3)",
        params![id, old_body, stamp(now)],
    )
    .map_err(sql)?;
    tx.execute(
        "DELETE FROM note_revisions WHERE note_id = ?1 AND id NOT IN
           (SELECT id FROM note_revisions WHERE note_id = ?1 ORDER BY created_at DESC LIMIT ?2)",
        params![id, REVISIONS_KEPT],
    )
    .map_err(sql)?;
    Ok(())
}

/// One note to edit, remembered as the one last opened.
pub fn open_note(
    connection: &Connection,
    id: &str,
    now: DateTime<Utc>,
    language: Language,
) -> Result<NoteDocument> {
    let (folder_id, body, revision, cursor, title_key): (String, String, u32, Option<u32>, String) =
        connection
            .query_row(
                "SELECT folder_id, body, revision, cursor, title_key FROM notes
             WHERE id = ?1 AND deleted_at IS NULL",
                [id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                    ))
                },
            )
            .optional()
            .map_err(sql)?
            .ok_or("This note was deleted.")?;
    connection
        .execute(
            "UPDATE notes SET opened_at = ?2 WHERE id = ?1",
            params![id, stamp(now)],
        )
        .map_err(sql)?;
    Ok(NoteDocument {
        id: id.to_owned(),
        folder_id,
        body,
        revision,
        cursor,
        linked_from: backlinks(connection, id, &title_key)?,
        reminders: reminders(connection, id, now, language)?,
    })
}

fn backlinks(connection: &Connection, id: &str, title_key: &str) -> Result<Vec<NoteBacklink>> {
    if title_key.is_empty() {
        return Ok(Vec::new());
    }
    let mut statement = connection
        .prepare(
            "SELECT n.id, n.title, n.body FROM note_links l JOIN notes n ON n.id = l.from_id
             WHERE l.target_key = ?1 AND n.id <> ?2 AND n.deleted_at IS NULL
             ORDER BY n.updated_at DESC",
        )
        .map_err(sql)?;
    let rows = statement
        .query_map(params![title_key, id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(sql)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql)?;
    Ok(rows
        .into_iter()
        .map(|(id, title, body)| NoteBacklink {
            line: core::linking_line(&body, title_key).unwrap_or_default(),
            id,
            title,
        })
        .collect())
}

/// Where the cursor was, to put it back next time.
pub fn remember_cursor(connection: &Connection, id: &str, cursor: u32) -> Result<()> {
    connection
        .execute(
            "UPDATE notes SET cursor = ?2 WHERE id = ?1",
            params![id, cursor],
        )
        .map_err(sql)?;
    Ok(())
}

/// Files a note under another folder. Its edit time stays as it was: filing
/// a note away isn't editing it, and it keeps its place in the list.
pub fn move_note(connection: &mut Connection, id: &str, folder_id: &str) -> Result<()> {
    let tx = connection.transaction().map_err(sql)?;
    live_folder(&tx, folder_id)?;
    tx.execute(
        "UPDATE notes SET folder_id = ?2 WHERE id = ?1 AND deleted_at IS NULL",
        params![id, folder_id],
    )
    .map_err(sql)?;
    tx.commit().map_err(sql)
}

/// Pins or unpins a note. A note newly pinned goes to the top of the Pinned
/// group, above any placed by hand; unpinned, it forgets its place.
pub fn pin_note(connection: &Connection, id: &str, pinned: bool, now: DateTime<Utc>) -> Result<()> {
    connection
        .execute(
            "UPDATE notes SET pinned_at = ?2,
                pin_position = CASE WHEN ?2 IS NULL THEN NULL ELSE
                    (SELECT COALESCE(MIN(pin_position), 0) - 1 FROM notes
                     WHERE pinned_at IS NOT NULL AND deleted_at IS NULL AND id <> ?1)
                END
             WHERE id = ?1 AND (?2 IS NULL OR pinned_at IS NULL)",
            params![id, pinned.then(|| stamp(now))],
        )
        .map_err(sql)?;
    Ok(())
}

/// The order of the Pinned group: placed notes first, as arranged, then any
/// never placed, newest first, as before there was a way to arrange them.
const PINNED_ORDER: &str = "n.pin_position IS NULL, n.pin_position, n.updated_at DESC";

/// Arranges the Pinned group. `ids` is the new order of the pinned notes the
/// list showed, which in a folder is only that folder's: they take the places
/// those same notes held, so pinned notes in other folders stay where they
/// were in All. Ids that aren't pinned notes are passed over.
pub fn reorder_pinned(connection: &mut Connection, ids: &[String]) -> Result<()> {
    let tx = connection.transaction().map_err(sql)?;
    let pinned: Vec<String> = {
        let mut statement = tx
            .prepare(&format!(
                "SELECT n.id FROM notes n JOIN note_folders f ON f.id = n.folder_id
                 WHERE n.pinned_at IS NOT NULL AND n.deleted_at IS NULL AND f.deleted_at IS NULL
                 ORDER BY {PINNED_ORDER}"
            ))
            .map_err(sql)?;
        statement
            .query_map([], |row| row.get(0))
            .map_err(sql)?
            .collect::<rusqlite::Result<_>>()
            .map_err(sql)?
    };
    let mut wanted: Vec<&String> = Vec::new();
    for id in ids {
        if pinned.contains(id) && !wanted.contains(&id) {
            wanted.push(id);
        }
    }
    let mut next = wanted.into_iter();
    let arranged: Vec<&String> = pinned
        .iter()
        .map(|id| {
            if ids.contains(id) {
                next.next().unwrap_or(id)
            } else {
                id
            }
        })
        .collect();
    for (position, id) in arranged.iter().enumerate() {
        tx.execute(
            "UPDATE notes SET pin_position = ?2 WHERE id = ?1",
            params![id, i64::try_from(position).unwrap_or(i64::MAX)],
        )
        .map_err(sql)?;
    }
    tx.commit().map_err(sql)
}

/// To the Trash, where it stays [`TRASH_DAYS`] days and can be put back.
pub fn trash_note(connection: &Connection, id: &str, now: DateTime<Utc>) -> Result<()> {
    connection
        .execute(
            "UPDATE notes SET deleted_at = ?2, pinned_at = NULL WHERE id = ?1",
            params![id, stamp(now)],
        )
        .map_err(sql)?;
    Ok(())
}

/// Back from the Trash. If its folder was deleted meanwhile, it goes to the
/// first folder there is.
pub fn restore_note(connection: &mut Connection, id: &str, now: DateTime<Utc>) -> Result<()> {
    let tx = connection.transaction().map_err(sql)?;
    let folder_live: bool = tx
        .query_row(
            "SELECT f.deleted_at IS NULL FROM notes n JOIN note_folders f ON f.id = n.folder_id WHERE n.id = ?1",
            [id],
            |row| row.get(0),
        )
        .map_err(sql)?;
    if !folder_live {
        let fallback: String = tx
            .query_row(
                // A link whose folder inside Links is gone goes back to
                // Links; a note, to the first of Notes' own folders.
                "SELECT CASE WHEN (SELECT f.parent_id FROM notes n
                                   JOIN note_folders f ON f.id = n.folder_id
                                   WHERE n.id = ?1) = ?2
                        THEN ?2
                        ELSE (SELECT id FROM note_folders
                              WHERE deleted_at IS NULL AND role = 'user'
                                AND parent_id IS NULL AND id <> ?2
                              ORDER BY position LIMIT 1) END",
                params![id, LINKS_FOLDER],
                |row| row.get::<_, Option<String>>(0),
            )
            .map_err(sql)?
            .map_or_else(|| daily_folder(&tx, now), Ok)?;
        tx.execute(
            "UPDATE notes SET folder_id = ?2 WHERE id = ?1",
            params![id, fallback],
        )
        .map_err(sql)?;
    }
    tx.execute("UPDATE notes SET deleted_at = NULL WHERE id = ?1", [id])
        .map_err(sql)?;
    tx.commit().map_err(sql)
}

/// What's in the Trash, most recently deleted first, with the days each has
/// left.
pub fn trash(connection: &Connection, now: DateTime<Utc>) -> Result<Vec<NoteTrashed>> {
    let mut statement = connection
        .prepare(
            "SELECT id, title, preview, deleted_at FROM notes
             WHERE deleted_at IS NOT NULL ORDER BY deleted_at DESC",
        )
        .map_err(sql)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(sql)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql)?;
    Ok(rows
        .into_iter()
        .map(|(id, title, preview, deleted_at)| {
            let gone = DateTime::parse_from_rfc3339(&deleted_at).map_or(now, |at| {
                at.with_timezone(&Utc) + Duration::days(TRASH_DAYS)
            });
            // Rounded up: a note with a few hours left still has "1 day".
            let hours = gone.signed_duration_since(now).num_hours().max(0);
            let days_left = u32::try_from((hours + 23) / 24).unwrap_or(0);
            NoteTrashed {
                id,
                title,
                preview,
                deleted_at,
                days_left,
            }
        })
        .collect())
}

/// Deletes notes from the Trash for good: one, or every one with `None`.
/// Only ever a note already in the Trash.
pub fn delete_forever(connection: &mut Connection, id: Option<&str>) -> Result<()> {
    let tx = connection.transaction().map_err(sql)?;
    tx.execute(
        "DELETE FROM note_search WHERE note_id IN
           (SELECT id FROM notes WHERE deleted_at IS NOT NULL AND (?1 IS NULL OR id = ?1))",
        [id],
    )
    .map_err(sql)?;
    tx.execute(
        "DELETE FROM notes WHERE deleted_at IS NOT NULL AND (?1 IS NULL OR id = ?1)",
        [id],
    )
    .map_err(sql)?;
    tx.execute(
        "DELETE FROM note_tags WHERE id NOT IN (SELECT tag_id FROM note_tag_links)",
        [],
    )
    .map_err(sql)?;
    prune_images(&tx)?;
    tx.commit().map_err(sql)
}

/// Empties the Trash of notes kept past [`TRASH_DAYS`].
pub fn purge_trash(connection: &mut Connection, now: DateTime<Utc>) -> Result<()> {
    let cutoff = stamp(now - Duration::days(TRASH_DAYS));
    let tx = connection.transaction().map_err(sql)?;
    tx.execute(
        "DELETE FROM note_search WHERE note_id IN
           (SELECT id FROM notes WHERE deleted_at IS NOT NULL AND deleted_at < ?1)",
        [&cutoff],
    )
    .map_err(sql)?;
    tx.execute(
        "DELETE FROM notes WHERE deleted_at IS NOT NULL AND deleted_at < ?1",
        [&cutoff],
    )
    .map_err(sql)?;
    tx.execute(
        "DELETE FROM note_tags WHERE id NOT IN (SELECT tag_id FROM note_tag_links)",
        [],
    )
    .map_err(sql)?;
    prune_images(&tx)?;
    tx.commit().map_err(sql)
}

/// A pasted image is kept while any note, in the Trash or not, still shows
/// it, and for a day after it's added, so one pasted and not yet saved (or
/// taken out and put back with Undo) isn't lost.
pub const IMAGE_PREFIX: &str = "sajilo-image:";

fn prune_images(tx: &Transaction) -> Result<()> {
    let cutoff = stamp(Utc::now() - Duration::days(1));
    tx.execute(
        "DELETE FROM note_images
         WHERE created_at < ?1
           AND NOT EXISTS (
             SELECT 1 FROM notes WHERE instr(body, ?2 || note_images.id) > 0
           )",
        params![cutoff, IMAGE_PREFIX],
    )
    .map_err(sql)?;
    Ok(())
}

/// Keeps a pasted image (already scaled and encoded) and gives back its id,
/// which the note refers to as `sajilo-image:<id>`.
pub fn add_image(
    connection: &Connection,
    image: &[u8],
    width: u32,
    height: u32,
    now: DateTime<Utc>,
) -> Result<String> {
    let id = format!("img-{}", new_id());
    connection
        .execute(
            "INSERT INTO note_images (id, width, height, image, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, width, height, image, stamp(now)],
        )
        .map_err(sql)?;
    Ok(id)
}

/// A kept image's bytes, if it's still there.
pub fn image(connection: &Connection, id: &str) -> Result<Option<Vec<u8>>> {
    connection
        .query_row("SELECT image FROM note_images WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()
        .map_err(sql)
}

/// The note as plain text for a message.
pub fn note_as_text(connection: &Connection, id: &str) -> Result<String> {
    let body: String = connection
        .query_row("SELECT body FROM notes WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .map_err(sql)?;
    Ok(core::plain_text(&body))
}

// ------------------------------------------------------------------ export

/// The image ids a body refers to, in order, once each.
fn image_ids(body: &str) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for (at, _) in body.match_indices(IMAGE_PREFIX) {
        let id: String = body[at + IMAGE_PREFIX.len()..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        if !id.is_empty() && !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

/// Writes the images `body` refers to into `dir` (as `<id>.jpg`) and gives
/// back the body pointing at them by `prefix` (`images/`), so the Markdown
/// opens anywhere with its pictures.
fn export_images(
    connection: &Connection,
    body: &str,
    dir: &std::path::Path,
    prefix: &str,
) -> Result<String> {
    let mut out = body.to_owned();
    for id in image_ids(body) {
        let Some(bytes) = image(connection, &id)? else {
            continue;
        };
        std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        std::fs::write(dir.join(format!("{id}.jpg")), bytes).map_err(|error| error.to_string())?;
        // Angle brackets keep a path with spaces in one piece.
        out = out.replace(
            &format!("({IMAGE_PREFIX}{id})"),
            &format!("(<{prefix}{id}.jpg>)"),
        );
    }
    Ok(out)
}

/// Saves one note as a Markdown file at `path`. Its pictures go in a folder
/// beside it, named after the file.
pub fn export_note(connection: &Connection, id: &str, path: &std::path::Path) -> Result<()> {
    let body: String = connection
        .query_row("SELECT body FROM notes WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()
        .map_err(sql)?
        .ok_or("This note was deleted.")?;
    let stem = path.file_stem().map_or_else(
        || "note".to_owned(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let images = format!("{stem} images");
    let parent = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    let body = export_images(
        connection,
        &body,
        &parent.join(&images),
        &format!("{images}/"),
    )?;
    std::fs::write(path, body).map_err(|error| error.to_string())
}

/// Saves every note (not the Trash) into `dir`, a folder of Markdown files
/// for each notes folder, pictures in `images`. Returns how many it wrote.
pub fn export_all(connection: &Connection, dir: &std::path::Path) -> Result<u32> {
    let mut statement = connection
        .prepare(
            "SELECT n.body, n.title, f.name, p.name FROM notes n
             JOIN note_folders f ON f.id = n.folder_id
             LEFT JOIN note_folders p ON p.id = f.parent_id
             WHERE n.deleted_at IS NULL AND f.deleted_at IS NULL
             ORDER BY p.name, f.name, n.created_at",
        )
        .map_err(sql)?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })
        .map_err(sql)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql)?;
    let mut taken = std::collections::HashSet::new();
    let mut written = 0;
    for (body, title, folder, parent) in rows {
        // A folder inside Links is a directory inside Links'.
        let folder = parent.map_or_else(
            || core::file_stem(&folder),
            |parent| format!("{}/{}", core::file_stem(&parent), core::file_stem(&folder)),
        );
        let stem = core::file_stem(&title);
        let mut name = format!("{folder}/{stem}.md");
        let mut n = 2;
        while !taken.insert(name.to_lowercase()) {
            name = format!("{folder}/{stem} ({n}).md");
            n += 1;
        }
        let up = "../".repeat(folder.matches('/').count() + 1);
        let body = export_images(
            connection,
            &body,
            &dir.join("images"),
            &format!("{up}images/"),
        )?;
        let path = dir.join(&name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        std::fs::write(path, body).map_err(|error| error.to_string())?;
        written += 1;
    }
    Ok(written)
}

// -------------------------------------------------------------- daily notes

/// Today's note's id, made (in the Daily folder, titled with the date) if
/// there isn't one yet. One trashed today is brought back rather than a
/// second made beside it.
pub fn daily_note(
    connection: &mut Connection,
    date: NepaliDate,
    language: Language,
    now: DateTime<Utc>,
) -> Result<String> {
    let tx = connection.transaction().map_err(sql)?;
    let id = daily_note_in(&tx, date, language, now)?;
    tx.commit().map_err(sql)?;
    Ok(id)
}

fn daily_note_in(
    tx: &Transaction,
    date: NepaliDate,
    language: Language,
    now: DateTime<Utc>,
) -> Result<String> {
    let day = core::daily_stem(date);
    let existing: Option<(String, bool)> = tx
        .query_row(
            "SELECT id, deleted_at IS NOT NULL FROM notes WHERE daily_bs = ?1",
            [&day],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(sql)?;
    if let Some((id, trashed)) = existing {
        if trashed {
            let folder = daily_folder(tx, now)?;
            tx.execute(
                "UPDATE notes SET deleted_at = NULL, folder_id = ?2 WHERE id = ?1",
                params![id, folder],
            )
            .map_err(sql)?;
        }
        return Ok(id);
    }
    let folder = daily_folder(tx, now)?;
    let body = format!("# {}\n", core::daily_title(date, language));
    insert_note(tx, &folder, &body, Some(&day), now)
}

/// Adds a jot to today's note under a time heading; returns the note's id.
pub fn jot(
    connection: &mut Connection,
    text: &str,
    date: NepaliDate,
    minutes: u32,
    language: Language,
    now: DateTime<Utc>,
) -> Result<String> {
    let text = limits::clip(&core::normalized(text), limits::NOTE);
    if text.is_empty() {
        return Err("Nothing to add.".to_owned());
    }
    let tx = connection.transaction().map_err(sql)?;
    let id = daily_note_in(&tx, date, language, now)?;
    let body: String = tx
        .query_row("SELECT body FROM notes WHERE id = ?1", [&id], |row| {
            row.get(0)
        })
        .map_err(sql)?;
    let body = clean_body(&core::append_jot(
        &body,
        &text,
        minutes,
        &core::daily_title(date, language),
    ));
    tx.execute(
        "UPDATE notes SET body = ?2, updated_at = ?3, revision = revision + 1 WHERE id = ?1",
        params![id, body, stamp(now)],
    )
    .map_err(sql)?;
    derive(&tx, &id, &body)?;
    tx.commit().map_err(sql)?;
    Ok(id)
}

/// Adds a line to the end of one note, from quick capture; returns its id.
/// The same rules as a jot, without the time heading.
pub fn add_line(
    connection: &mut Connection,
    id: &str,
    text: &str,
    now: DateTime<Utc>,
) -> Result<()> {
    let text = limits::clip(&core::normalized(text), limits::NOTE);
    if text.trim().is_empty() {
        return Err("Nothing to add.".to_owned());
    }
    let tx = connection.transaction().map_err(sql)?;
    let body: String = tx
        .query_row(
            "SELECT body FROM notes WHERE id = ?1 AND deleted_at IS NULL",
            [id],
            |row| row.get(0),
        )
        .optional()
        .map_err(sql)?
        .ok_or("This note was deleted.")?;
    let body = clean_body(&core::append_line(&body, &text));
    tx.execute(
        "UPDATE notes SET body = ?2, updated_at = ?3, revision = revision + 1 WHERE id = ?1",
        params![id, body, stamp(now)],
    )
    .map_err(sql)?;
    derive(&tx, id, &body)?;
    tx.commit().map_err(sql)
}

/// The live notes with a name of their own, newest first: the daily ones go by
/// their date, and saved links aren't notes.
pub fn names(connection: &Connection) -> Result<Vec<(String, String)>> {
    let mut statement = connection
        .prepare(&format!(
            "SELECT n.id, n.title FROM notes n JOIN note_folders f ON f.id = n.folder_id
             WHERE n.deleted_at IS NULL AND f.deleted_at IS NULL AND n.daily_bs IS NULL
               AND n.title <> '' AND NOT {IN_LINKS}
             ORDER BY n.updated_at DESC"
        ))
        .map_err(sql)?;
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(sql)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql)
}

/// What adding to a note changed, so that it can be taken back.
pub struct Added {
    pub id: String,
    revision: u32,
    before: Before,
}

enum Before {
    /// There was no such note.
    None,
    /// It was in the Trash, with this in it.
    Trashed(String),
    Live(String),
}

/// Adds `text` to the end of the note `to`, or else to today's under the time,
/// and remembers what was there.
pub fn add_to(
    connection: &mut Connection,
    to: Option<&str>,
    text: &str,
    date: NepaliDate,
    minutes: u32,
    language: Language,
    now: DateTime<Utc>,
) -> Result<Added> {
    let day = core::daily_stem(date);
    let (column, key) = to.map_or(("daily_bs", day.as_str()), |id| ("id", id));
    let before = connection
        .query_row(
            &format!("SELECT body, deleted_at IS NOT NULL FROM notes WHERE {column} = ?1"),
            [key],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?)),
        )
        .optional()
        .map_err(sql)?
        .map_or(Before::None, |(body, trashed)| {
            if trashed {
                Before::Trashed(body)
            } else {
                Before::Live(body)
            }
        });
    let id = if let Some(id) = to {
        add_line(connection, id, text, now)?;
        id.to_owned()
    } else {
        jot(connection, text, date, minutes, language, now)?
    };
    let revision = revision(connection, &id).ok_or("This note was deleted.")?;
    Ok(Added {
        id,
        revision,
        before,
    })
}

/// Puts a note back as it was before [`add_to`], unless it was written in
/// since.
pub fn take_back(connection: &mut Connection, added: &Added, now: DateTime<Utc>) -> Result<()> {
    let Added {
        id,
        revision: wrote,
        before,
    } = added;
    match before {
        Before::Live(body) => save_note(connection, id, body, *wrote, now).map(|_| ()),
        Before::Trashed(body) => {
            save_note(connection, id, body, *wrote, now)?;
            trash_note(connection, id, now)
        }
        Before::None => {
            if revision(connection, id) != Some(*wrote) {
                return Err("This note changed since.".to_owned());
            }
            trash_note(connection, id, now)?;
            delete_forever(connection, Some(id))
        }
    }
}

/// A note's revision, or `None` once it's gone or in the Trash.
pub fn revision(connection: &Connection, id: &str) -> Option<u32> {
    connection
        .query_row(
            "SELECT revision FROM notes WHERE id = ?1 AND deleted_at IS NULL",
            [id],
            |row| row.get(0),
        )
        .optional()
        .ok()
        .flatten()
}

/// Whether a note exists and is out of the Trash.
pub fn exists(connection: &Connection, id: &str) -> bool {
    revision(connection, id).is_some()
}

// --------------------------------------------------------------------- list

/// Folders and notes for the Notes tab, newest first with pinned on top.
/// Saved links and their folders are left out: [`links`] lists those.
pub fn list(connection: &Connection, clock: &Clock) -> Result<NotesList> {
    let mut statement = connection
        .prepare(&format!(
            "SELECT f.id, f.name, f.role,
                (SELECT COUNT(*) FROM notes n WHERE n.folder_id = f.id AND n.deleted_at IS NULL)
             FROM note_folders f WHERE f.deleted_at IS NULL AND NOT {IN_LINKS}
             ORDER BY f.role = 'daily' DESC, f.position, f.name_key"
        ))
        .map_err(sql)?;
    let folders = statement
        .query_map([], |row| {
            Ok(NoteFolder {
                id: row.get(0)?,
                name: row.get(1)?,
                role: row.get(2)?,
                count: row.get(3)?,
            })
        })
        .map_err(sql)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql)?;

    let mut statement = connection
        .prepare(&format!(
            "SELECT n.id, n.folder_id, n.title, n.preview, n.open_tasks, n.done_tasks,
                    n.pinned_at IS NOT NULL, n.created_at, n.updated_at,
                    (SELECT GROUP_CONCAT(t.name, char(31)) FROM note_tag_links l
                       JOIN note_tags t ON t.id = l.tag_id WHERE l.note_id = n.id),
                    (SELECT MIN(r.fire_at) FROM note_reminders r
                       WHERE r.note_id = n.id AND r.fire_at > ?1)
             FROM notes n JOIN note_folders f ON f.id = n.folder_id
             WHERE n.deleted_at IS NULL AND f.deleted_at IS NULL AND NOT {IN_LINKS}
             ORDER BY n.pinned_at IS NULL, {PINNED_ORDER}"
        ))
        .map_err(sql)?;
    let notes = statement
        .query_map([stamp(clock.now)], |row| {
            let updated_at: String = row.get(8)?;
            let tags: Option<String> = row.get(9)?;
            let (group, group_label) = group_of(&updated_at, clock);
            Ok(NoteSummary {
                id: row.get(0)?,
                folder_id: row.get(1)?,
                title: row.get(2)?,
                preview: row.get(3)?,
                open_tasks: row.get(4)?,
                done_tasks: row.get(5)?,
                pinned: row.get(6)?,
                created_at: row.get(7)?,
                updated_at,
                tags: tags
                    .map(|tags| tags.split('\u{1f}').map(str::to_owned).collect())
                    .unwrap_or_default(),
                group,
                group_label,
                next_reminder: row.get(10)?,
            })
        })
        .map_err(sql)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql)?;

    let trash_count: u32 = connection
        .query_row(
            "SELECT COUNT(*) FROM notes WHERE deleted_at IS NOT NULL",
            [],
            |row| row.get(0),
        )
        .map_err(sql)?;
    Ok(NotesList {
        folders,
        notes,
        trash_count,
    })
}

// -------------------------------------------------------------------- links

/// The folders inside Links, in their own order, with how many links each
/// holds.
pub fn link_folders(connection: &Connection) -> Result<Vec<NoteFolder>> {
    let mut statement = connection
        .prepare(
            "SELECT f.id, f.name,
                (SELECT COUNT(*) FROM notes n WHERE n.folder_id = f.id AND n.deleted_at IS NULL)
             FROM note_folders f WHERE f.deleted_at IS NULL AND f.parent_id = ?1
             ORDER BY f.position, f.name_key",
        )
        .map_err(sql)?;
    statement
        .query_map([LINKS_FOLDER], |row| {
            Ok(NoteFolder {
                id: row.get(0)?,
                name: row.get(1)?,
                role: "user".to_owned(),
                count: row.get(2)?,
            })
        })
        .map_err(sql)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql)
}

/// The folders inside Links and every saved link, newest first with starred
/// on top, for the Links page.
pub fn links(connection: &Connection, clock: &Clock) -> Result<LinksList> {
    let folders = link_folders(connection)?;
    let mut statement = connection
        .prepare(&format!(
            "SELECT n.id, n.folder_id, n.title, n.body, n.pinned_at IS NOT NULL, n.updated_at,
                    (SELECT MIN(r.fire_at) FROM note_reminders r
                       WHERE r.note_id = n.id AND r.fire_at > ?1)
             FROM notes n JOIN note_folders f ON f.id = n.folder_id
             WHERE n.deleted_at IS NULL AND f.deleted_at IS NULL AND {IN_LINKS}
             ORDER BY n.pinned_at IS NULL, {PINNED_ORDER}"
        ))
        .map_err(sql)?;
    let links = statement
        .query_map([stamp(clock.now)], |row| {
            let title: String = row.get(2)?;
            let body: String = row.get(3)?;
            let updated_at: String = row.get(5)?;
            let (group, group_label) = group_of(&updated_at, clock);
            let address = core::link_of(&body).map(str::to_owned);
            // With no words of its own, a link's title is its address: the
            // page writes that as the site's name instead.
            let wordless = address.is_some() && core::link_words(&body).is_empty();
            Ok(LinkSummary {
                id: row.get(0)?,
                folder_id: row.get(1)?,
                address,
                words: if wordless { String::new() } else { title },
                // Filled in by the command, from the icons kept on disk.
                pinned: row.get(4)?,
                updated_at,
                group,
                group_label,
                next_reminder: row.get(6)?,
            })
        })
        .map_err(sql)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql)?;
    Ok(LinksList {
        folder_id: LINKS_FOLDER.to_owned(),
        folders,
        links,
    })
}

/// Whether `folder_id` is the Links folder or a folder inside it, and there.
fn links_folder_is(tx: &Transaction, folder_id: &str) -> Result<bool> {
    tx.query_row(
        &format!(
            "SELECT EXISTS (SELECT 1 FROM note_folders f
             WHERE f.id = ?1 AND f.deleted_at IS NULL AND {IN_LINKS})"
        ),
        [folder_id],
        |row| row.get(0),
    )
    .map_err(sql)
}

/// Whether `address` is on the Links page already. One in the Trash isn't.
pub fn link_is_saved(connection: &Connection, address: &str) -> Result<bool> {
    let address = core::normalized(address);
    let mut statement = connection
        .prepare(&format!(
            "SELECT n.body
             FROM notes n JOIN note_folders f ON f.id = n.folder_id
             WHERE {IN_LINKS} AND n.deleted_at IS NULL AND f.deleted_at IS NULL"
        ))
        .map_err(sql)?;
    let bodies = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(sql)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql)?;
    Ok(bodies
        .iter()
        .any(|body| core::link_of(body) == Some(address.as_str())))
}

/// Saves a web address as a link, with a few words about it or none.
///
/// This is the one way a link is saved, whatever handed the address over: it
/// takes text and touches only the database, so the clipboard, a paste and
/// anything later (a browser) all end here.
///
/// An address already saved is not saved twice. That link moves to the top,
/// comes out of the Trash if it was there, and stays in the folder it is in
/// unless `folder` names another; `words`, when there are any, replace its
/// words and nothing else in the note, and with none it keeps what it had.
pub fn save_link(
    connection: &mut Connection,
    address: &str,
    words: &str,
    folder: Option<&str>,
    now: DateTime<Utc>,
) -> Result<LinkSaved> {
    // As a note stores it, so the same address always compares equal.
    let address = core::normalized(core::web_address(address).map_err(|error| error.to_string())?);
    let words = core::clean_words(&core::normalized(words));
    let tx = connection.transaction().map_err(sql)?;
    links_folder(&tx, now)?;
    if let Some(folder) = folder
        && !links_folder_is(&tx, folder)?
    {
        return Err("That folder no longer exists.".to_owned());
    }

    // Kept ones before trashed ones, so a link deleted and saved again
    // doesn't hide the copy still on the page.
    let existing: Option<(String, String, bool, String, bool)> = {
        let mut statement = tx
            .prepare(&format!(
                "SELECT n.id, n.body, f.deleted_at IS NULL, n.folder_id,
                        n.deleted_at IS NOT NULL
                 FROM notes n JOIN note_folders f ON f.id = n.folder_id
                 WHERE {IN_LINKS}
                 ORDER BY n.deleted_at IS NOT NULL, n.updated_at DESC"
            ))
            .map_err(sql)?;
        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })
            .map_err(sql)?
            .collect::<rusqlite::Result<Vec<(String, String, bool, String, bool)>>>()
            .map_err(sql)?;
        rows.into_iter()
            .find(|(_, body, ..)| core::link_of(body) == Some(address.as_str()))
    };

    let saved = if let Some((id, old_body, folder_live, old_folder, restored)) = existing {
        let body = if words.is_empty() {
            old_body.clone()
        } else {
            clean_body(&core::with_words(&old_body, &words))
        };
        let folder_id = match folder {
            Some(folder) => folder.to_owned(),
            None if folder_live => old_folder,
            None => LINKS_FOLDER.to_owned(),
        };
        if body != old_body {
            keep_revision(&tx, &id, &old_body, now)?;
        }
        tx.execute(
            "UPDATE notes SET body = ?2, folder_id = ?3, updated_at = ?4, deleted_at = NULL,
                 revision = revision + ?5
             WHERE id = ?1",
            params![id, body, folder_id, stamp(now), i64::from(body != old_body)],
        )
        .map_err(sql)?;
        if body != old_body {
            derive(&tx, &id, &body)?;
        }
        LinkSaved {
            words: core::link_words(&body).to_owned(),
            id,
            address,
            folder_id,
            created: false,
            restored,
        }
    } else {
        let folder_id = folder.unwrap_or(LINKS_FOLDER).to_owned();
        let id = insert_note(
            &tx,
            &folder_id,
            &core::link_body(&words, &address),
            None,
            now,
        )?;
        LinkSaved {
            id,
            address,
            words,
            folder_id,
            created: true,
            restored: false,
        }
    };
    tx.commit().map_err(sql)?;
    Ok(saved)
}

/// Changes a saved link: its address, its words, or both. Only those two
/// lines of the note change. Clearing the words leaves the link bare; an
/// address another link already has is refused rather than made a second
/// copy of it.
pub fn edit_link(
    connection: &mut Connection,
    id: &str,
    address: &str,
    words: &str,
    now: DateTime<Utc>,
) -> Result<LinkSaved> {
    let address = core::normalized(core::web_address(address).map_err(|error| error.to_string())?);
    let words = core::clean_words(&core::normalized(words));
    let tx = connection.transaction().map_err(sql)?;
    let gone = || "That link no longer exists.".to_owned();
    let (old_body, folder_id): (String, String) = tx
        .query_row(
            &format!(
                "SELECT n.body, n.folder_id FROM notes n
                 JOIN note_folders f ON f.id = n.folder_id
                 WHERE n.id = ?1 AND n.deleted_at IS NULL AND f.deleted_at IS NULL AND {IN_LINKS}"
            ),
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(sql)?
        .ok_or_else(gone)?;
    if core::link_of(&old_body).is_none() {
        return Err(gone());
    }
    let taken = core::link_of(&old_body) != Some(address.as_str()) && {
        let mut statement = tx
            .prepare(&format!(
                "SELECT n.body FROM notes n JOIN note_folders f ON f.id = n.folder_id
                 WHERE n.id <> ?1 AND n.deleted_at IS NULL AND f.deleted_at IS NULL AND {IN_LINKS}"
            ))
            .map_err(sql)?;
        let bodies = statement
            .query_map([id], |row| row.get::<_, String>(0))
            .map_err(sql)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(sql)?;
        bodies
            .iter()
            .any(|body| core::link_of(body) == Some(address.as_str()))
    };
    if taken {
        return Err("That link is already saved.".to_owned());
    }

    let body = clean_body(&core::with_words(
        &core::with_address(&old_body, &address),
        &words,
    ));
    if body != old_body {
        keep_revision(&tx, id, &old_body, now)?;
        tx.execute(
            "UPDATE notes SET body = ?2, updated_at = ?3, revision = revision + 1 WHERE id = ?1",
            params![id, body, stamp(now)],
        )
        .map_err(sql)?;
        derive(&tx, id, &body)?;
    }
    tx.commit().map_err(sql)?;
    Ok(LinkSaved {
        id: id.to_owned(),
        words: core::link_words(&body).to_owned(),
        address,
        folder_id,
        created: false,
        restored: false,
    })
}

/// A note's reminders still to come, soonest first.
pub fn reminders(
    connection: &Connection,
    note_id: &str,
    now: DateTime<Utc>,
    language: Language,
) -> Result<Vec<NoteReminder>> {
    let mut statement = connection
        .prepare(
            "SELECT id, line, fire_at FROM note_reminders
             WHERE note_id = ?1 AND fire_at > ?2 ORDER BY fire_at",
        )
        .map_err(sql)?;
    let rows = statement
        .query_map(params![note_id, stamp(now)], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(sql)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql)?;
    Ok(rows
        .into_iter()
        .filter_map(|(id, line, fire_at)| {
            let at = DateTime::parse_from_rfc3339(&fire_at)
                .ok()?
                .with_timezone(&Utc);
            Some(reminder_view(id, note_id, line, at, now, language))
        })
        .collect())
}

fn reminder_view(
    id: String,
    note_id: &str,
    line: Option<String>,
    at: DateTime<Utc>,
    now: DateTime<Utc>,
    language: Language,
) -> NoteReminder {
    use chrono::Timelike;
    let offset = sajilo_core::nepal_time::offset();
    let local = at.with_timezone(&offset);
    let today = now.with_timezone(&offset).date_naive();
    let date = local.date_naive();
    let day = if date == today {
        "today"
    } else if Some(date) == today.succ_opt() {
        "tomorrow"
    } else {
        "later"
    };
    let date_label = sajilo_core::calendar::bikram_sambat::nepali_date_from(date)
        .map_or_else(|_| date.to_string(), |bs| core::daily_title(bs, language));
    NoteReminder {
        id,
        note_id: note_id.to_owned(),
        line,
        fire_at: stamp(at),
        day: day.to_owned(),
        date_label,
        hour: local.hour(),
        minute: local.minute(),
    }
}

/// Sets a reminder on a note, or on one line of it. Its time must be ahead.
pub fn add_reminder(
    connection: &Connection,
    note_id: &str,
    line: Option<&str>,
    at: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Result<()> {
    if at <= now {
        return Err("Pick a time that hasn't passed yet.".to_owned());
    }
    if !exists(connection, note_id) {
        return Err("This note was deleted.".to_owned());
    }
    let held: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM note_reminders WHERE note_id = ?1 AND fire_at > ?2",
            params![note_id, stamp(now)],
            |row| row.get(0),
        )
        .map_err(sql)?;
    if held >= REMINDERS_PER_NOTE {
        return Err("This note already has as many reminders as it can hold.".to_owned());
    }
    let line = line
        .map(|line| {
            // Plain, without the checkbox a checklist line shows as.
            let plain = core::plain_text(line);
            let plain = plain.trim().trim_start_matches(['☐', '☑', '✓']).trim();
            limits::clip(plain, limits::TITLE)
        })
        .filter(|line| !line.is_empty());
    connection
        .execute(
            "DELETE FROM note_reminders WHERE fire_at < ?1",
            [stamp(now - Duration::hours(REMINDER_KEPT_HOURS))],
        )
        .map_err(sql)?;
    connection
        .execute(
            "INSERT INTO note_reminders (id, note_id, line, fire_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![new_id(), note_id, line, stamp(at), stamp(now)],
        )
        .map_err(sql)?;
    Ok(())
}

/// Takes a reminder off, returning the note it was on.
pub fn remove_reminder(connection: &Connection, id: &str) -> Result<Option<String>> {
    let note_id: Option<String> = connection
        .query_row(
            "SELECT note_id FROM note_reminders WHERE id = ?1",
            [id],
            |row| row.get(0),
        )
        .optional()
        .map_err(sql)?;
    connection
        .execute("DELETE FROM note_reminders WHERE id = ?1", [id])
        .map_err(sql)?;
    Ok(note_id)
}

/// Every reminder the scheduler may deliver: those still ahead and those
/// that came due recently, on notes out of the Trash. The id carries the
/// note's, `sajilo.note.<note>.<reminder>`, so "Open" can go to it.
pub fn pending_reminders(connection: &Connection, now: DateTime<Utc>) -> Vec<PlannedNotification> {
    let Ok(mut statement) = connection.prepare(
        "SELECT r.id, r.note_id, r.line, r.fire_at, n.title FROM note_reminders r
         JOIN notes n ON n.id = r.note_id
         WHERE n.deleted_at IS NULL AND r.fire_at > ?1 ORDER BY r.fire_at LIMIT 64",
    ) else {
        return Vec::new();
    };
    let since = stamp(now - Duration::hours(sajilo_core::notify::LATE_FIRE_WINDOW_HOURS));
    statement
        .query_map([since], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })
        .map(|rows| {
            rows.filter_map(std::result::Result::ok)
                .filter_map(|(id, note_id, line, fire_at, title)| {
                    let fire_at = DateTime::parse_from_rfc3339(&fire_at)
                        .ok()?
                        .with_timezone(&Utc);
                    let (title, body) = match line {
                        Some(line) => (line, title),
                        None => (title, String::new()),
                    };
                    Some(PlannedNotification {
                        id: format!("sajilo.note.{note_id}.{id}"),
                        kind: ReminderKind::Note,
                        title: if title.is_empty() {
                            "Note".to_owned()
                        } else {
                            title
                        },
                        body,
                        fire_at,
                        link: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The list heading a note edited at `updated_at` goes under.
fn group_of(updated_at: &str, clock: &Clock) -> (String, String) {
    let Some(day) = DateTime::parse_from_rfc3339(updated_at).ok().map(|time| {
        time.with_timezone(&sajilo_core::nepal_time::offset())
            .date_naive()
    }) else {
        return ("older".to_owned(), String::new());
    };
    let days = (clock.today - day).num_days();
    let (group, labels) = match days {
        ..=0 => ("today", ("Today", "आज")),
        1 => ("yesterday", ("Yesterday", "हिजो")),
        2..=6 => ("week", ("This week", "यो हप्ता")),
        _ => {
            let Ok(bs) = sajilo_core::calendar::bikram_sambat::nepali_date_from(day) else {
                return ("older".to_owned(), String::new());
            };
            let label = match clock.language {
                Language::En => format!("{} {}", bs.english_month_name(), bs.year),
                Language::Ne => format!(
                    "{} {}",
                    bs.nepali_month_name(),
                    sajilo_core::numerals::devanagari(bs.year, None)
                ),
            };
            return (format!("{:04}-{:02}", bs.year, bs.month), label);
        }
    };
    let label = match clock.language {
        Language::En => labels.0,
        Language::Ne => labels.1,
    };
    (group.to_owned(), label.to_owned())
}

// -------------------------------------------------------------------- tasks

/// The Tasks list's headings, in order.
const TASK_GROUPS: [(&str, &str, &str); 6] = [
    ("overdue", "Overdue", "म्याद नाघेका"),
    ("today", "Today", "आज"),
    ("tomorrow", "Tomorrow", "भोलि"),
    ("week", "This week", "यो हप्ता"),
    ("later", "Later", "पछि"),
    ("none", "No date", "मिति नतोकिएका"),
];

/// Every open checklist item in every note out of the Trash (saved links
/// aside: Tasks opens its notes in Notes, where links aren't): overdue first,
/// then by the day each is due, then those with no date, each heading's items
/// in the order of the notes' list (pinned, then newest).
pub fn tasks(connection: &Connection, clock: &Clock) -> Result<Vec<NoteTask>> {
    let mut statement = connection
        .prepare(&format!(
            "SELECT n.id, n.folder_id, n.title, n.body
             FROM notes n JOIN note_folders f ON f.id = n.folder_id
             WHERE n.deleted_at IS NULL AND f.deleted_at IS NULL AND n.open_tasks > 0
               AND NOT {IN_LINKS}
             ORDER BY n.pinned_at IS NULL, {PINNED_ORDER}"
        ))
        .map_err(sql)?;
    let notes = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(sql)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql)?;

    let mut found: Vec<(usize, Option<NaiveDate>, NoteTask)> = Vec::new();
    for (id, folder_id, title, body) in notes {
        for task in core::tasks(&body, clock.today) {
            if task.done {
                continue;
            }
            let group = task_group(task.due, clock.today);
            let (key, en, ne) = TASK_GROUPS[group];
            let label = match clock.language {
                Language::En => en,
                Language::Ne => ne,
            };
            found.push((
                group,
                task.due,
                NoteTask {
                    note_id: id.clone(),
                    note_title: title.clone(),
                    folder_id: folder_id.clone(),
                    line: u32::try_from(task.line).unwrap_or(u32::MAX),
                    text: task.text,
                    due: task.due.map(|date| date.to_string()),
                    due_label: task
                        .due
                        .map(|date| due_label(date, group, clock.language))
                        .unwrap_or_default(),
                    group: key.to_owned(),
                    group_label: label.to_owned(),
                },
            ));
        }
    }
    // Stable: items of one note on one day keep the note's own order.
    found.sort_by_key(|(group, due, _)| (*group, *due));
    Ok(found.into_iter().map(|(_, _, task)| task).collect())
}

/// Which of [`TASK_GROUPS`] an item due on `due` goes under.
fn task_group(due: Option<NaiveDate>, today: NaiveDate) -> usize {
    let Some(due) = due else { return 5 };
    match (due - today).num_days() {
        days if days < 0 => 0,
        0 => 1,
        1 => 2,
        2..=6 => 3,
        _ => 4,
    }
}

/// `Poush 8`, or `Wed, Poush 8` for a day this week, or the same in Nepali.
fn due_label(date: NaiveDate, group: usize, language: Language) -> String {
    use chrono::Datelike;
    let words = core::due_words(date, language).unwrap_or_else(|| date.to_string());
    if group != 3 {
        return words;
    }
    let weekday = date.weekday().num_days_from_sunday() as usize;
    let day = match language {
        Language::En => ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][weekday],
        Language::Ne => ["आइत", "सोम", "मंगल", "बुध", "बिही", "शुक्र", "शनि"][weekday],
    };
    format!("{day}, {words}")
}

/// Ticks or unticks the checklist item on `line` of a note, from the Tasks
/// list. `text` is the item's words as the list showed them: if the note has
/// changed so that line holds something else, nothing is ticked.
pub fn toggle_task(
    connection: &mut Connection,
    id: &str,
    line: u32,
    text: &str,
    clock: &Clock,
) -> Result<NoteSaved> {
    let (body, revision): (String, u32) = connection
        .query_row(
            "SELECT body, revision FROM notes WHERE id = ?1 AND deleted_at IS NULL",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(sql)?
        .ok_or("This note was deleted.")?;
    let line = line as usize;
    let matches = core::tasks(&body, clock.today)
        .iter()
        .any(|task| task.line == line && task.text == text);
    if !matches {
        return Err("That item changed in its note. Open the note to tick it.".to_owned());
    }
    let ticked = core::toggle_task(&body, line);
    save_note(connection, id, &ticked, revision, clock.now)
}

// ------------------------------------------------------------------- search

/// Notes and saved links matching every word of `query`, best first,
/// optionally within one folder (and the folders inside it). Each word also matches as the start of a longer one, so `काठ`
/// finds `काठमाडौं` and `budg` finds `budget`.
pub fn search(
    connection: &Connection,
    query: &str,
    folder_id: Option<&str>,
) -> Result<Vec<NoteSearchHit>> {
    let words: Vec<String> = core::normalized(query)
        .split_whitespace()
        .map(|word| {
            word.trim_matches(|c: char| !c.is_alphanumeric() && !is_mark(c))
                .to_owned()
        })
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() {
        return Ok(Vec::new());
    }
    // Each word quoted (so FTS5 reads it as text, not syntax), then `*`.
    let match_expr = words
        .iter()
        .map(|word| format!("\"{}\"*", word.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" ");
    let mut statement = connection
        .prepare(&format!(
            "SELECT n.id, n.folder_id,
                    highlight(note_search, 1, char(1), char(2)),
                    snippet(note_search, 2, char(1), char(2), '…', 14),
                    CASE WHEN {IN_LINKS} THEN n.body END
             FROM note_search s JOIN notes n ON n.id = s.note_id
             JOIN note_folders f ON f.id = n.folder_id
             WHERE note_search MATCH ?1 AND n.deleted_at IS NULL AND f.deleted_at IS NULL
               AND (?2 IS NULL OR n.folder_id = ?2 OR f.parent_id = ?2)
             ORDER BY bm25(note_search, 0.0, 6.0, 1.0, 3.0)
             LIMIT ?3"
        ))
        .map_err(sql)?;
    let hits = statement
        .query_map(params![match_expr, folder_id, SEARCH_LIMIT], |row| {
            let link_body: Option<String> = row.get(4)?;
            Ok(NoteSearchHit {
                id: row.get(0)?,
                folder_id: row.get(1)?,
                title: marked(&row.get::<_, String>(2)?),
                snippet: marked(&row.get::<_, String>(3)?),
                link: link_body.and_then(|body| core::link_of(&body).map(str::to_owned)),
            })
        })
        .map_err(sql)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(sql)?;
    Ok(hits)
}

fn is_mark(c: char) -> bool {
    matches!(c, '\u{0900}'..='\u{0903}' | '\u{093A}'..='\u{094F}' | '\u{0951}'..='\u{0957}' | '\u{0962}'..='\u{0963}')
}

/// Splits text FTS5 marked with \x01…\x02 into plain and matched parts,
/// Markdown symbols taken out of the plain ones.
fn marked(text: &str) -> Vec<NoteTextPart> {
    let mut parts = Vec::new();
    let mut hit = false;
    let mut current = String::new();
    for c in text.chars() {
        match c {
            '\u{1}' | '\u{2}' => {
                if !current.is_empty() {
                    parts.push(NoteTextPart {
                        text: std::mem::take(&mut current),
                        hit,
                    });
                }
                hit = c == '\u{1}';
            }
            '\n' => current.push(' '),
            '#' | '*' | '`' | '[' | ']' | '>' | '=' | '~' if !hit => {}
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        parts.push(NoteTextPart { text: current, hit });
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> Connection {
        let mut connection = Connection::open_in_memory().unwrap();
        crate::db::prepare(&connection).unwrap();
        ensure_ready(&mut connection, Language::En, now()).unwrap();
        connection
    }

    fn now() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-09-30T06:00:00Z")
            .unwrap()
            .with_timezone(&Utc)
    }

    fn clock() -> Clock {
        Clock {
            now: now(),
            today: NaiveDate::from_ymd_opt(2026, 9, 30).unwrap(),
            language: Language::En,
        }
    }

    #[test]
    fn what_was_added_to_a_note_can_be_taken_back() {
        let mut connection = fresh();
        let day = NepaliDate::new(2083, 6, 14);
        let add = |connection: &mut Connection, to: Option<&str>, text: &str| {
            add_to(connection, to, text, day, 540, Language::En, now()).unwrap()
        };
        let body = |connection: &Connection, id: &str| -> Option<String> {
            connection
                .query_row(
                    "SELECT body FROM notes WHERE id = ?1 AND deleted_at IS NULL",
                    [id],
                    |row| row.get(0),
                )
                .optional()
                .unwrap()
        };

        // Today's note, made for it: gone again.
        let milk = add(&mut connection, None, "Milk");
        assert!(body(&connection, &milk.id).unwrap().contains("Milk"));
        take_back(&mut connection, &milk, now()).unwrap();
        assert!(body(&connection, &milk.id).is_none());
        assert!(trash(&connection, now()).unwrap().is_empty());

        // There already: as it was.
        let milk = add(&mut connection, None, "Milk");
        let before = body(&connection, &milk.id);
        let eggs = add(&mut connection, None, "Eggs");
        take_back(&mut connection, &eggs, now()).unwrap();
        assert_eq!(body(&connection, &milk.id), before);

        // In the Trash: back there, with what it held.
        trash_note(&connection, &milk.id, now()).unwrap();
        let rice = add(&mut connection, None, "Rice");
        assert_eq!(rice.id, milk.id);
        take_back(&mut connection, &rice, now()).unwrap();
        assert!(body(&connection, &milk.id).is_none());
        let trashed = trash(&connection, now()).unwrap();
        assert_eq!(trashed.len(), 1);
        restore_note(&mut connection, &milk.id, now()).unwrap();
        assert_eq!(body(&connection, &milk.id), before);

        // Written in since: left alone.
        let bread = add(&mut connection, Some(&milk.id), "Bread");
        add(&mut connection, Some(&milk.id), "Butter");
        assert!(take_back(&mut connection, &bread, now()).is_err());
        assert!(body(&connection, &milk.id).unwrap().contains("Butter"));
    }

    fn folder(connection: &Connection, name: &str) -> String {
        list(connection, &clock())
            .unwrap()
            .folders
            .into_iter()
            .find(|folder| folder.name == name)
            .unwrap()
            .id
    }

    #[test]
    fn lists_open_tasks_by_due_date_and_ticks_them() {
        let mut connection = fresh();
        let office = folder(&connection, "Office");
        // Today is Ashwin 14, 2083, a Wednesday.
        let id = create_note(
            &mut connection,
            &office,
            "Sprint\n\n- [ ] Ship it @Ashwin 13\n- [ ] Demo @Ashwin 14\n- [x] Done already @Ashwin 14\n- [ ] Review @Ashwin 17\n- [ ] Someday\n",
            now(),
        )
        .unwrap();
        let found = tasks(&connection, &clock()).unwrap();
        let mine: Vec<_> = found.iter().filter(|task| task.note_id == id).collect();
        let summary: Vec<_> = mine
            .iter()
            .map(|task| {
                (
                    task.group.as_str(),
                    task.text.as_str(),
                    task.due_label.as_str(),
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                ("overdue", "Ship it", "Ashwin 13"),
                ("today", "Demo", "Ashwin 14"),
                ("week", "Review", "Sat, Ashwin 17"),
                ("none", "Someday", ""),
            ]
        );
        assert_eq!(mine[0].note_title, "Sprint");
        assert_eq!(mine[0].line, 2);

        // Ticked from the list, it leaves the list and the note says so.
        toggle_task(&mut connection, &id, 3, "Demo", &clock()).unwrap();
        let body = open_note(&connection, &id, now(), Language::En)
            .unwrap()
            .body;
        assert!(body.contains("- [x] Demo @Ashwin 14"));
        assert!(
            !tasks(&connection, &clock())
                .unwrap()
                .iter()
                .any(|task| task.text == "Demo")
        );
        // A line that no longer holds what the list showed is left alone.
        assert!(toggle_task(&mut connection, &id, 2, "Something else", &clock()).is_err());
    }

    #[test]
    fn starts_with_daily_office_personal_and_a_welcome_note() {
        let mut connection = fresh();
        ensure_ready(&mut connection, Language::En, now()).unwrap();
        let listed = list(&connection, &clock()).unwrap();
        let names: Vec<_> = listed.folders.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            ["Daily", "Office", "Personal"],
            "seeded once, not twice"
        );
        assert_eq!(listed.notes.len(), 1);
        assert_eq!(listed.notes[0].title, "Welcome to Notes");
        assert_eq!(listed.notes[0].open_tasks, 2);
        assert_eq!(listed.notes[0].tags, ["ideas"]);
        assert_eq!(listed.notes[0].group, "today");
    }

    #[test]
    fn saves_derive_everything_and_stale_saves_are_refused() {
        let mut connection = fresh();
        let office = folder(&connection, "Office");
        let id = create_note(&mut connection, &office, "", now()).unwrap();
        let saved = save_note(
            &mut connection,
            &id,
            "Budget review\nWith [[Ramesh]] #meeting #काम\n- [ ] Send sheet",
            1,
            now(),
        )
        .unwrap();
        assert_eq!((saved.title.as_str(), saved.revision), ("Budget review", 2));
        assert!(save_note(&mut connection, &id, "older text", 1, now()).is_err());

        let other = create_note(&mut connection, &office, "Ramesh\nFinance lead", now()).unwrap();
        let opened = open_note(&connection, &other, now(), Language::En).unwrap();
        assert_eq!(opened.linked_from.len(), 1);
        assert_eq!(opened.linked_from[0].line, "With Ramesh #meeting #काम");

        let summary = list(&connection, &clock()).unwrap().notes;
        let budget = summary.iter().find(|note| note.id == id).unwrap();
        assert_eq!(budget.tags, ["meeting", "काम"]);
        assert_eq!(budget.open_tasks, 1);
    }

    #[test]
    fn search_finds_english_and_nepali_words_and_their_starts() {
        let mut connection = fresh();
        let personal = folder(&connection, "Personal");
        create_note(
            &mut connection,
            &personal,
            "पोखरा यात्रा\nकाठमाडौंबाट बस भाडा",
            now(),
        )
        .unwrap();
        create_note(
            &mut connection,
            &personal,
            "Budget 2083\nhosting costs",
            now(),
        )
        .unwrap();
        let find = |query: &str| {
            search(&connection, query, None)
                .unwrap()
                .into_iter()
                .map(|hit| {
                    hit.title
                        .iter()
                        .map(|part| part.text.clone())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(find("यात्रा"), ["पोखरा यात्रा"]);
        assert_eq!(
            find("काठमाडौं"),
            ["पोखरा यात्रा"],
            "the start of a longer word"
        );
        assert_eq!(find("budg host"), ["Budget 2083"]);
        assert!(find("\"*)(").is_empty(), "syntax in a query is only text");
        let hit = &search(&connection, "hosting", None).unwrap()[0];
        assert!(
            hit.snippet
                .iter()
                .any(|part| part.hit && part.text == "hosting")
        );
    }

    #[test]
    fn folders_are_unique_ignoring_case_and_never_lose_notes() {
        let mut connection = fresh();
        assert!(create_folder(&mut connection, "office", None, now()).is_err());
        let office = folder(&connection, "Office");
        assert!(delete_folder(&connection, &office, now()).is_ok(), "empty");
        let daily = folder(&connection, "Daily");
        assert!(delete_folder(&connection, &daily, now()).is_err());

        let personal = folder(&connection, "Personal");
        assert!(
            delete_folder(&connection, &personal, now()).is_err(),
            "holds the welcome note"
        );
        let work = create_folder(&mut connection, "Work", None, now()).unwrap();
        let id = create_note(&mut connection, &work, "Plan", now()).unwrap();
        trash_note(&connection, &id, now()).unwrap();
        delete_folder(&connection, &work, now()).unwrap();
        restore_note(&mut connection, &id, now()).unwrap();
        let back = list(&connection, &clock())
            .unwrap()
            .notes
            .into_iter()
            .find(|n| n.id == id)
            .unwrap();
        assert_eq!(
            back.folder_id, personal,
            "its folder went, so it lands in the first one"
        );
    }

    #[test]
    fn the_trash_lists_counts_down_and_deletes_only_what_is_in_it() {
        let mut connection = fresh();
        let personal = folder(&connection, "Personal");
        let keep = create_note(&mut connection, &personal, "Keep me", now()).unwrap();
        let old = create_note(&mut connection, &personal, "Old", now()).unwrap();
        let new = create_note(&mut connection, &personal, "New", now()).unwrap();
        trash_note(
            &connection,
            &old,
            now() - Duration::days(29) - Duration::hours(12),
        )
        .unwrap();
        trash_note(&connection, &new, now()).unwrap();

        let listed = trash(&connection, now()).unwrap();
        let days: Vec<_> = listed
            .iter()
            .map(|note| (note.title.as_str(), note.days_left))
            .collect();
        assert_eq!(days, [("New", 30), ("Old", 1)]);
        assert_eq!(list(&connection, &clock()).unwrap().trash_count, 2);

        delete_forever(&mut connection, Some(&keep)).unwrap();
        assert!(
            open_note(&connection, &keep, now(), Language::En).is_ok(),
            "not in the Trash, so kept"
        );
        delete_forever(&mut connection, Some(&new)).unwrap();
        assert_eq!(trash(&connection, now()).unwrap().len(), 1);
        delete_forever(&mut connection, None).unwrap();
        assert!(trash(&connection, now()).unwrap().is_empty());
    }

    #[test]
    fn the_welcome_note_speaks_the_app_language() {
        let mut connection = Connection::open_in_memory().unwrap();
        crate::db::prepare(&connection).unwrap();
        ensure_ready(&mut connection, Language::Ne, now()).unwrap();
        let notes = list(&connection, &clock()).unwrap().notes;
        assert_eq!(notes[0].title, "नोटमा स्वागत छ");
        assert_eq!(notes[0].tags, ["विचार"]);
    }

    #[test]
    fn jots_land_in_one_daily_note_and_the_trash_empties_after_30_days() {
        let mut connection = fresh();
        let date = NepaliDate::new(2083, 6, 14);
        let first = jot(&mut connection, "Standup", date, 600, Language::En, now()).unwrap();
        let second = jot(
            &mut connection,
            "[] Call dai",
            date,
            605,
            Language::En,
            now(),
        )
        .unwrap();
        assert_eq!(first, second);
        let body = open_note(&connection, &first, now(), Language::En)
            .unwrap()
            .body;
        assert_eq!(
            body,
            "# Ashwin 14, 2083\n\n### 10:00\nStandup\n\n- [ ] Call dai\n"
        );

        trash_note(&connection, &first, now()).unwrap();
        assert_eq!(
            daily_note(&mut connection, date, Language::En, now()).unwrap(),
            first,
            "brought back"
        );
        trash_note(&connection, &first, now()).unwrap();
        purge_trash(&mut connection, now() + Duration::days(31)).unwrap();
        assert!(open_note(&connection, &first, now(), Language::En).is_err());
        assert!(search(&connection, "Standup", None).unwrap().is_empty());
    }

    fn pinned_order(connection: &Connection) -> Vec<String> {
        list(connection, &clock())
            .unwrap()
            .notes
            .into_iter()
            .filter(|note| note.pinned)
            .map(|note| note.title)
            .collect()
    }

    #[test]
    fn the_pinned_group_keeps_the_order_it_was_dragged_into() {
        let mut connection = fresh();
        let office = folder(&connection, "Office");
        let personal = folder(&connection, "Personal");
        let mut pin = |title: &str, folder: &str, minutes: i64| {
            let at = now() - chrono::Duration::minutes(minutes);
            let id = create_note(&mut connection, folder, &format!("{title}\nbody"), at).unwrap();
            pin_note(&connection, &id, true, at).unwrap();
            id
        };
        let rent = pin("Rent", &office, 30);
        let gym = pin("Gym", &personal, 20);
        let tax = pin("Tax", &office, 10);
        // A note pinned before pins could be arranged has no place yet: it
        // sits below every placed one.
        let old = pin("Old", &office, 60);
        connection
            .execute("UPDATE notes SET pin_position = NULL WHERE id = ?1", [&old])
            .unwrap();
        // Each new pin goes on top.
        assert_eq!(pinned_order(&connection), ["Tax", "Gym", "Rent", "Old"]);

        reorder_pinned(&mut connection, &[rent.clone(), tax.clone(), gym.clone()]).unwrap();
        assert_eq!(pinned_order(&connection), ["Rent", "Tax", "Gym", "Old"]);

        // Editing a placed note doesn't move it.
        save_note(&mut connection, &gym, "Gym\nlegs", 1, now()).unwrap();
        assert_eq!(pinned_order(&connection), ["Rent", "Tax", "Gym", "Old"]);

        // Arranged inside Office only: Office's two swap within the places
        // they held, and Personal's Gym stays between them in All.
        reorder_pinned(&mut connection, &[tax.clone(), rent.clone()]).unwrap();
        assert_eq!(pinned_order(&connection), ["Tax", "Rent", "Gym", "Old"]);

        // Unpinned and pinned again, a note comes back on top.
        pin_note(&connection, &gym, false, now()).unwrap();
        pin_note(&connection, &gym, true, now()).unwrap();
        assert_eq!(pinned_order(&connection), ["Gym", "Tax", "Rent", "Old"]);
    }

    #[test]
    fn reordering_passes_over_notes_that_are_not_pinned() {
        let mut connection = fresh();
        let office = folder(&connection, "Office");
        let loose = create_note(&mut connection, &office, "Loose\nnot pinned", now()).unwrap();
        let before = pinned_order(&connection);
        reorder_pinned(&mut connection, &[loose, "no-such-note".to_owned()]).unwrap();
        assert_eq!(pinned_order(&connection), before);
        assert!(
            list(&connection, &clock())
                .unwrap()
                .notes
                .iter()
                .any(|note| note.title == "Loose" && !note.pinned)
        );
    }

    #[test]
    fn moving_a_note_keeps_its_place_in_the_list() {
        let mut connection = fresh();
        let office = folder(&connection, "Office");
        let personal = folder(&connection, "Personal");
        let earlier = now() - chrono::Duration::hours(3);
        let older = create_note(&mut connection, &office, "Older\nfirst", earlier).unwrap();
        let newer = create_note(&mut connection, &office, "Newer\nsecond", now()).unwrap();
        let order = |connection: &Connection| -> Vec<String> {
            list(connection, &clock())
                .unwrap()
                .notes
                .into_iter()
                .filter(|note| note.id == older || note.id == newer)
                .map(|note| note.id)
                .collect()
        };
        assert_eq!(order(&connection), [newer.clone(), older.clone()]);

        move_note(&mut connection, &older, &personal).unwrap();

        assert_eq!(
            order(&connection),
            [newer, older.clone()],
            "filed away, not edited: it doesn't jump to the top"
        );
        let moved = list(&connection, &clock())
            .unwrap()
            .notes
            .into_iter()
            .find(|note| note.id == older)
            .unwrap();
        assert_eq!(moved.folder_id, personal);
        assert_eq!(moved.updated_at, stamp(earlier));
    }

    #[test]
    fn a_line_from_quick_capture_moves_the_revision_on() {
        let mut connection = fresh();
        let office = folder(&connection, "Office");
        let id = create_note(&mut connection, &office, "Errands\n", now()).unwrap();
        let before = revision(&connection, &id).unwrap();
        add_line(&mut connection, &id, "[] Renew licence", now()).unwrap();
        let opened = open_note(&connection, &id, now(), Language::En).unwrap();
        assert_eq!(opened.body, "Errands\n\n- [ ] Renew licence\n");
        assert_eq!(
            opened.revision,
            before + 1,
            "an open editor sees it moved on"
        );
        assert!(add_line(&mut connection, &id, "  ", now()).is_err());

        trash_note(&connection, &id, now()).unwrap();
        assert!(!exists(&connection, &id));
        assert!(add_line(&mut connection, &id, "Too late", now()).is_err());
    }

    #[test]
    fn reminders_show_what_is_ahead_and_reach_the_scheduler() {
        let mut connection = fresh();
        let office = folder(&connection, "Office");
        let id = create_note(
            &mut connection,
            &office,
            "Rent\n- [ ] pay **landlord**",
            now(),
        )
        .unwrap();
        let soon = now() + Duration::hours(2);
        assert!(add_reminder(&connection, &id, None, now() - Duration::minutes(1), now()).is_err());
        add_reminder(
            &connection,
            &id,
            Some("- [ ] pay **landlord**"),
            soon,
            now(),
        )
        .unwrap();
        add_reminder(&connection, &id, None, now() + Duration::days(3), now()).unwrap();

        let listed = reminders(&connection, &id, now(), Language::En).unwrap();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].line.as_deref(), Some("pay landlord"));
        assert_eq!(listed[1].day, "later");
        let summary = list(&connection, &clock()).unwrap();
        let rent = summary.notes.iter().find(|note| note.id == id).unwrap();
        assert_eq!(rent.next_reminder.as_deref(), Some(stamp(soon).as_str()));

        let due = pending_reminders(&connection, soon);
        assert_eq!(due.len(), 2, "one just due, one ahead");
        assert_eq!(due[0].title, "pay landlord");
        assert_eq!(due[0].body, "Rent");
        assert!(due[0].id.starts_with(&format!("sajilo.note.{id}.")));

        trash_note(&connection, &id, now()).unwrap();
        assert!(
            pending_reminders(&connection, now()).is_empty(),
            "trashed notes stay quiet"
        );
        restore_note(&mut connection, &id, now()).unwrap();
        assert_eq!(
            remove_reminder(&connection, &listed[0].id).unwrap(),
            Some(id.clone())
        );
        assert_eq!(
            reminders(&connection, &id, now(), Language::En)
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn export_writes_markdown_with_its_pictures_beside_it() {
        let mut connection = fresh();
        let office = folder(&connection, "Office");
        let picture = add_image(&connection, b"jpeg", 1, 1, now()).unwrap();
        let id = create_note(
            &mut connection,
            &office,
            &format!("Plan: A/B\n![](sajilo-image:{picture})\n"),
            now(),
        )
        .unwrap();
        create_note(&mut connection, &office, "Plan: A/B\nagain", now()).unwrap();
        let dir = std::env::temp_dir().join(format!("sajilo-export-{}", new_id()));

        export_note(&connection, &id, &dir.join("one.md")).unwrap();
        let one = std::fs::read_to_string(dir.join("one.md")).unwrap();
        assert!(one.contains(&format!("(<one images/{picture}.jpg>)")));
        assert_eq!(
            std::fs::read(dir.join("one images").join(format!("{picture}.jpg"))).unwrap(),
            b"jpeg"
        );

        let all = dir.join("all");
        assert!(export_all(&connection, &all).unwrap() >= 3);
        assert!(all.join("Office/Plan A B.md").exists());
        assert!(
            all.join("Office/Plan A B (2).md").exists(),
            "same titles don't overwrite"
        );
        assert!(all.join("images").join(format!("{picture}.jpg")).exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    // ---------------------------------------------------------------- links

    const FLAT: &str = "https://example.com/flats/12";

    fn link(connection: &Connection, id: &str) -> LinkSummary {
        links(connection, &clock())
            .unwrap()
            .links
            .into_iter()
            .find(|link| link.id == id)
            .unwrap()
    }

    fn body(connection: &Connection, id: &str) -> String {
        connection
            .query_row("SELECT body FROM notes WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .unwrap()
    }

    #[test]
    fn a_link_saves_with_words_and_without() {
        let mut connection = fresh();
        let with = save_link(
            &mut connection,
            FLAT,
            "Flat for rent, Baneshwor",
            None,
            now(),
        )
        .unwrap();
        assert!(with.created);
        assert_eq!(with.folder_id, LINKS_FOLDER);
        assert_eq!(
            body(&connection, &with.id),
            format!("Flat for rent, Baneshwor\n{FLAT}\n")
        );
        let listed = link(&connection, &with.id);
        assert_eq!(listed.address.as_deref(), Some(FLAT));
        assert_eq!(listed.words, "Flat for rent, Baneshwor");

        let bare = save_link(
            &mut connection,
            "  https://example.org/form  ",
            "",
            None,
            now(),
        )
        .unwrap();
        assert_eq!(
            bare.address, "https://example.org/form",
            "only the space around it goes"
        );
        assert_eq!(body(&connection, &bare.id), "https://example.org/form\n");
        let listed = link(&connection, &bare.id);
        assert_eq!(listed.address.as_deref(), Some("https://example.org/form"));
        assert_eq!(listed.words, "", "its address is not its words");
    }

    #[test]
    fn an_address_comes_back_exactly_as_it_was_saved() {
        let mut connection = fresh();
        let address = "https://example.com/a_b/~user/x*y?q=one_two&v=a=b#part_2";
        let saved = save_link(
            &mut connection,
            address,
            "With _marks_ and ~tildes~",
            None,
            now(),
        )
        .unwrap();
        assert_eq!(saved.address, address);
        assert_eq!(
            link(&connection, &saved.id).address.as_deref(),
            Some(address)
        );
        // The title loses its Markdown; the address must never be read from it.
        assert_eq!(link(&connection, &saved.id).words, "With marks and tildes");

        let bare = save_link(
            &mut connection,
            &format!("{address}&again=1"),
            "",
            None,
            now(),
        )
        .unwrap();
        assert_eq!(
            link(&connection, &bare.id).address,
            Some(format!("{address}&again=1"))
        );
    }

    #[test]
    fn a_long_or_non_web_address_is_refused() {
        let mut connection = fresh();
        let long = format!("https://example.com/{}", "a".repeat(limits::LINK));
        let refused = save_link(&mut connection, &long, "", None, now()).unwrap_err();
        assert!(refused.contains("too long"), "{refused}");
        for not_web in [
            "",
            "flat for rent",
            "example.com",
            "ftp://example.com/file",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "mailto:someone@example.com",
            "https://one.example https://two.example",
        ] {
            assert!(
                save_link(&mut connection, not_web, "", None, now()).is_err(),
                "{not_web}"
            );
        }
        assert!(
            links(&connection, &clock()).unwrap().links.is_empty(),
            "nothing was saved"
        );
    }

    #[test]
    fn the_same_link_saved_again_is_one_link_moved_to_the_top() {
        let mut connection = fresh();
        let first = save_link(&mut connection, FLAT, "Flat for rent", None, now()).unwrap();
        save_link(
            &mut connection,
            "https://example.org/other",
            "",
            None,
            now() + Duration::minutes(1),
        )
        .unwrap();
        let newest =
            |connection: &Connection| links(connection, &clock()).unwrap().links[0].id.clone();
        assert_ne!(newest(&connection), first.id);

        // No new words: it keeps the ones it had, and they come back to edit.
        let again = save_link(
            &mut connection,
            FLAT,
            "",
            None,
            now() + Duration::minutes(2),
        )
        .unwrap();
        assert!(!again.created);
        assert_eq!(again.id, first.id);
        assert_eq!(again.words, "Flat for rent");
        assert_eq!(
            links(&connection, &clock()).unwrap().links.len(),
            2,
            "no second copy"
        );
        assert_eq!(newest(&connection), first.id, "moved to the top");

        // The user wrote more in the note; new words change the first line only.
        let revision = revision(&connection, &first.id).unwrap();
        save_note(
            &mut connection,
            &first.id,
            &format!("Flat for rent\n{FLAT}\n\nOwner: Ram, 98xxxxxxxx\n- [ ] ask about parking\n"),
            revision,
            now() + Duration::minutes(3),
        )
        .unwrap();
        let again = save_link(
            &mut connection,
            FLAT,
            "2BHK, Baneshwor",
            None,
            now() + Duration::minutes(4),
        )
        .unwrap();
        assert_eq!(again.words, "2BHK, Baneshwor");
        assert_eq!(
            body(&connection, &first.id),
            format!("2BHK, Baneshwor\n{FLAT}\n\nOwner: Ram, 98xxxxxxxx\n- [ ] ask about parking\n")
        );
        assert_eq!(link(&connection, &first.id).words, "2BHK, Baneshwor");

        // A link saved bare gains words the same way.
        let bare = save_link(
            &mut connection,
            "https://example.org/other",
            "The other one",
            None,
            now(),
        )
        .unwrap();
        assert_eq!(
            body(&connection, &bare.id),
            "The other one\nhttps://example.org/other\n"
        );
    }

    #[test]
    fn editing_a_link_changes_its_address_or_words_and_nothing_else() {
        let mut connection = fresh();
        let saved = save_link(&mut connection, FLAT, "Flat for rent", None, now()).unwrap();
        let other = save_link(
            &mut connection,
            "https://example.org/other",
            "",
            None,
            now(),
        )
        .unwrap();
        let revision = revision(&connection, &saved.id).unwrap();
        save_note(
            &mut connection,
            &saved.id,
            &format!("Flat for rent\n{FLAT}\n\nOwner: Ram\n"),
            revision,
            now(),
        )
        .unwrap();

        let moved = "https://example.com/flats/12?ref=a_b#photos";
        let edited = edit_link(&mut connection, &saved.id, moved, "Flat for rent", now()).unwrap();
        assert_eq!(
            (edited.address.as_str(), edited.words.as_str()),
            (moved, "Flat for rent")
        );
        assert_eq!(
            body(&connection, &saved.id),
            format!("Flat for rent\n{moved}\n\nOwner: Ram\n")
        );
        assert_eq!(link(&connection, &saved.id).address.as_deref(), Some(moved));

        // Words alone; and cleared, the link is bare again.
        edit_link(&mut connection, &saved.id, moved, "2BHK", now()).unwrap();
        assert_eq!(
            body(&connection, &saved.id),
            format!("2BHK\n{moved}\n\nOwner: Ram\n")
        );
        let bare = edit_link(&mut connection, &saved.id, moved, "", now()).unwrap();
        assert_eq!(bare.words, "");
        assert_eq!(
            body(&connection, &saved.id),
            format!("{moved}\n\nOwner: Ram\n")
        );

        // Never a second copy of another link, never something that isn't one.
        let refused = edit_link(
            &mut connection,
            &saved.id,
            "https://example.org/other",
            "",
            now(),
        );
        assert!(refused.unwrap_err().contains("already saved"));
        assert!(edit_link(&mut connection, &saved.id, "not a link", "", now()).is_err());
        let long = format!("https://example.com/{}", "a".repeat(limits::LINK));
        assert!(edit_link(&mut connection, &saved.id, &long, "", now()).is_err());
        assert_eq!(
            link(&connection, &saved.id).address.as_deref(),
            Some(moved),
            "left as it was"
        );
        assert_eq!(
            link(&connection, &other.id).address.as_deref(),
            Some("https://example.org/other")
        );

        // A note is not a link to edit.
        let office = folder(&connection, "Office");
        let note =
            create_note(&mut connection, &office, &format!("Note\n{FLAT}\n"), now()).unwrap();
        assert!(edit_link(&mut connection, &note, "https://example.org/x", "", now()).is_err());
    }

    #[test]
    fn a_trashed_link_can_be_restored_and_saving_it_again_brings_it_back() {
        let mut connection = fresh();
        let saved = save_link(&mut connection, FLAT, "Flat for rent", None, now()).unwrap();
        trash_note(&connection, &saved.id, now()).unwrap();
        assert!(links(&connection, &clock()).unwrap().links.is_empty());
        assert_eq!(trash(&connection, now()).unwrap().len(), 1);

        restore_note(&mut connection, &saved.id, now()).unwrap();
        assert_eq!(link(&connection, &saved.id).address.as_deref(), Some(FLAT));

        trash_note(&connection, &saved.id, now()).unwrap();
        let again = save_link(&mut connection, FLAT, "", None, now()).unwrap();
        assert!(!again.created);
        assert_eq!(again.id, saved.id);
        assert_eq!(again.words, "Flat for rent");
        assert_eq!(links(&connection, &clock()).unwrap().links.len(), 1);
        assert!(
            trash(&connection, now()).unwrap().is_empty(),
            "out of the Trash"
        );
    }

    #[test]
    fn links_stay_out_of_notes_and_tasks_and_search_still_finds_them() {
        let mut connection = fresh();
        let before = list(&connection, &clock()).unwrap();
        let saved = save_link(
            &mut connection,
            FLAT,
            "[] Call the owner of the Baneshwor flat",
            None,
            now(),
        )
        .unwrap();
        let after = list(&connection, &clock()).unwrap();
        assert_eq!(
            after.notes.len(),
            before.notes.len(),
            "not among the notes, so not in All's count"
        );
        assert!(after.notes.iter().all(|note| note.id != saved.id));
        assert!(after.folders.iter().all(|folder| folder.id != LINKS_FOLDER));
        assert_eq!(
            after
                .folders
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>(),
            ["Daily", "Office", "Personal"]
        );
        assert!(
            tasks(&connection, &clock())
                .unwrap()
                .iter()
                .all(|task| task.note_id != saved.id)
        );

        let hits = search(&connection, "baneshwor", None).unwrap();
        let hit = hits
            .iter()
            .find(|hit| hit.id == saved.id)
            .expect("found by its words");
        assert_eq!(hit.link.as_deref(), Some(FLAT));
        let by_site = search(&connection, "example flats", None).unwrap();
        assert!(
            by_site.iter().any(|hit| hit.id == saved.id),
            "found by its address"
        );
        // A note is not a link, even one with an address in it.
        let office = folder(&connection, "Office");
        let note = create_note(
            &mut connection,
            &office,
            &format!("Baneshwor notes\n{FLAT}\n"),
            now(),
        )
        .unwrap();
        let hits = search(&connection, "baneshwor", None).unwrap();
        assert_eq!(hits.iter().find(|hit| hit.id == note).unwrap().link, None);
        // Searching one of Notes' folders leaves links out.
        assert!(
            search(&connection, "baneshwor", Some(&office))
                .unwrap()
                .iter()
                .all(|hit| hit.id != saved.id)
        );
    }

    #[test]
    fn the_links_folder_stays_and_never_takes_a_name_the_user_wants() {
        let mut connection = fresh();
        let stored = |connection: &Connection| -> String {
            connection
                .query_row(
                    "SELECT name FROM note_folders WHERE id = ?1",
                    [LINKS_FOLDER],
                    |row| row.get(0),
                )
                .unwrap()
        };
        assert_eq!(stored(&connection), "Links");
        assert!(rename_folder(&mut connection, LINKS_FOLDER, "Mine", now()).is_err());
        assert!(delete_folder(&connection, LINKS_FOLDER, now()).is_err());
        let saved = save_link(&mut connection, FLAT, "", None, now()).unwrap();

        // Creating a folder called "Links" works: the built-in one steps aside.
        let mine = create_folder(&mut connection, "links", None, now()).unwrap();
        assert_eq!(stored(&connection), "Saved links");
        assert_eq!(folder(&connection, "links"), mine);
        // So does renaming one to the name it moved to.
        let office = folder(&connection, "Office");
        rename_folder(&mut connection, &office, "Saved Links", now()).unwrap();
        assert_eq!(stored(&connection), "Saved links 2");
        // Their own folders still can't share a name with each other.
        assert!(create_folder(&mut connection, "LINKS", None, now()).is_err());
        assert_eq!(
            link(&connection, &saved.id).address.as_deref(),
            Some(FLAT),
            "the link is untouched"
        );
    }

    #[test]
    fn a_folder_the_user_already_called_links_is_left_alone() {
        // As it was before Links existed: their own "Links" folder, with a note.
        let mut connection = Connection::open_in_memory().unwrap();
        crate::db::prepare(&connection).unwrap();
        connection
            .execute_batch(
                "INSERT INTO schema_meta (key, value) VALUES ('notes_seeded', 1);
                 INSERT INTO note_folders (id, name, name_key, role, position, created_at, updated_at)
                 VALUES ('mine', 'Links', 'links', 'user', 1, 'c', 'u');",
            )
            .unwrap();
        let note = create_note(
            &mut connection,
            "mine",
            "Useful sites\nhttps://example.com\n",
            now(),
        )
        .unwrap();

        ensure_ready(&mut connection, Language::En, now()).unwrap();
        let listed = list(&connection, &clock()).unwrap();
        assert!(
            listed
                .folders
                .iter()
                .any(|f| f.id == "mine" && f.name == "Links" && f.count == 1)
        );
        assert!(
            listed.notes.iter().any(|n| n.id == note),
            "their note is still in All"
        );
        assert!(
            links(&connection, &clock()).unwrap().links.is_empty(),
            "and is not a saved link"
        );

        let saved = save_link(&mut connection, FLAT, "", None, now()).unwrap();
        assert_eq!(saved.folder_id, LINKS_FOLDER);
        assert_eq!(
            list(&connection, &clock()).unwrap().notes.len(),
            listed.notes.len()
        );
    }

    #[test]
    fn a_restored_backup_gets_the_links_folder_and_keeps_its_links() {
        let dir = std::env::temp_dir().join(format!("sajilo-links-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();

        // A backup from before Links: no Links folder in it.
        let mut old = fresh();
        let office = folder(&old, "Office");
        let note = create_note(&mut old, &office, "Kept note", now()).unwrap();
        old.execute("DELETE FROM note_folders WHERE id = ?1", [LINKS_FOLDER])
            .unwrap();
        let old_file = dir.join("old.db");
        old.execute("VACUUM INTO ?1", [old_file.to_str().unwrap()])
            .unwrap();

        let mut restored = Connection::open(&old_file).unwrap();
        crate::db::prepare(&restored).unwrap();
        ensure_ready(&mut restored, Language::En, now()).unwrap();
        assert!(
            list(&restored, &clock())
                .unwrap()
                .notes
                .iter()
                .any(|n| n.id == note)
        );
        let saved = save_link(&mut restored, FLAT, "", None, now()).unwrap();
        assert_eq!(link(&restored, &saved.id).address.as_deref(), Some(FLAT));

        // A backup with links in it: they are still there, once each.
        let new_file = dir.join("new.db");
        restored
            .execute("VACUUM INTO ?1", [new_file.to_str().unwrap()])
            .unwrap();
        let mut again = Connection::open(&new_file).unwrap();
        crate::db::prepare(&again).unwrap();
        ensure_ready(&mut again, Language::En, now()).unwrap();
        ensure_ready(&mut again, Language::En, now()).unwrap();
        let listed = links(&again, &clock()).unwrap();
        assert_eq!(listed.links.len(), 1);
        assert_eq!(listed.links[0].address.as_deref(), Some(FLAT));
        let folders: i64 = again
            .query_row(
                "SELECT COUNT(*) FROM note_folders WHERE id = ?1",
                [LINKS_FOLDER],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(folders, 1);
        drop((restored, again));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn folders_inside_links_hold_links_and_nothing_else_nests() {
        let mut connection = fresh();
        let papers = create_folder(
            &mut connection,
            "Research papers",
            Some(LINKS_FOLDER),
            now(),
        )
        .unwrap();
        // Its own names: "Office" inside Links doesn't clash with Notes' Office.
        let office = create_folder(&mut connection, "Office", Some(LINKS_FOLDER), now()).unwrap();
        assert!(
            create_folder(
                &mut connection,
                "research PAPERS",
                Some(LINKS_FOLDER),
                now()
            )
            .is_err()
        );
        assert!(
            create_folder(&mut connection, "Deeper", Some(&papers), now()).is_err(),
            "one level only"
        );
        let notes_office = folder(&connection, "Office");
        assert!(create_folder(&mut connection, "In Office", Some(&notes_office), now()).is_err());

        let listed = links(&connection, &clock()).unwrap();
        assert_eq!(listed.folder_id, LINKS_FOLDER);
        assert_eq!(
            listed
                .folders
                .iter()
                .map(|f| f.name.as_str())
                .collect::<Vec<_>>(),
            ["Research papers", "Office"]
        );
        assert!(
            list(&connection, &clock())
                .unwrap()
                .folders
                .iter()
                .all(|f| f.id != papers && f.id != office)
        );

        let paper = "https://example.edu/paper.pdf";
        let saved = save_link(
            &mut connection,
            paper,
            "Monsoon study",
            Some(&papers),
            now(),
        )
        .unwrap();
        assert_eq!(saved.folder_id, papers);
        assert_eq!(links(&connection, &clock()).unwrap().folders[0].count, 1);
        // Saved again with no folder picked, it stays where it is.
        let again = save_link(&mut connection, paper, "", None, now()).unwrap();
        assert_eq!(
            (again.id.as_str(), again.folder_id.as_str()),
            (saved.id.as_str(), papers.as_str())
        );
        // Picking another moves it; still one link.
        let moved = save_link(&mut connection, paper, "", Some(&office), now()).unwrap();
        assert_eq!(moved.folder_id, office);
        assert_eq!(links(&connection, &clock()).unwrap().links.len(), 1);
        move_note(&mut connection, &saved.id, &papers).unwrap();
        // A folder of Notes' is not somewhere a link can be saved.
        assert!(
            save_link(
                &mut connection,
                "https://example.org/x",
                "",
                Some(&notes_office),
                now()
            )
            .is_err()
        );

        assert!(
            delete_folder(&connection, &papers, now()).is_err(),
            "holds a link"
        );
        // Search within Links reaches into its folders.
        assert!(
            search(&connection, "monsoon", Some(LINKS_FOLDER))
                .unwrap()
                .iter()
                .any(|hit| hit.id == saved.id)
        );

        // Its folder deleted while it was in the Trash, a link comes back to Links.
        trash_note(&connection, &saved.id, now()).unwrap();
        delete_folder(&connection, &papers, now()).unwrap();
        restore_note(&mut connection, &saved.id, now()).unwrap();
        assert_eq!(link(&connection, &saved.id).folder_id, LINKS_FOLDER);
        // And so does one saved again from there.
        let papers = create_folder(&mut connection, "Papers", Some(LINKS_FOLDER), now()).unwrap();
        move_note(&mut connection, &saved.id, &papers).unwrap();
        trash_note(&connection, &saved.id, now()).unwrap();
        delete_folder(&connection, &papers, now()).unwrap();
        let back = save_link(&mut connection, paper, "", None, now()).unwrap();
        assert_eq!(
            (back.id.as_str(), back.folder_id.as_str()),
            (saved.id.as_str(), LINKS_FOLDER)
        );
    }

    #[test]
    fn an_export_puts_folders_inside_links_inside_its_directory() {
        let mut connection = fresh();
        let papers = create_folder(
            &mut connection,
            "Research papers",
            Some(LINKS_FOLDER),
            now(),
        )
        .unwrap();
        save_link(
            &mut connection,
            "https://example.edu/paper.pdf",
            "Monsoon study",
            Some(&papers),
            now(),
        )
        .unwrap();
        save_link(&mut connection, FLAT, "Flat for rent", None, now()).unwrap();
        let dir = std::env::temp_dir().join(format!("sajilo-export-{}", new_id()));
        export_all(&connection, &dir).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("Links/Flat for rent.md")).unwrap(),
            format!("Flat for rent\n{FLAT}\n")
        );
        assert!(dir.join("Links/Research papers/Monsoon study.md").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
