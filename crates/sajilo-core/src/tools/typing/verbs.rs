//! The forms of a verb people actually type, made from its stem. Spoken
//! endings (`गर्नुस्`, `गरौंला`) are here because the written word list, taken
//! from an encyclopedia, has few of them.

/// After the stem as it stands before छ and थ.
const PRESENT: &str = "छ छु छौ छौं छन् छस् छिन् थ्यो थें थे थ्यौ थ्यौं थिन्";
/// After the stem as it stands before द.
const ONGOING: &str = "दै दा दैन दैनन् दैनौ दैनौं दिनँ दिन दैछ दैछु दैछौ दैछन् दैनथ्यो";
/// After the stem as it stands before न.
const NOUN: &str = "न नु ने नै नुहोस् नुस् नुहोला नुहुन्छ नुहुन्न नुहुन्थ्यो नुभयो नुभएको नुभएन \
    नुपर्छ नुपर्ने नुपर्यो नेछ नेछु नेछन् नको नलाई ला लान् लिन् लास्";
/// After the past with य.
const PAST: &str = "ो ौ ौं";
/// After ए: गरे, गरेको, गरेर.
const AFTER_E: &str = "को का की र न नन् नौ नौं पछि छ ँ सम्म";
/// After इ: गरिरहेको, गरिदेऊ, गरिन्छ.
const AFTER_I: &str = "न् नँ रहेको रहेका रहेछ रहन्छ रहेछु रहेछौ रहेछन् राछ राछु राछौ राछन् राछैन न्छ \
    न्छु न्छौ न्छन् न्न ँदैन ने एको एन सक्यो सकेको सक्यौ देऊ दिनु दिनुहोस् दिनुस् \
    दियो दिने दिन्छु दिन हाल्यो हाल यो";

/// How a stem looks before each kind of ending.
struct Shapes {
    /// Before छ and थ: `गर्`, `खान्`, `पठाउँ`.
    present: String,
    /// Before द: `गर्`, `खाँ`, `पठाउँ`.
    ongoing: String,
    /// Before न: `गर्`, `खा`, `पठाउ`.
    noun: String,
    /// `गर` with ए as a sign, `खा` with ए as a letter.
    open: String,
    /// Past with य: `गर्‍य`, `खाय`.
    past: String,
    /// Whether vowels after `open` are signs or letters.
    signs: bool,
}

/// Every form of `stem` (as written in `verbs.txt`) under its `class`.
pub fn forms(stem: &str, class: &str) -> Vec<String> {
    let Some(shapes) = shapes(stem, class) else {
        return Vec::new();
    };
    let Shapes {
        present,
        ongoing,
        noun,
        open,
        past,
        signs,
    } = &shapes;
    let mut out = Vec::with_capacity(130);
    let mut add = |base: &str, endings: &str| {
        out.extend(
            endings
                .split_whitespace()
                .map(|ending| format!("{base}{ending}")),
        );
    };
    add(present, PRESENT);
    add(ongoing, ONGOING);
    add(noun, NOUN);
    add(past, PAST);
    let (e, i, others) = if *signs {
        ("े", "ि", "ौं ौंला ूँ ुँला")
    } else {
        ("ए", "इ", "औं औंला ऊ ऊँ उँला")
    };
    add(open, e);
    add(&format!("{open}{e}"), AFTER_E);
    add(&format!("{open}{i}"), AFTER_I);
    add(open, others);
    if *signs {
        out.push(open.clone());
    }
    let negated: Vec<String> = out
        .iter()
        .filter(|form| {
            let end = form.strip_prefix(noun.as_str()).unwrap_or("");
            matches!(end, "ने" | "नु" | "नुहोस्" | "नुस्" | "न") || **form == *open || form.ends_with('ऊ')
        })
        .filter(|form| form.starts_with(|c: char| ('क'..='ह').contains(&c)))
        .map(|form| format!("न{form}"))
        .collect();
    out.extend(negated);
    out
}

fn shapes(stem: &str, class: &str) -> Option<Shapes> {
    let own = str::to_owned;
    Some(match class {
        "consonant" => {
            let open = stem.strip_suffix('्')?;
            Shapes {
                present: own(stem),
                ongoing: own(stem),
                noun: own(stem),
                open: own(open),
                past: past_of(stem),
                signs: true,
            }
        }
        "cluster" => Shapes {
            present: format!("{stem}न्"),
            ongoing: format!("{stem}ँ"),
            noun: own(stem),
            open: own(stem),
            past: past_of(&format!("{stem}्")),
            signs: true,
        },
        "vowel" => Shapes {
            present: format!("{stem}न्"),
            ongoing: format!("{stem}ँ"),
            noun: own(stem),
            open: own(stem),
            past: format!("{stem}य"),
            signs: false,
        },
        "au" => {
            let open = stem.strip_suffix('उ')?;
            Shapes {
                present: format!("{stem}ँ"),
                ongoing: format!("{stem}ँ"),
                noun: own(stem),
                open: own(open),
                past: format!("{open}य"),
                signs: false,
            }
        }
        _ => return None,
    })
}

/// `गर्` → `गर्‍य`: after र the joiner keeps the half र before य (गर्‍यो)
/// instead of putting it above (गर्यो), which is how the past is written.
fn past_of(stem: &str) -> String {
    let joiner = if stem.ends_with("र्") {
        "\u{200d}"
    } else {
        ""
    };
    format!("{stem}{joiner}य")
}

#[cfg(test)]
mod tests {
    use super::forms;

    #[test]
    fn each_class_makes_its_everyday_forms() {
        for (stem, class, wanted) in [
            (
                "गर्",
                "consonant",
                &[
                    "गर्छु",
                    "गर्दै",
                    "गर्\u{200d}यो",
                    "गरेको",
                    "गरिनँ",
                    "गर्नुहोस्",
                    "नगर",
                    "गरौंला",
                ][..],
            ),
            ("बिर्स", "cluster", &["बिर्सन्छ", "बिर्सँदै", "बिर्स्यो", "बिर्सेको"]),
            (
                "खा",
                "vowel",
                &["खान्छु", "खाँदै", "खायो", "खाएको", "खाऊ", "नखाऊ"],
            ),
            (
                "पठाउ",
                "au",
                &["पठाउँछ", "पठाउँदै", "पठायो", "पठाएर", "पठाऊ", "पठाइदेऊ"],
            ),
        ] {
            let made = forms(stem, class);
            for form in wanted {
                assert!(made.iter().any(|f| f == form), "{stem}: {form}");
            }
        }
    }
}
