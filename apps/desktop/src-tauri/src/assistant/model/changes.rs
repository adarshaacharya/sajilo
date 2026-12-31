//! What the model says to change about Sajilo itself, in Sajilo's own words:
//! a setting, a tab or card, a pinned thing, or a pause.
//!
//! Whatever it says that isn't here comes to nothing, and then the page opens
//! where the user can do it by hand.

use sajilo_api::assistant::{AssistantList, AssistantSettingName as Name, AssistantValue};
use sajilo_core::focus::WATER_STEP_ML;
use sajilo_core::numerals::to_ascii_digits;
use sajilo_core::places;
use sajilo_core::planner::PlanTime;

use crate::assistant::own::{ACCENTS, Wanted, chosen, place, sign, switched};
use crate::assistant::steps::Call;

const NOON: u32 = 12;

/// What a call wants changed, and whether it has a time that `said` hasn't.
/// More than one thing where the words fit several.
pub fn wanted(call: &Call, said: &str) -> Option<(Vec<Wanted>, bool)> {
    match call.name.as_str() {
        "change_setting" => {
            let name = setting(&call.text("setting")?)?;
            let to = value(name, &call.text("value")?)?;
            let check = has_other_times(&to, said);
            Some((vec![Wanted::Set { name, to }], check))
        }
        "arrange_screen" => arranged(call).map(|wanted| (wanted, false)),
        "follow_item" => pinned(call).map(|wanted| (vec![wanted], false)),
        "pause_reminders" => paused(call).map(|wanted| (vec![wanted], false)),
        _ => None,
    }
}

fn setting(name: &str) -> Option<Name> {
    Some(match name {
        "theme" => Name::Theme,
        "language" => Name::Language,
        "numerals" => Name::Numerals,
        "text_size" => Name::TextSize,
        "accent" => Name::Accent,
        "clock_format" => Name::Clock,
        "home_place" => Name::HomePlace,
        "rashi" => Name::Rashi,
        "work_hours" => Name::WorkHours,
        "quiet_hours" => Name::QuietHours,
        "eye_break" => Name::EyeBreak,
        "stand_break" => Name::StandBreak,
        "water_break" => Name::WaterBreak,
        "water_goal" => Name::WaterGoal,
        "breakfast" => Name::Breakfast,
        "lunch" => Name::Lunch,
        "dinner" => Name::Dinner,
        "bedtime" => Name::Bedtime,
        "notifications" => Name::Notifications,
        "holiday_reminder" => Name::HolidayReminder,
        "festival_reminder" => Name::FestivalReminder,
        "ipo_reminder" => Name::IpoReminder,
        "rashifal_reminder" => Name::RashifalReminder,
        "quiz_reminder" => Name::QuizReminder,
        _ => return None,
    })
}

fn value(name: Name, said: &str) -> Option<AssistantValue> {
    let said = said.trim().to_lowercase();
    let on = match said.as_str() {
        "on" => Some(switched(true)),
        "off" => Some(switched(false)),
        _ => None,
    };
    match name {
        Name::Theme | Name::TextSize => Some(chosen(&said)),
        Name::Language | Name::Numerals => {
            let (nepali, english) = if name == Name::Language {
                ("ne", "en")
            } else {
                ("devanagari", "latin")
            };
            match said.as_str() {
                "nepali" => Some(chosen(nepali)),
                "english" => Some(chosen(english)),
                _ => None,
            }
        }
        Name::Accent => ACCENTS
            .iter()
            .find(|(accent, colours)| {
                *accent == said || colours.iter().any(|colour| said.contains(colour))
            })
            .map(|(accent, _)| chosen(accent)),
        Name::Clock => ["12h", "24h"]
            .contains(&said.as_str())
            .then(|| chosen(&said)),
        Name::HomePlace => place(&places::called(&said)?.id),
        Name::Rashi => sign(&said).map(|sign| AssistantValue::Sign { sign }),
        Name::WorkHours => {
            let (from, to) = hours(&said)?;
            Some(AssistantValue::Hours {
                from,
                to: by_day(from, to),
            })
        }
        Name::QuietHours => {
            on.or_else(|| hours(&said).map(|(from, to)| AssistantValue::Hours { from, to }))
        }
        Name::WaterGoal => {
            let glasses: u32 = to_ascii_digits(&said).split(' ').next()?.parse().ok()?;
            Some(AssistantValue::Water {
                ml: glasses.checked_mul(WATER_STEP_ML)?,
            })
        }
        Name::Breakfast | Name::Lunch | Name::Dinner | Name::Bedtime => {
            on.or_else(|| time(&said).map(|at| AssistantValue::At { at }))
        }
        _ => on,
    }
}

/// `9:00-17:00`
fn hours(said: &str) -> Option<(PlanTime, PlanTime)> {
    let (from, to) = said.split_once('-')?;
    let (from, to) = (time(from)?, time(to)?);
    (from != to).then_some((from, to))
}

fn time(said: &str) -> Option<PlanTime> {
    let said = to_ascii_digits(said.trim());
    let (hour, minute) = said.split_once(':').unwrap_or((&said, "0"));
    let time = PlanTime {
        hour: hour.parse().ok()?,
        minute: minute.parse().ok()?,
    };
    (time.hour < 24 && time.minute < 60).then_some(time)
}

/// "9 to 5" written down as it was said, 09:00 to 05:00, is a day and not a
/// night.
fn by_day(from: PlanTime, to: PlanTime) -> PlanTime {
    let (hour, minute) = (to.hour + NOON, to.minute);
    if to.hour < NOON && to < from && from.hour < NOON && (hour, minute) > (from.hour, from.minute)
    {
        PlanTime { hour, minute }
    } else {
        to
    }
}

/// Whether `value` has a time that isn't among the figures of `said`. With no
/// figures there the times were said in words, and can't be held against it.
fn has_other_times(value: &AssistantValue, said: &str) -> bool {
    let times = match value {
        AssistantValue::Hours { from, to } => vec![*from, *to],
        AssistantValue::At { at } => vec![*at],
        _ => return false,
    };
    let said = figures(said);
    let is_said = |time: &PlanTime| {
        said.iter().any(|(hour, minute)| {
            hour % NOON == time.hour % NOON && minute.unwrap_or_default() == time.minute
        })
    };
    !said.is_empty() && !times.iter().all(is_said)
}

/// The figures of `said`, each with the minutes right behind it: `9:30`, or
/// `9 30`, but not the two of "9 to 5".
fn figures(said: &str) -> Vec<(u32, Option<u32>)> {
    let said = to_ascii_digits(said);
    let mut all: Vec<(u32, Option<u32>)> = Vec::new();
    let mut rest = said.as_str();
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit()) {
        let between = &rest[..start];
        let figure = &rest[start..];
        let end = figure
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(figure.len());
        rest = &figure[end..];
        let Ok(number) = figure[..end].parse() else {
            continue;
        };
        match all.last_mut() {
            Some((_, minute @ None)) if [":", ".", " "].contains(&between) && end == 2 => {
                *minute = Some(number);
            }
            _ => all.push((number, None)),
        }
    }
    all
}

fn arranged(call: &Call) -> Option<Vec<Wanted>> {
    let on = match call.text("change")?.as_str() {
        "add" => true,
        "remove" => false,
        _ => return None,
    };
    let card = |name| Wanted::Set {
        name,
        to: switched(on),
    };
    let route = match call.text("item")?.as_str() {
        "weather" => return Some(vec![card(Name::WeatherCard)]),
        "nepse" => return Some(vec![card(Name::NepseCard)]),
        "gold" => return Some(vec![card(Name::GoldCard)]),
        "silver" => return Some(vec![card(Name::SilverCard)]),
        // What other actions call the two.
        "gold_silver" => return Some(vec![card(Name::GoldCard), card(Name::SilverCard)]),
        "forex" => return Some(vec![card(Name::ForexCard)]),
        "clocks" => return Some(vec![card(Name::ClocksCard)]),
        "phone_numbers" => "/directory".to_owned(),
        page => format!("/{page}"),
    };
    Some(vec![Wanted::Tab { route, on_bar: on }])
}

fn pinned(call: &Call) -> Option<Wanted> {
    let pin = match call.text("change").as_deref() {
        None | Some("follow") => true,
        Some("unfollow") => false,
        Some(_) => return None,
    };
    let list = match call.text("kind")?.as_str() {
        "share" => AssistantList::Shares,
        "station" => AssistantList::Stations,
        "vegetable" => AssistantList::Vegetables,
        "place" => AssistantList::Places,
        "clock" => AssistantList::Clocks,
        "currency" => AssistantList::Currencies,
        // Not a kind it is told of, but "star my rashi" sounds like one.
        "rashi" | "sign" if pin => {
            return Some(Wanted::Set {
                name: Name::Rashi,
                to: value(Name::Rashi, &call.text("item")?)?,
            });
        }
        _ => return None,
    };
    Some(Wanted::Pin {
        list,
        item: call.text("item")?,
        pin,
    })
}

/// "Until resumed" for all of them is the switch that turns them off.
fn paused(call: &Call) -> Option<Wanted> {
    let lasts = call.text("for")?;
    let (name, choice) = match (call.text("what")?.as_str(), lasts.as_str()) {
        ("all", "until_resumed") => {
            return Some(Wanted::Set {
                name: Name::Notifications,
                to: switched(false),
            });
        }
        ("all", "1d") => (Name::NotificationsPause, "day"),
        ("all", "tomorrow") => (Name::NotificationsPause, "tomorrow"),
        ("breaks", "tomorrow") => (Name::BreaksPause, "restOfDay"),
        ("breaks", "until_resumed") => (Name::BreaksPause, "untilResumed"),
        ("all", any) => (Name::NotificationsPause, short_pause(any)?),
        ("breaks", any) => (Name::BreaksPause, short_pause(any)?),
        _ => return None,
    };
    Some(Wanted::Set {
        name,
        to: chosen(choice),
    })
}

fn short_pause(lasts: &str) -> Option<&'static str> {
    match lasts {
        "30m" => Some("halfHour"),
        "1h" => Some("hour"),
        "resume" => Some("none"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use sajilo_api::rashifal::RashiSign;
    use serde_json::{Value, json};

    use super::*;

    fn call(name: &str, args: &Value) -> Call {
        Call {
            name: name.to_owned(),
            args: args.as_object().unwrap().clone(),
        }
    }

    fn set(setting: &str, value: &str, said: &str) -> Option<(AssistantValue, bool)> {
        let call = call(
            "change_setting",
            &json!({ "setting": setting, "value": value }),
        );
        let (mut wanted, check) = wanted(&call, said)?;
        match wanted.remove(0) {
            Wanted::Set { to, .. } => Some((to, check)),
            other => panic!("{other:?}"),
        }
    }

    fn hours(from: (u32, u32), to: (u32, u32)) -> AssistantValue {
        let time = |(hour, minute)| PlanTime { hour, minute };
        AssistantValue::Hours {
            from: time(from),
            to: time(to),
        }
    }

    /// Every setting the model is told of is one there is, and every one there
    /// is but the cards and pauses, which have actions of their own, is told.
    #[test]
    fn every_setting_the_model_is_told_of_is_known() {
        let tools: Vec<Value> = serde_json::from_str(super::super::asking::TOOLS).unwrap();
        let told = |tool: &str, detail: &str| {
            let tool = tools.iter().find(|each| each["name"] == tool).unwrap();
            let told = &tool["parameters"]["properties"][detail]["description"];
            told.as_str()
                .unwrap()
                .replace("; or ", "; ")
                .replace(" or ", ", ")
        };
        let settings = told("change_setting", "setting");
        let names: Vec<&str> = settings.split(", ").collect();
        assert_eq!(names.len(), 24);
        for name in names {
            assert!(setting(name).is_some(), "{name}");
        }
        let items = told("arrange_screen", "item");
        for part in items.split("; ") {
            for item in part.split_once(": ").unwrap().1.split(", ") {
                let call = call(
                    "arrange_screen",
                    &json!({ "item": item, "change": "remove" }),
                );
                let (wanted, _) = wanted(&call, "").unwrap();
                let own = crate::assistant::own::Own::default();
                let known = match &wanted[0] {
                    Wanted::Tab { .. } => !own.find(&wanted[0]).is_empty(),
                    _ => true,
                };
                assert!(known, "{item}");
            }
        }
    }

    #[test]
    fn hours_are_read_in_either_script_and_nine_to_five_is_a_day() {
        let nine_to_five = Some((hours((9, 0), (17, 0)), false));
        for value in ["09:00-17:00", "9:00-17:00", "०९:००-१७:००", "09:00-05:00"] {
            assert_eq!(set("work_hours", value, "9 to 5"), nine_to_five, "{value}");
        }
        // A night's work, and a night.
        assert_eq!(
            set("work_hours", "22:00-06:00", "10 to 6"),
            Some((hours((22, 0), (6, 0)), false))
        );
        assert_eq!(
            set("quiet_hours", "23:00-07:00", "11 pm to 7 am"),
            Some((hours((23, 0), (7, 0)), false))
        );
        for value in ["", "9", "9-9", "25:00-26:00", "09:00-17:99", "nine to five"] {
            assert_eq!(set("work_hours", value, ""), None, "{value}");
        }
    }

    #[test]
    fn a_time_nobody_said_is_to_be_checked() {
        let check = |value: &str, said: &str| set("work_hours", value, said).unwrap().1;
        assert!(check("09:05-17:00", "9 dekhi 5 samma"));
        assert!(check("09:00-18:00", "९ देखि ५ सम्म"));
        assert!(!check("09:30-17:00", "9:30 dekhi 5 samma"));
        assert!(!check("00:00-12:00", "12 dekhi 12"));
        // In words there is nothing to hold it against.
        assert!(!check("09:00-17:00", "नौ देखि पाँच"));
    }

    #[test]
    fn a_value_that_is_none_comes_to_nothing() {
        for (setting, value) in [
            ("language", "french"),
            ("accent", "transparent"),
            ("clock_format", "36h"),
            ("home_place", "Atlantis"),
            ("rashi", "cat"),
            ("eye_break", "maybe"),
            ("water_goal", "much"),
            ("lunch", "noonish"),
            ("volume", "on"),
        ] {
            assert_eq!(set(setting, value, ""), None, "{setting} {value}");
        }
        assert_eq!(
            set("accent", "light blue", ""),
            Some((chosen("himali"), false))
        );
        assert_eq!(
            set("water_goal", "8 glasses", ""),
            Some((AssistantValue::Water { ml: 2000 }, false))
        );
    }

    #[test]
    fn gold_and_silver_together_are_two_cards() {
        let both = call(
            "arrange_screen",
            &json!({ "item": "gold_silver", "change": "remove" }),
        );
        assert_eq!(wanted(&both, "").unwrap().0.len(), 2);
    }

    #[test]
    fn a_sign_that_is_followed_is_the_users_own() {
        let follow = |change: &str| {
            let args = json!({ "item": "mesh", "kind": "rashi", "change": change });
            wanted(&call("follow_item", &args), "")
        };
        let mesh = AssistantValue::Sign {
            sign: RashiSign::Mesh,
        };
        let (own, _) = follow("follow").unwrap();
        assert_eq!(
            own,
            [Wanted::Set {
                name: Name::Rashi,
                to: mesh
            }]
        );
        assert!(follow("unfollow").is_none());
    }

    #[test]
    fn a_pause_is_one_of_those_there_are() {
        let pause = |what: &str, lasts: &str| {
            let call = call("pause_reminders", &json!({ "what": what, "for": lasts }));
            wanted(&call, "").map(|(mut wanted, _)| wanted.remove(0))
        };
        let set = |name, to| Some(Wanted::Set { name, to });
        assert_eq!(
            pause("all", "until_resumed"),
            set(Name::Notifications, switched(false))
        );
        assert_eq!(
            pause("breaks", "resume"),
            set(Name::BreaksPause, chosen("none"))
        );
        assert_eq!(pause("all", "2h"), None);
        assert_eq!(pause("card", "later"), None);
    }
}
