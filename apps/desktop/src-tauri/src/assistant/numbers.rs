//! Numbers the user keeps: of a document, an account, a meter, a password.
//!
//! The model says that something is to be kept, and what. It is a small model
//! and copies badly: it drops the letters of a number plate, or says one
//! figure twice. So what it copied is looked for in the request, and taken
//! from there.

use sajilo_api::assistant::{AssistantDocument, AssistantLook, AssistantNumber, AssistantPerson};
use sajilo_core::called::called;
use sajilo_core::limits::{NAME, SHORT, clip};
use sajilo_core::numerals::to_ascii_digits;
use sajilo_core::sound::{sound_key, sound_words};

/// More than this to show is left to the page of documents.
const MOST_SHOWN: usize = 4;
/// Fewer figures said in words are as easily part of a sentence.
const FEWEST_SPELLED: usize = 3;
/// The letters between the figures of one number, as on a number plate.
const LONGEST_BETWEEN: usize = 3;

/// What the documents Sajilo knows go by, in both languages. Each name is all
/// of its words, in any order.
const DOCUMENTS: [(AssistantDocument, &[&str]); 7] = [
    (AssistantDocument::Citizenship, &["citizenship", "नागरिकता"]),
    (
        AssistantDocument::Nid,
        &[
            "national id",
            "nid",
            "राष्ट्रिय परिचयपत्र",
            "राष्ट्रिय परिचय पत्र",
        ],
    ),
    (AssistantDocument::Passport, &["passport", "राहदानी"]),
    (
        AssistantDocument::DrivingLicence,
        &[
            "driving licence",
            "driving license",
            "ड्राइभिङ लाइसेन्स",
            "licence",
            "license",
            "लाइसेन्स",
        ],
    ),
    (
        AssistantDocument::Bluebook,
        &["bluebook", "blue book", "ब्लुबुक"],
    ),
    (AssistantDocument::Pan, &["pan", "प्यान"]),
    (AssistantDocument::Insurance, &["insurance", "बीमा"]),
];
/// Words beside a document's name that don't make it another one.
const BESIDE: [&str; 14] = [
    "number",
    "नम्बर",
    "no",
    "नं",
    "card",
    "कार्ड",
    "certificate",
    "प्रमाणपत्र",
    "policy",
    "पोलिसी",
    "mero",
    "my",
    "ko",
    "of",
];
/// Whoever is asking.
const SELF: [&str; 6] = ["mine", "me", "my", "mero", "ma", "user"];
/// Figures as they are said one by one, in Nepali and in English.
const SPELLED: [&[&str]; 10] = [
    &["शून्य", "zero"],
    &["एक", "one"],
    &["दुई", "two"],
    &["तीन", "three"],
    &["चार", "four"],
    &["पाँच", "पाच", "five"],
    &["छ", "six"],
    &["सात", "seven"],
    &["आठ", "eight"],
    &["नौ", "nine"],
];

/// `number`, which the model copied from `request` under `label`, as it stands
/// there, and whether that is surely all of it. One said in words is only
/// compared with them.
pub fn as_said(request: &str, label: &str, number: &str) -> (String, bool) {
    let number = to_ascii_digits(number.trim());
    if let Some((at, written)) = written(request, &number) {
        return (written, !left_out(&request[..at], label));
    }
    let bare: String = bare(&number).map(|(_, c)| c).collect();
    let mut near: Vec<(usize, String)> = Vec::new();
    for spelled in spelled(request) {
        let far = distance(&spelled, &bare);
        if far == 0 {
            return (number, true);
        }
        near.push((far, spelled));
    }
    // One figure too many, too few or wrong is the model's slip. More, and
    // it was said another way: "nine eight, forty-two".
    near.sort_by_key(|(far, _)| *far);
    match near.into_iter().next() {
        Some((1, spelled)) => (spelled, false),
        _ => (number, false),
    }
}

/// Letters and figures alone, small and in Roman figures, each with where it
/// is: one number is written with dashes or spaces and another without.
fn bare(text: &str) -> impl Iterator<Item = (usize, char)> {
    text.char_indices()
        .filter(|(_, c)| c.is_alphanumeric())
        .map(|(at, c)| {
            let c = c.to_lowercase().next().unwrap_or(c);
            (
                at,
                to_ascii_digits(c.encode_utf8(&mut [0; 4]))
                    .chars()
                    .next()
                    .unwrap_or(c),
            )
        })
}

/// The part of `request` that is `number`, to the ends of its words. When the
/// model left letters out, by the figures alone.
fn written(request: &str, number: &str) -> Option<(usize, String)> {
    let wanted: Vec<char> = bare(number).map(|(_, c)| c).collect();
    if wanted.is_empty() {
        return None;
    }
    let all: Vec<(usize, char)> = bare(request).collect();
    let figures: Vec<(usize, char)> = all
        .iter()
        .copied()
        .filter(|(_, c)| c.is_ascii_digit())
        .collect();
    let found = |among: &[(usize, char)]| -> Vec<(usize, String)> {
        among
            .windows(wanted.len())
            .filter(|some| some.iter().map(|(_, c)| c).eq(&wanted))
            .map(|some| {
                let (first, last) = (some[0].0, some[some.len() - 1].0);
                whole_words(request, first, last)
            })
            .collect()
    };
    let mut places = found(&all);
    if places.is_empty() && wanted.iter().all(char::is_ascii_digit) {
        places = found(&figures);
        places.retain(|(_, place)| {
            place
                .split(|c: char| !c.is_alphabetic())
                .all(|letters| letters.chars().count() <= LONGEST_BETWEEN)
                || !place.contains(char::is_whitespace)
        });
    }
    // The shortest: one that is a word of its own before a part of a longer.
    places
        .into_iter()
        .min_by_key(|(_, place)| place.len())
        .map(|(at, place)| (at, to_ascii_digits(&place)))
}

/// Whether a word stands between the last one of `label` and the number, which
/// the model put in neither: the letters a number plate begins with.
fn left_out(before: &str, label: &str) -> bool {
    let label = sound_words(label);
    let before = sound_words(before);
    before
        .iter()
        .rposition(|word| label.contains(word))
        .is_some_and(|last| last + 1 < before.len())
}

/// Where the word begins, and `text` between two places, with what is written onto it: `sunaulo#4521`,
/// but not `no.4521` or the ending in `४५२१को`.
fn whole_words(text: &str, first: usize, last: usize) -> (usize, String) {
    let onto = |c: char| {
        c.is_ascii_graphic() && !matches!(c, '.' | ':' | '=' | '(' | '"' | '\'')
            || ('०'..='९').contains(&c)
    };
    let before: usize = text[..first]
        .chars()
        .rev()
        .take_while(|c| onto(*c))
        .map(char::len_utf8)
        .sum();
    let after: usize = text[last..]
        .char_indices()
        .skip(1)
        .take_while(|(_, c)| onto(*c))
        .last()
        .map_or_else(
            || text[last..].chars().next().map_or(0, char::len_utf8),
            |(at, c)| at + c.len_utf8(),
        );
    let word = text[first - before..last + after].trim_end_matches([',', ';', '?', '!', ')']);
    (first - before, word.to_owned())
}

/// Every row of figures said one by one, in figures. "छ" at the end is a six
/// or "is", so it comes both ways.
fn spelled(request: &str) -> Vec<String> {
    let figure = |word: &str| -> Option<String> {
        if word.chars().all(|c| c.is_ascii_digit()) {
            return Some(word.to_owned());
        }
        SPELLED
            .iter()
            .position(|names| names.iter().any(|name| sound_key(name) == word))
            .map(|figure| figure.to_string())
    };
    let six = sound_key(SPELLED[6][0]);
    let mut rows: Vec<Vec<String>> = vec![Vec::new()];
    for word in sound_words(request) {
        if figure(&word).is_some() {
            rows.last_mut().expect("starts with one").push(word);
        } else {
            rows.push(Vec::new());
        }
    }
    let mut all = Vec::new();
    for row in rows {
        let figures: String = row.iter().filter_map(|word| figure(word)).collect();
        if row
            .iter()
            .all(|word| word.chars().all(|c| c.is_ascii_digit()))
        {
            continue;
        }
        if row.last() == Some(&six) && figures.len() > FEWEST_SPELLED {
            all.push(figures[..figures.len() - 1].to_owned());
        }
        if figures.len() >= FEWEST_SPELLED {
            all.push(figures);
        }
    }
    all
}

/// How many letters have to be added, left out or changed.
fn distance(one: &str, other: &str) -> usize {
    let other: Vec<char> = other.chars().collect();
    let mut row: Vec<usize> = (0..=other.len()).collect();
    for (i, a) in one.chars().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, b) in other.iter().enumerate() {
            let changed = corner + usize::from(a != *b);
            corner = row[j + 1];
            row[j + 1] = changed.min(corner + 1).min(row[j] + 1);
        }
    }
    row[other.len()]
}

/// A number under what the user calls it. The name of a document alone, or
/// with whose it is among `people`, is that document. Anything more is kept
/// as it was said: "baba ko passport", saved as a passport, would pass for
/// the user's own.
pub fn named(label: &str, number: String, people: &[AssistantPerson]) -> AssistantNumber {
    let words = |text: &str| sound_words(text);
    let said = words(label);
    let kind = DOCUMENTS.iter().find_map(|(document, names)| {
        names
            .iter()
            .map(|name| words(name))
            .find(|name| name.iter().all(|word| said.contains(word)))
            .map(|name| (*document, name))
    });
    let beside: Vec<String> = BESIDE.iter().map(|word| sound_key(word)).collect();
    let own = AssistantNumber {
        document: AssistantDocument::Custom,
        label: label.to_owned(),
        number,
        person: None,
    };
    let Some((document, name)) = kind else {
        return own;
    };
    let rest: Vec<&str> = label
        .split_whitespace()
        .filter(|word| {
            words(word)
                .iter()
                .any(|word| !name.contains(word) && !beside.contains(word))
        })
        .collect();
    if rest.is_empty() {
        return AssistantNumber { document, ..own };
    }
    match called(people, |person| &person.name, &rest.join(" ")).as_slice() {
        [person] => AssistantNumber {
            document,
            person: Some((*person).clone()),
            ..own
        },
        _ => own,
    }
}

/// A number as it can be saved, with a name only where its document has none.
/// `None` when there is nothing in it.
pub fn sound(number: AssistantNumber) -> Option<AssistantNumber> {
    let written = clip(&number.number, SHORT);
    written
        .chars()
        .any(char::is_alphanumeric)
        .then_some(AssistantNumber {
            label: match number.document {
                AssistantDocument::Custom => clip(&number.label, NAME),
                _ => String::new(),
            },
            number: written,
            ..number
        })
}

/// The saved numbers of that kind: the user's own unless someone was named, or
/// else everyone's. Any other goes by the name it was saved under, which
/// `said` holds. The page of documents when there is none, or too many.
pub fn saved(
    document: AssistantDocument,
    person: Option<&str>,
    said: &str,
    numbers: &[AssistantNumber],
) -> AssistantLook {
    let of_kind = numbers
        .iter()
        .filter(|number| document != AssistantDocument::Custom && number.document == document);
    let (own, others): (Vec<_>, Vec<_>) = of_kind.partition(|number| number.person.is_none());
    let person = person.filter(|name| !SELF.iter().any(|own| sound_key(own) == sound_key(name)));
    let mut found = match person {
        None if !own.is_empty() => own,
        None => others,
        Some(name) => called(
            others,
            |number| number.person.as_ref().map_or("", |person| &person.name),
            name,
        ),
    };
    if found.is_empty() {
        found = sharing_most(said, person, numbers);
    }
    if found.is_empty() || found.len() > MOST_SHOWN {
        return AssistantLook::OpenScreen {
            route: "/keeper".to_owned(),
            asked: false,
            to_change: false,
        };
    }
    AssistantLook::Numbers {
        found: found.into_iter().cloned().collect(),
    }
}

/// The numbers under a name of the user's own that has the most of the words
/// in `said`, and whoever was named: "wifi ko password" is "ghar ko wifi
/// password", and a "password" alone is each of them.
fn sharing_most<'a>(
    said: &str,
    person: Option<&str>,
    numbers: &'a [AssistantNumber],
) -> Vec<&'a AssistantNumber> {
    let beside: Vec<String> = BESIDE.iter().map(|word| sound_key(word)).collect();
    let said: Vec<String> = sound_words(said)
        .into_iter()
        .filter(|word| word.len() > 1 && !beside.contains(word))
        .collect();
    let person = person.map(sound_words).unwrap_or_default();
    let shared: Vec<(usize, &AssistantNumber)> = numbers
        .iter()
        .filter_map(|number| {
            let name = sound_words(&number.label);
            let shares = said.iter().filter(|word| name.contains(word)).count();
            (shares > 0 && person.iter().all(|word| name.contains(word)))
                .then_some((shares, number))
        })
        .collect();
    let most = shared.iter().map(|(shares, _)| *shares).max();
    shared
        .into_iter()
        .filter(|(shares, _)| Some(*shares) == most)
        .map(|(_, number)| number)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use AssistantDocument::{
        Bluebook, Citizenship, Custom, DrivingLicence, Insurance, Nid, Pan, Passport,
    };

    #[test]
    fn a_number_is_taken_as_it_stands_in_the_request() {
        for (request, copied, number) in [
            ("pan 60-23-1 ho", "60231", "60-23-1"),
            ("मिटर नम्बर ४५२१को", "4521", "4521"),
            ("password chiya@77 ho", "77", "chiya@77"),
            ("meter no.4521, rakha", "4521", "4521"),
            ("scooter ga 1 pa 902 ho", "1902", "1 pa 902"),
            ("स्कुटर १ प ९०२ हो", "1 Pa 902", "1 Pa 902"),
            ("id 20 ani 203 ho", "203", "203"),
        ] {
            assert_eq!(as_said(request, "", copied).0, number, "{request}");
        }
        assert!(as_said("pan 60231", "pan", "60231").1);
        assert!(!as_said("स्कुटर १ प ९०२ हो", "स्कुटर", "1 Pa 902").1);
        assert!(!as_said("pan 60231", "pan", "60237").1, "not what was said");
    }

    #[test]
    fn a_word_the_model_left_out_is_looked_at() {
        let whole = |request, label| as_said(request, label, "1902").1;
        assert!(whole(
            "mero scooter ko number 1 pa 902 ho",
            "scooter ko number"
        ));
        assert!(!whole(
            "mero scooter ko number ga 1 pa 902 ho",
            "scooter ko number"
        ));
        assert!(whole("1902 ho mero locker number", "locker number"));
        assert!(whole("yo 1902 rakha", "PIN"), "nothing to tell it by");
    }

    #[test]
    fn figures_far_apart_are_not_one_number() {
        let request = "5 gate samma 300 tirnu cha";
        assert_eq!(as_said(request, "", "5300"), ("5300".to_owned(), false));
    }

    #[test]
    fn a_figure_the_model_dropped_is_put_back() {
        for request in ["mero number 202 ho", "मेरो नम्बर २०२ हो", "नम्बर २०२को"]
        {
            for copied in ["20", "02", "202"] {
                assert_eq!(as_said(request, "number", copied).0, "202", "{request}");
            }
        }
    }

    #[test]
    fn a_number_said_in_words_is_compared_with_them() {
        let said = |request, copied| as_said(request, "", copied);
        let request = "मिटर नम्बर नौ सात शून्य पाँच चार हो";
        assert_eq!(said(request, "97054"), ("97054".into(), true));
        assert_eq!(said(request, "970544"), ("97054".into(), false));
        assert_eq!(said(request, "9754"), ("97054".into(), false));
        // Said another way, so there is nothing to put right.
        let request = "नम्बर नौ आठ चार एक बयालीस हो";
        assert_eq!(said(request, "984142"), ("984142".into(), false));
        assert_eq!(said("दुई सय दुई", "202"), ("202".into(), false));
        // A six, or "is".
        let request = "मेरो नम्बर तीन दुई नौ छ";
        assert_eq!(said(request, "329"), ("329".into(), true));
        assert_eq!(said(request, "3296"), ("3296".into(), true));
        assert_eq!(
            said("number seven seven zero two ho", "7702"),
            ("7702".into(), true)
        );
    }

    #[test]
    fn a_number_is_never_kept_as_the_users_own_when_it_is_someone_elses() {
        let people = [AssistantPerson {
            id: "s".into(),
            name: "Sita".into(),
        }];
        let kept = |label: &str| {
            let number = sound(named(label, " 42 ".into(), &people)).unwrap();
            assert_eq!(number.number, "42");
            let person = number.person.map(|person| person.id);
            (number.document, number.label, person)
        };
        for (label, document) in [
            ("citizenship number", Citizenship),
            ("मेरो नागरिकता नम्बर", Citizenship),
            ("nagarikta no", Citizenship),
            ("राष्ट्रिय परिचयपत्र नम्बर", Nid),
            ("national ID", Nid),
            ("पासपोर्ट नम्बर", Passport),
            ("driving license number", DrivingLicence),
            ("लाइसेन्स", DrivingLicence),
            ("blue book number", Bluebook),
            ("PAN card", Pan),
            ("प्यान नम्बर", Pan),
            ("bima policy number", Insurance),
        ] {
            assert_eq!(kept(label), (document, String::new(), None), "{label}");
        }
        let sita = (Passport, String::new(), Some("s".to_owned()));
        assert_eq!(kept("सीता को पासपोर्ट नम्बर"), sita);
        for label in [
            "baba ko passport number",
            "nabil bank ko khata number",
            "Wi-Fi password",
            "bike ko number",
        ] {
            assert_eq!(kept(label), (Custom, label.to_owned(), None));
        }
        assert_eq!(sound(named("PIN", " - ".into(), &people)), None);
    }

    fn kept(document: AssistantDocument, label: &str, person: Option<&str>) -> AssistantNumber {
        AssistantNumber {
            document,
            label: label.to_owned(),
            number: "42".to_owned(),
            person: person.map(|name| AssistantPerson {
                id: name.to_lowercase(),
                name: name.to_owned(),
            }),
        }
    }

    #[test]
    fn a_saved_number_is_found_by_its_kind_or_its_name() {
        let numbers = [
            kept(Citizenship, "", None),
            kept(Citizenship, "", Some("Sita")),
            kept(Passport, "", Some("Sita")),
            kept(Custom, "Wi-Fi password", None),
            kept(Custom, "baba ko passport", None),
            kept(Custom, "office ko wifi password", None),
        ];
        let see = |document, person: Option<&str>, said: &str| match saved(
            document, person, said, &numbers,
        ) {
            AssistantLook::Numbers { found } => found,
            other => {
                assert_eq!(super::super::meant::route(&other), Some("/keeper"));
                Vec::new()
            }
        };
        let own = "mero nagarikta number";
        assert_eq!(see(Citizenship, None, own), numbers[..1]);
        assert_eq!(see(Citizenship, Some("mero"), own), numbers[..1]);
        assert_eq!(see(Citizenship, Some("sita"), own), numbers[1..2]);
        assert_eq!(see(Passport, None, "passport"), numbers[2..3]);
        assert_eq!(
            see(Passport, Some("baba"), "baba ko passport number k ho"),
            numbers[4..5]
        );
        assert_eq!(
            see(Custom, None, "अफिसको वाइफाइ को पासवर्ड के हो"),
            numbers[5..]
        );
        assert_eq!(see(Custom, None, "password k thiyo").len(), 2);
        assert!(see(Passport, Some("didi"), "didi ko passport number").is_empty());
        assert!(see(Pan, None, "mero pan number").is_empty());
        assert!(see(Custom, None, "locker number").is_empty());
    }
}
