//! What the model says to do with the radio, the stopwatch and price alerts.

use sajilo_api::assistant::{AssistantDeed, AssistantVolume, AssistantWatch};
use sajilo_core::numerals::to_ascii_digits;

use super::reading::MINE;
use crate::assistant::meant::Meant;
use crate::assistant::steps::Call;

const LOUDEST: u8 = 100;

/// `None` where it is none of these, or can't be made out.
pub fn meant(call: &Call, said: &str) -> Option<Meant> {
    match call.name.as_str() {
        "play_radio" => Some(Meant::PlayRadio {
            station: call.text("station").filter(|station| station != MINE),
            said: said.to_owned(),
        }),
        "stop_radio" => Some(Meant::Do(AssistantDeed::StopRadio)),
        "radio_volume" => {
            volume(call).map(|volume| Meant::Do(AssistantDeed::RadioVolume { volume }))
        }
        "stopwatch" => stopwatch(call),
        "set_price_alert" => price_alert(call, said),
        _ => None,
    }
}

fn volume(call: &Call) -> Option<AssistantVolume> {
    Some(match call.text("change")?.to_lowercase().as_str() {
        "up" => AssistantVolume::Up,
        "down" => AssistantVolume::Down,
        "mute" => AssistantVolume::Mute,
        "unmute" => AssistantVolume::Unmute,
        level => {
            let level = to_ascii_digits(level.trim_end_matches('%').trim());
            let percent = level.parse().ok().filter(|level| *level <= LOUDEST)?;
            AssistantVolume::To { percent }
        }
    })
}

fn stopwatch(call: &Call) -> Option<Meant> {
    Some(match call.one_of("action")? {
        AssistantWatch::Reset => Meant::ResetStopwatch,
        action => Meant::Do(AssistantDeed::Stopwatch { action }),
    })
}

/// `said` has the price, or it is one the model worked out: "1 lakh 60
/// hajar", or a digit it left out.
fn price_alert(call: &Call, said: &str) -> Option<Meant> {
    let price = call.amount("price")?;
    let said = to_ascii_digits(said).replace(',', "");
    let is_said = said
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .any(|figure| figure.trim_matches('.').parse() == Ok(price));
    Some(Meant::PriceAlert {
        item: call.text("item")?,
        direction: call.one_of("direction")?,
        price,
        check: !is_said,
    })
}

#[cfg(test)]
mod tests {
    use sajilo_api::alerts::AlertDirection;
    use serde_json::{Value, json};

    use super::*;

    fn call(args: &Value) -> Call {
        Call {
            name: String::new(),
            args: args.as_object().unwrap().clone(),
        }
    }

    #[test]
    fn a_level_is_one_there_is() {
        let level = |change: &str| volume(&call(&json!({ "change": change })));
        assert_eq!(level("up"), Some(AssistantVolume::Up));
        assert_eq!(level("40"), Some(AssistantVolume::To { percent: 40 }));
        assert_eq!(level("५०%"), Some(AssistantVolume::To { percent: 50 }));
        assert_eq!(level("400"), None);
        assert_eq!(level("a little"), None);
    }

    #[test]
    fn only_a_reset_can_lose_something() {
        let told = |action: &str| stopwatch(&call(&json!({ "action": action })));
        assert_eq!(told("reset"), Some(Meant::ResetStopwatch));
        let start = AssistantDeed::Stopwatch {
            action: AssistantWatch::Start,
        };
        assert_eq!(told("start"), Some(Meant::Do(start)));
        assert_eq!(told("explode"), None);
    }

    #[test]
    fn a_price_nobody_said_is_to_be_checked() {
        let alert = |price: &str, said: &str| {
            let call = call(&json!({ "item": "NABIL", "direction": "above", "price": price }));
            match price_alert(&call, said)? {
                Meant::PriceAlert {
                    direction: AlertDirection::Above,
                    price,
                    check,
                    ..
                } => Some((price, check)),
                _ => None,
            }
        };
        assert_eq!(alert("520", "nabil ५२० pugyo bhane"), Some((520.0, false)));
        let gold = "sun 1,60,000 bhanda mathi";
        assert_eq!(alert("160000", gold), Some((160_000.0, false)));
        assert_eq!(alert("520", "nabil 5200"), Some((520.0, true)));
        assert_eq!(alert("0", "nabil 0"), None);
    }
}
