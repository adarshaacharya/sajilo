//! Matching a name by how it sounds, so one typed in Roman letters finds the
//! same name written in Nepali: `Pokhara` and `पोखरा`, `shiva ratri` and
//! `शिवरात्रि`.
//!
//! There is no list of names here. Both scripts are folded to the same rough
//! spelling, dropping what people spell differently: every `a` (Roman
//! spellings rarely agree on them, and Nepali leaves the short one unwritten),
//! long against short vowels, `v`/`w`/`b`, `sh`/`s` and doubled letters.
//! It finds spellings, never meanings: `sports` does not find `खेलकुद`.

/// The shared spelling of `text`, without spaces or punctuation. Empty when
/// nothing in it makes a sound.
pub fn sound_key(text: &str) -> String {
    let mut roman = String::with_capacity(text.len());
    for letter in text.chars() {
        match devanagari(letter) {
            Some(sound) => roman.push_str(sound),
            None => roman.extend(letter.to_lowercase().filter(char::is_ascii_alphanumeric)),
        }
    }
    // Longer spellings first, so `chh` is not read as `c` and `hh`.
    for (from, to) in [
        ("chh", "ch"),
        ("sh", "s"),
        ("ph", "f"),
        ("ee", "i"),
        ("oo", "u"),
        ("x", "ks"),
        ("w", "b"),
        ("v", "b"),
        ("z", "j"),
        ("q", "k"),
        ("mb", "nb"),
        ("mp", "np"),
        ("a", ""),
    ] {
        roman = roman.replace(from, to);
    }
    let mut key = String::with_capacity(roman.len());
    let letters: Vec<char> = roman.chars().collect();
    for (index, &letter) in letters.iter().enumerate() {
        // A hard `c`, as in `cricket`; `ch` keeps its own sound.
        let letter = if letter == 'c' && letters.get(index + 1) != Some(&'h') {
            'k'
        } else {
            letter
        };
        if letter.is_ascii_digit() || !key.ends_with(letter) {
            key.push(letter);
        }
    }
    key
}

/// The words of `text`, each as its sound. Words with none are left out.
pub fn sound_words(text: &str) -> Vec<String> {
    text.split(|c: char| {
        // Vowel signs and the virama are part of a word though not letters.
        !c.is_alphanumeric() && !('\u{0900}'..='\u{097F}').contains(&c) || c == '।'
    })
    .map(sound_key)
    .filter(|key| !key.is_empty())
    .collect()
}

/// How a Devanagari letter is written in Roman letters. The unwritten short
/// `a` is left out, as [`sound_key`] drops every `a` anyway.
fn devanagari(letter: char) -> Option<&'static str> {
    Some(match letter {
        'अ' | 'आ' | 'ा' | '्' | 'ः' | 'ऽ' | '\u{093C}' => "",
        'इ' | 'ई' | 'ि' | 'ी' | 'ऐ' | 'ै' => "i",
        'उ' | 'ऊ' | 'ु' | 'ू' | 'औ' | 'ौ' => "u",
        'ए' | 'े' => "e",
        'ओ' | 'ो' | 'ॉ' | 'ऑ' => "o",
        'ऋ' | 'ृ' => "ri",
        'क' => "k",
        'ख' => "kh",
        'ग' => "g",
        'घ' => "gh",
        'ङ' => "ng",
        'च' | 'छ' => "ch",
        'ज' => "j",
        'झ' => "jh",
        'ञ' | 'ण' | 'न' | 'ं' | 'ँ' => "n",
        'ट' | 'त' => "t",
        'ठ' | 'थ' => "th",
        'ड' | 'द' => "d",
        'ढ' | 'ध' => "dh",
        'प' => "p",
        'फ' => "f",
        'ब' | 'व' => "b",
        'भ' => "bh",
        'म' => "m",
        'य' => "y",
        'र' => "r",
        'ल' => "l",
        'श' | 'ष' | 'स' => "s",
        'ह' => "h",
        '०' => "0",
        '१' => "1",
        '२' => "2",
        '३' => "3",
        '४' => "4",
        '५' => "5",
        '६' => "6",
        '७' => "7",
        '८' => "8",
        '९' => "9",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_sounds_the_same_in_both_scripts() {
        for (roman, nepali) in [
            ("Pokhara", "पोखरा"),
            ("Sagarmatha", "सगरमाथा"),
            ("tribhuvan bimansthal", "त्रिभुवन विमानस्थल"),
            ("Gagan Thapa", "गगन थापा"),
            ("Balen", "बालेन"),
            ("Lumbini", "लुम्बिनी"),
            ("cricket", "क्रिकेट"),
            ("Dashain", "दशैं"),
            ("shiva ratri", "शिवरात्रि"),
            ("sansad", "संसद"),
            ("Chhath", "छठ"),
        ] {
            assert_eq!(sound_key(roman), sound_key(nepali), "{roman} and {nepali}");
        }
    }

    #[test]
    fn different_names_stay_apart() {
        for (one, other) in [
            ("बालेन", "बोलेन"),
            ("पोखरा", "पाखुरा"),
            ("होली", "हिले"),
            ("2083", "2033"),
            ("2083", "2084"),
        ] {
            assert_ne!(sound_key(one), sound_key(other), "{one} and {other}");
        }
    }

    #[test]
    fn splits_words_in_both_scripts() {
        assert_eq!(
            sound_words("गगन थापाको भाषण। Nepal, 2083"),
            ["gn", "thpko", "bhsn", "nepl", "2083"]
        );
        assert!(sound_words(" ।, — ").is_empty());
    }
}
