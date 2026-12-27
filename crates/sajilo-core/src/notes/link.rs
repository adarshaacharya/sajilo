//! A saved link: a note whose text is a few words and one web address.
//!
//! ```text
//! Flat for rent, Baneshwor
//! https://example.com/flats/12
//! ```
//!
//! The words are the first line; the address stands alone on a line of its
//! own. With no words there is only the address. Everything here reads or
//! writes that text and nothing else: where the text came from (the
//! clipboard, a paste, a browser) and where it is stored are other layers'.

use thiserror::Error;
use url::Url;

use crate::limits;

/// Why text can't be saved as a link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LinkError {
    /// Nothing there, or something that is not one web address.
    #[error("That isn't a web link. Copy a link that starts with http or https.")]
    NotWeb,
    /// A web address past [`limits::LINK`]: refused, since cutting it would
    /// save an address that leads somewhere else or nowhere.
    #[error("That link is too long to save.")]
    TooLong,
}

fn looks_like_web(text: &str) -> bool {
    let start: String = text.chars().take(8).collect::<String>().to_lowercase();
    start.starts_with("http://") || start.starts_with("https://")
}

/// `text` as a web address to save: one `http` or `https` address and nothing
/// else. Returned exactly as given, apart from the space around it.
pub fn web_address(text: &str) -> Result<&str, LinkError> {
    let text = text.trim();
    if !looks_like_web(text) || text.contains(|c: char| c.is_whitespace() || is_hidden(c)) {
        return Err(LinkError::NotWeb);
    }
    if text.chars().count() > limits::LINK {
        return Err(LinkError::TooLong);
    }
    let parsed = Url::parse(text).map_err(|_| LinkError::NotWeb)?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none_or(str::is_empty) {
        return Err(LinkError::NotWeb);
    }
    Ok(text)
}

/// A character that can't be seen but changes how an address reads: control
/// characters, zero-width ones, and those that flip the writing direction,
/// used to make one site's address look like another's. The joiners U+200C
/// and U+200D are not among them, since Nepali spelling needs them.
const fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{061C}'
                | '\u{200B}'
                | '\u{200E}'
                | '\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{2064}'
                | '\u{2066}'..='\u{2069}'
                | '\u{FEFF}'
        )
}

/// The words to keep with a link: one line, within [`limits::TITLE`]. Words
/// that are themselves a web address are dropped, so a note never holds two
/// lines that could each be its link.
pub fn clean_words(words: &str) -> String {
    let one_line = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let words = limits::clip(&one_line, limits::TITLE);
    if web_address(&words).is_ok() {
        String::new()
    } else {
        words
    }
}

/// Which line of `body` is its web address: the first that is one and
/// nothing else.
fn address_line(body: &str) -> Option<usize> {
    body.lines().position(|line| web_address(line).is_ok())
}

/// The web address a note saves, if it has one on a line of its own. Read
/// from the note's text, never from its title or preview: those are plain
/// and cut short.
pub fn link_of(body: &str) -> Option<&str> {
    body.lines().find_map(|line| web_address(line).ok())
}

/// Which line holds a link's words: the first with anything on it above the
/// address.
fn words_line(body: &str, address_at: usize) -> Option<usize> {
    body.lines()
        .take(address_at)
        .position(|line| !line.trim().is_empty())
}

/// A link's words as written, or nothing: for the box that edits them.
pub fn link_words(body: &str) -> &str {
    address_line(body)
        .and_then(|at| words_line(body, at))
        .and_then(|at| body.lines().nth(at))
        .map_or("", str::trim)
}

/// The text of a new link: the words, then the address on its own line.
pub fn link_body(words: &str, address: &str) -> String {
    if words.is_empty() {
        format!("{address}\n")
    } else {
        format!("{words}\n{address}\n")
    }
}

/// `body` with its link's words changed to `words`: that one line is
/// replaced, added above the address when there was none, or taken out when
/// `words` is empty. Every other line stays as it was. Unchanged for text
/// with no address.
pub fn with_words(body: &str, words: &str) -> String {
    let Some(address_at) = address_line(body) else {
        return body.to_owned();
    };
    let mut lines: Vec<&str> = body.split('\n').collect();
    match (words_line(body, address_at), words.is_empty()) {
        (Some(at), false) => lines[at] = words,
        (Some(at), true) => {
            lines.remove(at);
        }
        (None, false) => lines.insert(address_at, words),
        (None, true) => {}
    }
    lines.join("\n")
}

/// `body` with its link's address changed to `address`: that one line is
/// replaced, and every other line stays as it was. Unchanged for text with
/// no address.
pub fn with_address(body: &str, address: &str) -> String {
    let Some(address_at) = address_line(body) else {
        return body.to_owned();
    };
    let mut lines: Vec<&str> = body.split('\n').collect();
    lines[address_at] = address;
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_web_address_is_a_link() {
        for fine in [
            "https://example.com",
            "http://example.com/a?b=1&c=2#top",
            "  https://example.com/flats/12  ",
            "HTTPS://Example.com/Path",
            "https://ne.wikipedia.org/wiki/काठमाडौं",
        ] {
            assert_eq!(web_address(fine), Ok(fine.trim()), "{fine}");
        }
        for not_web in [
            "",
            "   ",
            "example.com",
            "www.example.com",
            "ftp://example.com/file",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "mailto:someone@example.com",
            "https://",
            "https:// example.com",
            "see https://example.com",
            "https://example.com and more",
            "https://a.example\nhttps://b.example",
            "flat for rent",
        ] {
            assert_eq!(web_address(not_web), Err(LinkError::NotWeb), "{not_web}");
        }
    }

    #[test]
    fn an_address_keeps_every_character_it_came_with() {
        let address = "https://example.com/a_b/~user/x*y?q=one_two&v=a=b#part_2";
        assert_eq!(web_address(address), Ok(address));
        assert_eq!(link_of(&link_body("words", address)), Some(address));
    }

    #[test]
    fn an_address_that_hides_something_or_runs_something_is_refused() {
        for bad in [
            "https://example.com/\u{202E}gpj.exe",
            "https://exam\u{200B}ple.com/",
            "https://example.com/\u{2066}a",
            "https://example.com/\u{0}a",
            "https://example.com/\u{7}a",
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "java\tscript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "file:///etc/passwd",
            "vbscript:msgbox(1)",
            "<script>alert(1)</script>",
            "https://example.com/a\nhttps://example.net/b",
        ] {
            assert_eq!(web_address(bad), Err(LinkError::NotWeb), "{bad:?}");
        }
        // Markup in an address is only characters: kept, and never run.
        let odd = "https://example.com/?q=<script>alert(1)</script>";
        assert_eq!(web_address(odd), Ok(odd));
        // The joiners Nepali spelling needs are not hidden characters.
        let nepali = "https://example.com/क\u{94D}\u{200D}ष";
        assert_eq!(web_address(nepali), Ok(nepali));
    }

    #[test]
    fn a_long_address_is_refused_not_cut() {
        let base = "https://example.com/";
        let fits = format!("{base}{}", "a".repeat(limits::LINK - base.len()));
        assert_eq!(fits.chars().count(), limits::LINK);
        assert_eq!(web_address(&fits), Ok(fits.as_str()));
        let over = format!("{fits}a");
        assert_eq!(web_address(&over), Err(LinkError::TooLong));
        // Long text that was never a link is just not a link.
        assert_eq!(web_address(&"a".repeat(5000)), Err(LinkError::NotWeb));
    }

    #[test]
    fn a_note_is_words_then_the_address() {
        let address = "https://example.com/flats/12";
        assert_eq!(link_body("", address), "https://example.com/flats/12\n");
        let body = link_body("Flat for rent", address);
        assert_eq!(body, "Flat for rent\nhttps://example.com/flats/12\n");
        assert_eq!(link_of(&body), Some(address));
        assert_eq!(link_words(&body), "Flat for rent");
        assert_eq!(link_words(&link_body("", address)), "");
        assert_eq!(link_of("Just a note\nwith two lines"), None);
        assert_eq!(link_words("Just a note"), "");
    }

    #[test]
    fn changing_the_words_changes_only_that_line() {
        let body = "Old words\nhttps://example.com/x\n\nSeen with Ram, call 98xxxxxx\n- [ ] ask the price\n";
        assert_eq!(
            with_words(body, "New words"),
            "New words\nhttps://example.com/x\n\nSeen with Ram, call 98xxxxxx\n- [ ] ask the price\n"
        );
        // With none yet, they go above the address.
        assert_eq!(
            with_words("https://example.com/x\nmore\n", "Words"),
            "Words\nhttps://example.com/x\nmore\n"
        );
        // Right above it, whatever else is there.
        assert_eq!(
            with_words("\nhttps://example.com/x", "Words"),
            "\nWords\nhttps://example.com/x"
        );
        // Not a link: left alone.
        assert_eq!(with_words("A note\n", "Words"), "A note\n");
        // No words takes the line out, and only that line.
        assert_eq!(
            with_words("Old words\nhttps://example.com/x\nmore\n", ""),
            "https://example.com/x\nmore\n"
        );
        assert_eq!(
            with_words("https://example.com/x\n", ""),
            "https://example.com/x\n"
        );
    }

    #[test]
    fn changing_the_address_changes_only_that_line() {
        let body = "Words\nhttps://example.com/old\n\nSeen with Ram\nhttps://example.com/second\n";
        assert_eq!(
            with_address(body, "https://example.org/new_page"),
            "Words\nhttps://example.org/new_page\n\nSeen with Ram\nhttps://example.com/second\n"
        );
        assert_eq!(with_address("A note\n", "https://example.org"), "A note\n");
    }

    #[test]
    fn words_are_one_short_line_and_never_a_second_address() {
        assert_eq!(clean_words("  flat\nfor   rent "), "flat for rent");
        assert_eq!(clean_words(&"क".repeat(500)).chars().count(), limits::TITLE);
        assert_eq!(clean_words("https://other.example/page"), "");
        assert_eq!(
            clean_words("see https://other.example"),
            "see https://other.example"
        );
    }
}
