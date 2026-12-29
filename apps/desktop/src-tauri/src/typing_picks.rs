//! The Nepali spellings the user chose over the engine's own, remembered so
//! the same word comes out right next time. Kept on this computer only.

use std::collections::HashMap;

use rusqlite::{Connection, params};
use sajilo_core::limits;
use sajilo_core::tools::typing;

type Result<T> = std::result::Result<T, String>;

/// How many are kept; past this the earliest choice goes.
const MOST: i64 = 500;

/// Every remembered choice: the typed word in small letters → its spelling.
pub fn all(connection: &Connection) -> Result<HashMap<String, String>> {
    let mut statement = connection
        .prepare("SELECT typed, spelling FROM typing_picks")
        .map_err(|error| error.to_string())?;
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .and_then(Iterator::collect)
        .map_err(|error| error.to_string())
}

/// Remembers that `typed` means `spelling`. Choosing what the engine gives
/// anyway forgets the word instead, so going back to it leaves nothing behind.
/// A word whose reading depends on its sentence is not remembered.
pub fn remember(
    connection: &Connection,
    typed: &str,
    spelling: &str,
    keep_english: bool,
) -> Result<()> {
    if typed.chars().count() > limits::NAME || !typing::can_learn(typed) {
        return Ok(());
    }
    if !typing::choices(typed, keep_english)
        .iter()
        .any(|choice| choice == spelling)
    {
        return Err("Not a spelling of this word.".to_owned());
    }
    let small = typed.to_ascii_lowercase();
    if typing::suggestions(typed, keep_english)
        .first()
        .map(String::as_str)
        == Some(spelling)
    {
        return connection
            .execute("DELETE FROM typing_picks WHERE typed = ?1", [small])
            .map(drop)
            .map_err(|error| error.to_string());
    }
    connection
        .execute(
            "INSERT OR REPLACE INTO typing_picks (id, typed, spelling)
                VALUES ((SELECT COALESCE(MAX(id), 0) + 1 FROM typing_picks), ?1, ?2)",
            params![small, spelling],
        )
        .and_then(|_| {
            connection.execute(
                "DELETE FROM typing_picks WHERE id NOT IN
                    (SELECT id FROM typing_picks ORDER BY id DESC LIMIT ?1)",
                [MOST],
            )
        })
        .map(drop)
        .map_err(|error| error.to_string())
}

pub fn count(connection: &Connection) -> Result<u32> {
    connection
        .query_row("SELECT COUNT(*) FROM typing_picks", [], |row| row.get(0))
        .map_err(|error| error.to_string())
}

pub fn forget_all(connection: &Connection) -> Result<()> {
    connection
        .execute("DELETE FROM typing_picks", [])
        .map(drop)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        crate::db::prepare(&connection).unwrap();
        connection
    }

    #[test]
    fn a_choice_is_remembered_and_replaced() {
        let db = database();
        remember(&db, "Bata", "वटा", true).unwrap();
        assert_eq!(
            all(&db).unwrap().get("bata").map(String::as_str),
            Some("वटा")
        );
        remember(&db, "bata", "bata", true).unwrap();
        assert_eq!(
            all(&db).unwrap().get("bata").map(String::as_str),
            Some("bata")
        );
        assert_eq!(count(&db).unwrap(), 1);
    }

    #[test]
    fn going_back_to_the_usual_spelling_forgets_the_word() {
        let db = database();
        remember(&db, "bata", "वटा", true).unwrap();
        remember(&db, "bata", "बाट", true).unwrap();
        assert_eq!(count(&db).unwrap(), 0);
    }

    #[test]
    fn words_their_sentence_decides_are_not_remembered() {
        let db = database();
        remember(&db, "pani", "पानी", true).unwrap();
        assert_eq!(count(&db).unwrap(), 0);
    }

    #[test]
    fn only_a_spelling_of_the_word_is_kept() {
        let db = database();
        assert!(remember(&db, "ghar", "नेपाल", true).is_err());
        assert_eq!(count(&db).unwrap(), 0);
    }

    #[test]
    fn the_oldest_goes_past_the_limit_and_all_can_be_forgotten() {
        let db = database();
        for n in 0..MOST {
            db.execute(
                "INSERT INTO typing_picks (id, typed, spelling) VALUES (?1, ?2, 'x')",
                params![n + 1, format!("word{n}")],
            )
            .unwrap();
        }
        remember(&db, "bata", "वटा", true).unwrap();
        let kept = all(&db).unwrap();
        assert_eq!(count(&db).unwrap(), 500);
        assert!(kept.contains_key("bata") && !kept.contains_key("word0"));
        forget_all(&db).unwrap();
        assert_eq!(count(&db).unwrap(), 0);
    }
}
