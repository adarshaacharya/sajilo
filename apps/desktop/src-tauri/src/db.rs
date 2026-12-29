//! Local SQLite storage for user-owned Sajilo data.
//!
//! The web layer never opens the database directly. Commands own all reads and
//! writes so settings, plans, notifications, and future personal features use
//! one transaction boundary and one schema.

use std::fs;
use std::path::PathBuf;

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;
use tauri::{AppHandle, Manager, Wry};

const DATABASE_FILE: &str = "sajilo.db";
pub const SCHEMA_VERSION: i64 = 10;

pub type Result<T> = std::result::Result<T, String>;

fn database_path(app: &AppHandle<Wry>) -> Result<PathBuf> {
    let directory = app
        .path()
        .app_data_dir()
        .map_err(|error| error.to_string())?;
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    Ok(directory.join(DATABASE_FILE))
}

/// The schema version of data a newer Sajilo wrote, if the database on disk
/// is ahead of this build. Read without migrating anything, so an older app
/// opened by mistake leaves the data exactly as it found it.
pub fn written_by_newer(app: &AppHandle<Wry>) -> Option<i64> {
    let path = database_path(app).ok()?;
    if !path.exists() {
        return None;
    }
    let connection =
        Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    schema_version(&connection)
        .ok()
        .filter(|version| *version > SCHEMA_VERSION)
}

pub fn open(app: &AppHandle<Wry>) -> Result<Connection> {
    let connection = Connection::open(database_path(app)?).map_err(|error| error.to_string())?;
    prepare(&connection)?;
    Ok(connection)
}

/// Foreign keys on and the schema current: what every connection needs, a
/// test's in-memory one included.
pub(crate) fn prepare(connection: &Connection) -> Result<()> {
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(|error| error.to_string())?;
    migrate(connection)
}

/// Tables that have not changed shape since they were introduced.
const BASE_TABLES: &str = "
            CREATE TABLE IF NOT EXISTS schema_meta (
                key TEXT PRIMARY KEY NOT NULL,
                value INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY NOT NULL,
                value TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS day_plans (
                id TEXT PRIMARY KEY NOT NULL,
                year INTEGER NOT NULL,
                month INTEGER NOT NULL,
                day INTEGER NOT NULL,
                title TEXT NOT NULL,
                time_hour INTEGER,
                time_minute INTEGER,
                reminder INTEGER,
                note TEXT NOT NULL,
                recurrence TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS day_plans_date_idx
                ON day_plans (year, month, day);
            CREATE TABLE IF NOT EXISTS typing_picks (
                id INTEGER PRIMARY KEY NOT NULL,
                typed TEXT NOT NULL UNIQUE,
                spelling TEXT NOT NULL
            );
";

/// Keeper, in its current shape. Created on a fresh database, and recreated
/// wholesale by `upgrade` — see there.
const KEEPER_TABLES: &str = "
            CREATE TABLE IF NOT EXISTS keeper_people (
                id TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                relationship TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS keeper_items (
                id TEXT PRIMARY KEY NOT NULL,
                person_id TEXT REFERENCES keeper_people(id) ON DELETE SET NULL,
                title TEXT NOT NULL,
                category TEXT NOT NULL,
                status TEXT NOT NULL,
                due_calendar TEXT,
                due_ad TEXT,
                due_bs_year INTEGER,
                due_bs_month INTEGER,
                due_bs_day INTEGER,
                recurrence TEXT NOT NULL,
                remind_days TEXT NOT NULL,
                note TEXT NOT NULL,
                official_url TEXT NOT NULL,
                office_location TEXT NOT NULL,
                fee TEXT NOT NULL,
                application_status TEXT NOT NULL,
                checklist TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                completed_at TEXT,
                template TEXT,
                repeat_day INTEGER
            );
            CREATE INDEX IF NOT EXISTS keeper_items_due_idx
                ON keeper_items (due_ad, status);
            CREATE INDEX IF NOT EXISTS keeper_items_person_idx
                ON keeper_items (person_id);
            CREATE TABLE IF NOT EXISTS keeper_records (
                id TEXT PRIMARY KEY NOT NULL,
                document_type TEXT NOT NULL,
                number TEXT NOT NULL,
                issued_calendar TEXT,
                issued_ad TEXT,
                issued_bs_year INTEGER,
                issued_bs_month INTEGER,
                issued_bs_day INTEGER,
                expiry_calendar TEXT,
                expiry_ad TEXT,
                expiry_bs_year INTEGER,
                expiry_bs_month INTEGER,
                expiry_bs_day INTEGER,
                office TEXT NOT NULL,
                note TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                details TEXT NOT NULL DEFAULT '{}',
                person_id TEXT REFERENCES keeper_people(id) ON DELETE SET NULL,
                recurrence TEXT NOT NULL DEFAULT 'none',
                remind_days TEXT NOT NULL DEFAULT '[]',
                links TEXT NOT NULL DEFAULT '[]',
                custom_fields TEXT NOT NULL DEFAULT '[]',
                repeat_day INTEGER
            );
            CREATE TABLE IF NOT EXISTS keeper_attachments (
                id TEXT PRIMARY KEY NOT NULL,
                owner_kind TEXT NOT NULL,
                owner_id TEXT NOT NULL,
                position INTEGER NOT NULL,
                width INTEGER NOT NULL,
                height INTEGER NOT NULL,
                image BLOB NOT NULL,
                thumbnail BLOB NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS keeper_attachments_owner_idx
                ON keeper_attachments (owner_kind, owner_id);
            CREATE TABLE IF NOT EXISTS note_images (
                id TEXT PRIMARY KEY NOT NULL,
                width INTEGER NOT NULL,
                height INTEGER NOT NULL,
                image BLOB NOT NULL,
                created_at TEXT NOT NULL
            );
";

/// Personal NEPSE activity. Integer paisa avoids cumulative rounding drift;
/// derived WACC and P/L are rebuilt from these rows whenever they are read.
const STOCK_PORTFOLIO_TABLES: &str = "
            CREATE TABLE IF NOT EXISTS stock_transactions (
                id TEXT PRIMARY KEY NOT NULL,
                symbol TEXT NOT NULL,
                kind TEXT NOT NULL CHECK (kind IN ('purchase', 'sale')),
                trade_date TEXT NOT NULL,
                quantity INTEGER NOT NULL CHECK (quantity > 0),
                price_paisa INTEGER NOT NULL CHECK (price_paisa >= 0),
                fees_paisa INTEGER NOT NULL CHECK (fees_paisa >= 0),
                tax_paisa INTEGER NOT NULL CHECK (tax_paisa >= 0),
                fees_estimated INTEGER NOT NULL,
                tax_estimated INTEGER NOT NULL,
                source TEXT,
                note TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS stock_transactions_symbol_date_idx
                ON stock_transactions (symbol, trade_date, created_at);
";

/// Notes (schema 10). Built to last: every note and folder has a permanent
/// id, so renaming or moving never breaks a link or a pin; what the list and
/// search need (title, preview, counts, tags, links) is kept beside the body
/// and rewritten on each save from the body, which stays the one source of
/// truth and is plain Markdown, so an export to `.md` files needs nothing
/// new. Soft deletes (`deleted_at`) are the Trash. Times are RFC 3339 UTC.
///
/// - `note_folders.parent_id` allows nested folders later; the UI is flat for
///   now. Names are unique among siblings by `name_key` (NFC, lower case), so
///   `Office` and `office`, or one Devanagari name typed two ways, can't both
///   exist. `role` marks the folders the app itself relies on (`daily`), one
///   of each at most.
/// - `notes.revision` goes up on every save; a save that names an older
///   revision is refused rather than overwriting newer text.
/// - `notes.daily_bs` (`2083-06-14`) makes a day's note findable and unique.
/// - Tags and links are rows, so "every note tagged #office" and "what links
///   here" are indexed lookups, not scans of every body.
/// - `note_search` is full-text search. Its tokenizer keeps Devanagari
///   vowel signs and viramas inside words (`unicode61` alone splits `आजको`
///   into fragments), and it holds its own copy of the text, kept in step
///   in the same transaction as each save.
/// - `note_revisions` is version history; `note_attachments` is for pictures.
const NOTES_TABLES: &str = "
            CREATE TABLE IF NOT EXISTS note_folders (
                id TEXT PRIMARY KEY NOT NULL,
                parent_id TEXT REFERENCES note_folders(id) ON DELETE RESTRICT,
                name TEXT NOT NULL CHECK (length(trim(name)) > 0),
                name_key TEXT NOT NULL,
                role TEXT NOT NULL DEFAULT 'user' CHECK (role IN ('user', 'daily')),
                position INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                deleted_at TEXT
            );
            CREATE UNIQUE INDEX IF NOT EXISTS note_folders_name_idx
                ON note_folders (COALESCE(parent_id, ''), name_key) WHERE deleted_at IS NULL;
            CREATE UNIQUE INDEX IF NOT EXISTS note_folders_role_idx
                ON note_folders (role) WHERE role <> 'user' AND deleted_at IS NULL;

            CREATE TABLE IF NOT EXISTS notes (
                id TEXT PRIMARY KEY NOT NULL,
                folder_id TEXT NOT NULL REFERENCES note_folders(id) ON DELETE RESTRICT,
                body TEXT NOT NULL,
                title TEXT NOT NULL,
                title_key TEXT NOT NULL,
                preview TEXT NOT NULL,
                word_count INTEGER NOT NULL DEFAULT 0,
                open_tasks INTEGER NOT NULL DEFAULT 0,
                done_tasks INTEGER NOT NULL DEFAULT 0,
                daily_bs TEXT UNIQUE,
                pinned_at TEXT,
                pin_position INTEGER,
                cursor INTEGER,
                opened_at TEXT,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                deleted_at TEXT,
                revision INTEGER NOT NULL DEFAULT 1
            );
            CREATE INDEX IF NOT EXISTS notes_folder_idx
                ON notes (folder_id, deleted_at, updated_at);
            CREATE INDEX IF NOT EXISTS notes_title_idx ON notes (title_key);
            CREATE INDEX IF NOT EXISTS notes_deleted_idx ON notes (deleted_at);

            CREATE TABLE IF NOT EXISTS note_tags (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                name_key TEXT NOT NULL UNIQUE,
                created_at TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS note_tag_links (
                note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
                tag_id INTEGER NOT NULL REFERENCES note_tags(id) ON DELETE CASCADE,
                PRIMARY KEY (note_id, tag_id)
            ) WITHOUT ROWID;
            CREATE INDEX IF NOT EXISTS note_tag_links_tag_idx ON note_tag_links (tag_id);

            CREATE TABLE IF NOT EXISTS note_links (
                from_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
                target TEXT NOT NULL,
                target_key TEXT NOT NULL,
                PRIMARY KEY (from_id, target_key)
            ) WITHOUT ROWID;
            CREATE INDEX IF NOT EXISTS note_links_target_idx ON note_links (target_key);

            CREATE TABLE IF NOT EXISTS note_revisions (
                id INTEGER PRIMARY KEY,
                note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
                body TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS note_revisions_note_idx
                ON note_revisions (note_id, created_at);

            CREATE TABLE IF NOT EXISTS note_attachments (
                id TEXT PRIMARY KEY NOT NULL,
                note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                mime TEXT NOT NULL,
                bytes INTEGER NOT NULL,
                data BLOB NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS note_attachments_note_idx ON note_attachments (note_id);

            CREATE TABLE IF NOT EXISTS note_reminders (
                id TEXT PRIMARY KEY NOT NULL,
                note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
                line TEXT,
                fire_at TEXT NOT NULL,
                created_at TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS note_reminders_note_idx ON note_reminders (note_id, fire_at);

            CREATE VIRTUAL TABLE IF NOT EXISTS note_search USING fts5(
                note_id UNINDEXED,
                title,
                body,
                tags,
                tokenize = \"unicode61 categories 'L* N* Co M*' remove_diacritics 0\",
                prefix = '2 3'
            );
";

fn migrate(connection: &Connection) -> Result<()> {
    connection
        .execute_batch(&format!(
            "{BASE_TABLES}{KEEPER_TABLES}{STOCK_PORTFOLIO_TABLES}{NOTES_TABLES}
            INSERT INTO schema_meta (key, value)
                VALUES ('schema_version', 1)
                ON CONFLICT(key) DO NOTHING;"
        ))
        .map_err(|error| error.to_string())?;

    let version = schema_version(connection)?;
    if version > SCHEMA_VERSION {
        return Err(format!(
            "Sajilo data was created by a newer database version ({version})."
        ));
    }
    if version < SCHEMA_VERSION {
        upgrade(connection, version)?;
    }
    ensure_repeat_day(connection)?;
    ensure_plan_done(connection)?;
    ensure_pin_position(connection)
}

/// Where a pinned note sits in the Pinned group, set by dragging it there;
/// null until it's placed. The same safe way as `done_dates`: a nullable
/// column added when missing, so every existing note reads as unplaced and
/// keeps the order it had.
fn ensure_pin_position(connection: &Connection) -> Result<()> {
    if !has_column(connection, "notes", "pin_position")? {
        connection
            .execute_batch("ALTER TABLE notes ADD COLUMN pin_position INTEGER;")
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// The days each day plan was ticked off, as a JSON list of BS dates. Added
/// the same safe way as `repeat_day`: a missing column with a default, so
/// every existing plan reads as not done.
fn ensure_plan_done(connection: &Connection) -> Result<()> {
    if !has_column(connection, "day_plans", "done_dates")? {
        connection
            .execute_batch(
                "ALTER TABLE day_plans ADD COLUMN done_dates TEXT NOT NULL DEFAULT '[]';",
            )
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// The day a repeating Keeper date was set for, so a bill on the 30th that
/// lands on a 29-day month goes back to the 30th after it.
///
/// Checked on every open rather than as a version step: development builds
/// marked some databases version 9 before this column existed, and a version
/// check alone would leave those without it. Adding a missing nullable column
/// is safe to repeat, and the check is one PRAGMA per table.
fn ensure_repeat_day(connection: &Connection) -> Result<()> {
    for table in ["keeper_items", "keeper_records"] {
        if !has_column(connection, table, "repeat_day")? {
            connection
                .execute_batch(&format!(
                    "ALTER TABLE {table} ADD COLUMN repeat_day INTEGER;"
                ))
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

/// Brings a database from `from` up to `SCHEMA_VERSION`, one step per version.
///
/// Every step after 7 must carry existing rows forward: `ALTER TABLE … ADD
/// COLUMN` with a default, or create the new table, copy rows across, then
/// drop the old one — never a bare `DROP TABLE`. An app update is not
/// supposed to cost anyone their Keeper documents, photos or day plans, and
/// people skip releases, so a step also runs for someone jumping several
/// versions at once. Add a test beside the existing ones that opens a
/// database at the old version with rows in it and checks those rows survive.
fn upgrade(connection: &Connection, from: i64) -> Result<()> {
    // The one exception, and it stays the only one. Keeper was reshaped
    // before anyone kept anything in it (optional due
    // dates, document owners and cycles, custom fields, reminder templates),
    // so its two changed tables are rebuilt rather than migrated column by
    // column. Family profiles kept their shape and are left alone.
    if from < 7 {
        connection
            .execute_batch(&format!(
                "BEGIN;
                DROP TABLE IF EXISTS keeper_items;
                DROP TABLE IF EXISTS keeper_records;
                DROP TABLE IF EXISTS keeper_attachments;
                {KEEPER_TABLES}
                COMMIT;"
            ))
            .map_err(|error| error.to_string())?;
    }
    if from < 8 {
        connection
            .execute_batch(STOCK_PORTFOLIO_TABLES)
            .map_err(|error| error.to_string())?;
    }
    // 10: Notes. New tables only; nothing existing changes.
    if from < 10 {
        connection
            .execute_batch(NOTES_TABLES)
            .map_err(|error| error.to_string())?;
    }
    bump_schema_version(connection, SCHEMA_VERSION)
}

fn has_column(connection: &Connection, table: &str, column: &str) -> Result<bool> {
    let mut statement = connection
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|error| error.to_string())?;
    let names = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|error| error.to_string())?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| error.to_string())?;
    Ok(names.iter().any(|name| name == column))
}

fn schema_version(connection: &Connection) -> Result<i64> {
    connection
        .query_row(
            "SELECT value FROM schema_meta WHERE key = 'schema_version'",
            [],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())
}

/// Tables are created with `IF NOT EXISTS`; any reshaping lives in the
/// versioned `migrate_*` steps above, so this only records the new number.
fn bump_schema_version(connection: &Connection, version: i64) -> Result<()> {
    connection
        .execute(
            "UPDATE schema_meta SET value = ?1 WHERE key = 'schema_version'",
            params![version],
        )
        .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn get_json(app: &AppHandle<Wry>, key: &str) -> Result<Option<Value>> {
    let connection = open(app)?;
    let raw: Option<String> = connection
        .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()
        .map_err(|error| error.to_string())?;
    raw.map(|value| serde_json::from_str(&value).map_err(|error| error.to_string()))
        .transpose()
}

pub fn set_json(app: &AppHandle<Wry>, key: &str, value: &Value) -> Result<()> {
    let connection = open(app)?;
    let encoded = serde_json::to_string(value).map_err(|error| error.to_string())?;
    connection
        .execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, encoded],
        )
        .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn delete_json(app: &AppHandle<Wry>, key: &str) -> Result<()> {
    let connection = open(app)?;
    connection
        .execute("DELETE FROM settings WHERE key = ?1", [key])
        .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn database_file(app: &AppHandle<Wry>) -> Result<PathBuf> {
    database_path(app)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn columns(connection: &Connection, table: &str) -> Vec<String> {
        let mut statement = connection
            .prepare(&format!("PRAGMA table_info({table})"))
            .unwrap();
        statement
            .query_map([], |row| row.get::<_, String>(1))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap()
    }

    #[test]
    fn an_old_keeper_is_rebuilt_in_the_current_shape() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE schema_meta (key TEXT PRIMARY KEY NOT NULL, value INTEGER NOT NULL);
                INSERT INTO schema_meta VALUES ('schema_version', 3);
                CREATE TABLE keeper_people (
                    id TEXT PRIMARY KEY NOT NULL, name TEXT NOT NULL,
                    relationship TEXT NOT NULL, created_at TEXT NOT NULL
                );
                INSERT INTO keeper_people VALUES ('p', 'Aama', 'mother', 'c');
                CREATE TABLE keeper_items (
                    id TEXT PRIMARY KEY NOT NULL, title TEXT NOT NULL,
                    due_ad TEXT NOT NULL, status TEXT NOT NULL, person_id TEXT
                );
                CREATE TABLE keeper_records (
                    id TEXT PRIMARY KEY NOT NULL, document_type TEXT NOT NULL
                );",
            )
            .unwrap();

        migrate(&connection).unwrap();
        // Idempotent: a second open neither fails nor rebuilds again.
        migrate(&connection).unwrap();

        assert!(columns(&connection, "keeper_items").contains(&"template".to_owned()));
        assert!(columns(&connection, "keeper_records").contains(&"custom_fields".to_owned()));
        let people: i64 = connection
            .query_row("SELECT COUNT(*) FROM keeper_people", [], |row| row.get(0))
            .unwrap();
        assert_eq!(people, 1, "family profiles are kept");
        assert_eq!(schema_version(&connection).unwrap(), SCHEMA_VERSION);
    }

    #[test]
    fn a_fresh_database_opens_at_the_current_version() {
        let connection = Connection::open_in_memory().unwrap();
        migrate(&connection).unwrap();
        assert_eq!(schema_version(&connection).unwrap(), SCHEMA_VERSION);
        assert!(columns(&connection, "keeper_items").contains(&"template".to_owned()));
        assert!(columns(&connection, "stock_transactions").contains(&"price_paisa".to_owned()));
    }

    #[test]
    fn version_seven_gains_portfolio_storage_without_touching_existing_data() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE schema_meta (key TEXT PRIMARY KEY NOT NULL, value INTEGER NOT NULL);
                INSERT INTO schema_meta VALUES ('schema_version', 7);
                CREATE TABLE keeper_people (
                    id TEXT PRIMARY KEY NOT NULL, name TEXT NOT NULL,
                    relationship TEXT NOT NULL, created_at TEXT NOT NULL
                );
                INSERT INTO keeper_people VALUES ('p', 'Aama', 'mother', 'c');",
            )
            .unwrap();
        migrate(&connection).unwrap();
        let people: i64 = connection
            .query_row("SELECT COUNT(*) FROM keeper_people", [], |row| row.get(0))
            .unwrap();
        assert_eq!(people, 1);
        assert!(columns(&connection, "stock_transactions").contains(&"symbol".to_owned()));
    }

    /// A database already stamped version 9 before `repeat_day` existed still
    /// gets the column, instead of failing every Keeper query.
    #[test]
    fn a_version_nine_database_missing_repeat_day_gains_it() {
        let connection = Connection::open_in_memory().unwrap();
        let old_shape = KEEPER_TABLES.replace(",\n                repeat_day INTEGER", "");
        connection
            .execute_batch(&format!(
                "CREATE TABLE schema_meta (key TEXT PRIMARY KEY NOT NULL, value INTEGER NOT NULL);
                INSERT INTO schema_meta VALUES ('schema_version', 9);
                {old_shape}"
            ))
            .unwrap();

        migrate(&connection).unwrap();

        assert!(columns(&connection, "keeper_items").contains(&"repeat_day".to_owned()));
        assert!(columns(&connection, "keeper_records").contains(&"repeat_day".to_owned()));
    }

    #[test]
    fn version_eight_keeps_keeper_rows_and_gains_repeat_day() {
        let connection = Connection::open_in_memory().unwrap();
        // A version-8 Keeper: today's shape without `repeat_day`.
        let old_shape = KEEPER_TABLES.replace(",\n                repeat_day INTEGER", "");
        assert!(!old_shape.contains("repeat_day"));
        connection
            .execute_batch(&format!(
                "CREATE TABLE schema_meta (key TEXT PRIMARY KEY NOT NULL, value INTEGER NOT NULL);
                INSERT INTO schema_meta VALUES ('schema_version', 8);
                {old_shape}
                INSERT INTO keeper_items (id, title, category, status, recurrence, remind_days,
                    note, official_url, office_location, fee, application_status, checklist,
                    created_at, updated_at)
                VALUES ('i', 'Rent', 'home', 'active', 'monthly', '[]', '', '', '', '', '', '[]',
                    'c', 'u');"
            ))
            .unwrap();

        migrate(&connection).unwrap();
        migrate(&connection).unwrap();

        assert!(columns(&connection, "keeper_items").contains(&"repeat_day".to_owned()));
        assert!(columns(&connection, "keeper_records").contains(&"repeat_day".to_owned()));
        let title: String = connection
            .query_row("SELECT title FROM keeper_items WHERE id = 'i'", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(title, "Rent", "existing reminders survive");
        assert_eq!(schema_version(&connection).unwrap(), SCHEMA_VERSION);
    }

    /// Notes made before the Pinned group could be arranged keep every row
    /// and gain an empty `pin_position`.
    #[test]
    fn notes_from_before_pin_order_keep_their_rows_and_gain_it() {
        let connection = Connection::open_in_memory().unwrap();
        let old_shape = NOTES_TABLES.replace("\n                pin_position INTEGER,", "");
        assert!(!old_shape.contains("pin_position"));
        connection
            .execute_batch(&format!(
                "CREATE TABLE schema_meta (key TEXT PRIMARY KEY NOT NULL, value INTEGER NOT NULL);
                INSERT INTO schema_meta VALUES ('schema_version', {SCHEMA_VERSION});
                {old_shape}
                INSERT INTO note_folders (id, name, name_key, role, position, created_at, updated_at)
                VALUES ('f', 'Office', 'office', 'user', 0, 'c', 'u');
                INSERT INTO notes (id, folder_id, body, title, title_key, preview, pinned_at,
                    created_at, updated_at)
                VALUES ('n', 'f', 'Rent\nDue Friday', 'Rent', 'rent', 'Due Friday', 'p', 'c', 'u');"
            ))
            .unwrap();

        migrate(&connection).unwrap();
        migrate(&connection).unwrap();

        assert!(columns(&connection, "notes").contains(&"pin_position".to_owned()));
        let (title, position): (String, Option<i64>) = connection
            .query_row(
                "SELECT title, pin_position FROM notes WHERE id = 'n'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(title, "Rent", "existing notes survive");
        assert_eq!(position, None, "unplaced until dragged");
    }
}
