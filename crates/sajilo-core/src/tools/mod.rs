pub mod interest;
pub mod land;
pub mod nepali;
pub mod preeti;
pub mod typing;
pub mod units;
pub mod vat;

use serde::{Deserialize, Serialize};

/// Which way the Nepali typing tool turns text between Preeti and Unicode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PreetiMode {
    /// Text typed in the Preeti font → Unicode.
    PreetiToUnicode,
    /// Unicode → keys to paste into a Preeti document.
    UnicodeToPreeti,
}

pub fn convert_preeti(text: &str, mode: PreetiMode) -> String {
    match mode {
        PreetiMode::PreetiToUnicode => preeti::to_unicode(text),
        PreetiMode::UnicodeToPreeti => preeti::from_unicode(text),
    }
}

/// The typing tool's whole reading of romanized `text`. It is read as
/// finished, so the last word turns too, and a full stop after Nepali is the
/// Nepali one (।), as phone keyboards type it. A decimal point stays a point.
pub fn read_romanized(text: &str, keep_english: bool, picks: &typing::Picks) -> Vec<typing::Piece> {
    let reading = typing::Reading {
        keep_english,
        finished: true,
    };
    let mut pieces = typing::pieces(text, "", reading, picks);
    let mut previous = None;
    for piece in &mut pieces {
        if piece.word.is_none() {
            piece.text = purna_biram(&piece.text, previous);
        }
        previous = piece.text.chars().next_back().or(previous);
    }
    pieces
}

/// `.` straight after a Devanagari letter or sign, as `।`. `previous` is the
/// character ahead of `text`.
fn purna_biram(text: &str, mut previous: Option<char>) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let after_nepali = previous.is_some_and(|p: char| ('\u{0900}'..='\u{0963}').contains(&p));
        out.push(if c == '.' && after_nepali { '।' } else { c });
        previous = Some(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn romanized_sentences_end_on_a_purna_biram() {
        let pieces = read_romanized(
            "mero naam sitaa ho. 3.5 kilo",
            true,
            &typing::Picks::default(),
        );
        let text: String = pieces.into_iter().map(|piece| piece.text).collect();
        assert_eq!(text, "मेरो नाम सीता हो। 3.5 किलो");
    }

    #[test]
    fn each_mode_reaches_its_converter() {
        assert_eq!(convert_preeti("g]kfn", PreetiMode::PreetiToUnicode), "नेपाल");
        assert_eq!(convert_preeti("नेपाल", PreetiMode::UnicodeToPreeti), "g]kfn");
    }
}
