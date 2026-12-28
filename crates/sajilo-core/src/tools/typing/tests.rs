use super::*;

/// Reading with nothing chosen by the user.
fn read(text: &str, before: &str, reading: Reading) -> String {
    super::read(text, before, reading, &Picks::default())
}

const CHAT: Reading = Reading {
    keep_english: true,
    finished: true,
};
const NEPALI: Reading = Reading {
    keep_english: false,
    finished: true,
};

fn plain(text: &str) -> String {
    text.replace('\u{200d}', "")
}

/// How many words of a fixture (`typed sentence <tab> Nepali sentence`) come
/// out right, first and among the first five, and which did not.
fn score(sheet: &str) -> (f64, f64, Vec<String>) {
    let (mut all, mut first, mut listed) = (0_u32, 0_u32, 0_u32);
    let mut missed = Vec::new();
    for line in sheet.lines() {
        let (typed, nepali) = line.split_once('\t').expect("typed<tab>Nepali");
        let read = plain(&read(typed, "", CHAT));
        let words = typed
            .split_whitespace()
            .zip(read.split_whitespace())
            .zip(nepali.split_whitespace());
        assert_eq!(
            typed.split_whitespace().count(),
            nepali.split_whitespace().count(),
            "{line}"
        );
        for ((typed, read), wanted) in words {
            let wanted = plain(wanted);
            all += 1;
            let right = read == wanted;
            first += u32::from(right);
            listed += u32::from(
                right
                    || suggestions(typed, true)
                        .iter()
                        .take(5)
                        .any(|word| plain(word) == wanted),
            );
            if !right {
                missed.push(format!("{typed}: {read}, not {wanted}"));
            }
        }
    }
    let share = |n: u32| f64::from(n) / f64::from(all);
    (share(first), share(listed), missed)
}

#[test]
fn everyday_sentences_come_out_right() {
    let everyday = include_str!("../../../../../fixtures/typing/everyday.tsv");
    let (first, listed, missed) = score(everyday);
    println!("everyday {first:.3} {listed:.3} {missed:#?}");
    assert!(
        first >= 0.95 && listed >= 0.98,
        "{first:.3} {listed:.3} {missed:#?}"
    );
}

/// Sentences the lists were not tuned on. Its misses are not printed, so
/// nobody fixes them one by one and the number stays honest.
#[test]
fn unseen_sentences_come_out_right() {
    let unseen = include_str!("../../../../../fixtures/typing/held-out.tsv");
    let (first, listed, _) = score(unseen);
    println!("unseen {first:.3} {listed:.3}");
    assert!(first >= 0.85 && listed >= 0.95, "{first:.3} {listed:.3}");
}

#[test]
fn english_stays_english_only_when_asked() {
    assert_eq!(read("ma office janchu", "", CHAT), "म office जान्छु");
    assert!(!read("ma office janchu", "", NEPALI).contains("office"));
    assert_eq!(read("ATM ma", "", CHAT), "ATM मा");
    assert_eq!(read("Facebook hera", "", CHAT), "Facebook हेर");
    assert_eq!(
        read("https://sajilo.fyi/ghar a@ghar.com ghar", "", CHAT),
        "https://sajilo.fyi/ghar a@ghar.com घर"
    );
}

#[test]
fn any_common_spelling_reaches_the_word() {
    for (typed, nepali) in [
        ("janchu", "जान्छु"),
        ("janchhu", "जान्छु"),
        ("jaanxu", "जान्छु"),
        ("Ramro", "राम्रो"),
        ("khana", "खाना"),
        ("garirako", "गरिरहेको"),
        ("garnuhuncha", "गर्नुहुन्छ"),
        ("sathiharulai", "साथीहरूलाई"),
    ] {
        assert_eq!(suggestions(typed, true)[0], nepali, "{typed}");
    }
    let pani = suggestions("pani", true);
    assert!(pani.contains(&"पनि".to_owned()) && pani.contains(&"पानी".to_owned()));
}

#[test]
fn the_past_joins_its_ra() {
    assert_eq!(suggestions("garyo", true)[0], "गर्\u{200d}यो");
}

#[test]
fn letters_spelled_out_are_taken_as_typed() {
    assert_eq!(suggestions("paTak", true), ["पटक"]);
    assert_eq!(suggestions("chaa~d", true), ["चाँद"]);
    assert_eq!(suggestions("xqzw", true).len(), 1);
}

#[test]
fn place_in_the_sentence_tells_ma_and_pani_apart() {
    assert_eq!(read("ma ghar ma chu", "", CHAT), "म घर मा छु");
    assert_eq!(read("pani paryo", "", CHAT), "पानी पर्\u{200d}यो");
    assert_eq!(read("ma pani", "", CHAT), "म पनि");
    assert_eq!(read("ma", "घर ", CHAT), "मा");
    assert_eq!(read("ma", "गयो। ", CHAT), "म");
}

#[test]
fn the_word_being_typed_waits() {
    let typing = Reading {
        finished: false,
        ..CHAT
    };
    assert_eq!(read("mero gha", "", typing), "मेरो gha");
    assert_eq!(read("mero ghar ", "", typing), "मेरो घर ");
    assert_eq!(
        read("नमस्ते\n timi, 3 baje.", "", typing),
        "नमस्ते\n तिमी, 3 बजे."
    );
}

fn picks(learned: &[(&str, &str)], here: &[(&str, &str)]) -> Picks {
    let map = |pairs: &[(&str, &str)]| {
        pairs
            .iter()
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect()
    };
    Picks {
        learned: map(learned),
        here: map(here),
    }
}

#[test]
fn pieces_join_back_and_know_their_words() {
    let typed = "ma office, ghar ma.\n  a@b.com (ghar)";
    let pieces = pieces(typed, "", CHAT, &Picks::default());
    let joined: String = pieces.iter().map(|piece| piece.text.as_str()).collect();
    assert_eq!(joined, read(typed, "", CHAT));
    let keys: Vec<&str> = pieces
        .iter()
        .filter_map(|piece| piece.word.as_ref())
        .map(|word| word.key.as_str())
        .collect();
    assert_eq!(keys, ["ma#1", "office#1", "ghar#1", "ma#2", "ghar#2"]);
}

#[test]
fn a_choice_here_changes_only_its_word() {
    let chosen = picks(&[], &[("pani#2", "पानी")]);
    assert_eq!(
        super::read("ma pani pani khanchu", "", CHAT, &chosen),
        "म पनि पानी खान्छु"
    );
}

#[test]
fn a_learned_spelling_is_used_from_then_on() {
    let learned = picks(&[("light", "लाइट"), ("ghar", "ghar"), ("ma", "मा")], &[]);
    assert_eq!(super::read("Light ghar", "", CHAT, &learned), "लाइट ghar");
    // `ma` still follows its place, whatever was stored.
    assert_eq!(super::read("ma", "", CHAT, &learned), "म");
    assert!(can_learn("ghar") && !can_learn("Pani") && !can_learn("paTak"));
}

#[test]
fn choices_end_with_the_word_as_typed() {
    for (typed, wanted) in [
        ("pani", "पानी"),
        ("ma", "म"),
        ("office", "office"),
        ("bata", "वटा"),
    ] {
        let choices = choices(typed, true);
        assert!(
            choices.iter().any(|choice| choice == wanted),
            "{typed}: {choices:?}"
        );
        assert_eq!(choices.last().map(String::as_str), Some(typed));
        assert!(choices.len() <= 6);
    }
}
