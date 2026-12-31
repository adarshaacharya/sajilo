//! Sajilo's own settings: how they are, and what a change to one writes.
//!
//! A request names a setting and what it should be ([`Wanted`]). Here that is
//! held against how Sajilo is set now ([`Own`]), which gives the card its
//! "from, to" ([`AssistantSetting`]), and once more after the yes, which gives
//! the values to store ([`Kept`]). Nothing here reads or writes anything
//! itself; `commands::own_settings` does.
//!
//! A new setting is a name in [`AssistantSettingName`], how it reads in
//! [`Own::value`], and what it writes in [`Own::with`]. The compiler asks for
//! each.

use std::collections::BTreeMap;

use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use sajilo_api::assistant::{
    AssistantList, AssistantSetting, AssistantSettingName as Name, AssistantTabPlace,
    AssistantValue,
};
use sajilo_api::rashifal::RashiSign;
use sajilo_core::called::called;
use sajilo_core::focus::{self, FocusSettings, FocusState, PauseChoice, TimedRule};
use sajilo_core::notify::{NotificationOptions, PauseFor, pause_end};
use sajilo_core::places;
use sajilo_core::tabs::{Group, TABS, Tabs};
use sajilo_core::world_places::places_called;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::prefs;

pub const THEME: &str = "theme";
pub const TEXT_SIZE: &str = "textSize";
pub const ACCENT: &str = "accent";
pub const NEPSE_CARD: &str = "nepseCardEnabled";
pub const GOLD_CARD: &str = "goldCardEnabled";
pub const SILVER_CARD: &str = "silverCardEnabled";
pub const CLOCKS_ENABLED: &str = "clocksEnabled";
pub const CLOCKS: &str = "clocks";
pub const TAB_BAR: &str = "tabBar";
pub const MORE_ORDER: &str = "moreOrder";
pub const FOCUS_SETTINGS: &str = "focus.settings.v1";
/// Until when breaks are paused. Not a stored setting of its own: it lives in
/// the break tracker, which `commands::own_settings` asks for it.
pub const BREAKS_PAUSED: &str = "breaksPausedUntil";

/// The station that played last, by its slug; see `audio.ts`.
pub const LAST_STATION: &str = "radioLast";
/// See `stopwatch.ts`.
pub const STOPWATCH: &str = "stopwatch.v1";

/// Everything [`Own`] reads, the switches of the tabs apart.
const KEYS: [&str; 26] = [
    THEME,
    prefs::LANGUAGE,
    prefs::NUMERAL_STYLE,
    TEXT_SIZE,
    ACCENT,
    prefs::CLOCK_24H,
    prefs::WEATHER_LOCATION,
    prefs::WEATHER_PINS,
    prefs::SELECTED_RASHI,
    prefs::WEATHER_ENABLED,
    prefs::FOREX_ENABLED,
    prefs::FOREX_FAVOURITES,
    prefs::STOCK_WATCHLIST,
    prefs::RADIO_FAVOURITES,
    prefs::VEGETABLE_FAVOURITES,
    prefs::NOTIFICATION_OPTIONS,
    NEPSE_CARD,
    GOLD_CARD,
    SILVER_CARD,
    CLOCKS_ENABLED,
    CLOCKS,
    TAB_BAR,
    MORE_ORDER,
    FOCUS_SETTINGS,
    LAST_STATION,
    STOPWATCH,
];

/// The rates the forex card can show, as `FOREX_OPTIONS` in the pages.
const CURRENCIES: [&str; 10] = [
    "USD", "AUD", "GBP", "EUR", "JPY", "INR", "CNY", "SAR", "QAR", "SGD",
];
const DEFAULT_CURRENCIES: [&str; 5] = ["USD", "AUD", "GBP", "EUR", "JPY"];
/// As `WATCHLIST_LIMIT` in the pages.
const MOST_SHARES: usize = 12;

/// Every key to read before a request can be held against the settings.
pub fn keys() -> impl Iterator<Item = &'static str> {
    KEYS.into_iter().chain(TABS.map(|(_, switch)| switch))
}

/// What to store under each key; `None` where nothing was stored.
pub type Kept = BTreeMap<String, Option<Value>>;

/// A setting and what it should be, as it was asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Wanted {
    /// Switched on, one that also has a time or hours keeps those it had.
    Set {
        name: Name,
        to: AssistantValue,
    },
    Tab {
        route: String,
        on_bar: bool,
    },
    Pin {
        list: AssistantList,
        /// As it was asked for.
        item: String,
        pin: bool,
    },
}

/// Something that can be pinned, and what it goes by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub id: String,
    /// The first is what it is shown as.
    pub names: Vec<String>,
}

/// How Sajilo is set now.
#[derive(Debug, Clone, Default)]
pub struct Own {
    pub kept: BTreeMap<String, Value>,
    pub shares: Vec<Named>,
    pub stations: Vec<Named>,
    pub vegetables: Vec<Named>,
    pub now: DateTime<Utc>,
    /// The same moment on the computer's own clock.
    pub local: NaiveDateTime,
}

/// What a wanted setting comes to.
#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    Change(AssistantSetting),
    /// It is so already.
    Already(AssistantSetting),
}

impl Own {
    fn get<T: DeserializeOwned>(&self, key: &str) -> Option<T> {
        serde_json::from_value(self.kept.get(key)?.clone()).ok()
    }

    fn choice(&self, key: &str, otherwise: &str) -> AssistantValue {
        AssistantValue::Choice {
            choice: self.get(key).unwrap_or_else(|| otherwise.to_owned()),
        }
    }

    fn switch(&self, key: &str) -> AssistantValue {
        switched(self.get(key).unwrap_or(true))
    }

    fn focus(&self) -> FocusSettings {
        self.get(FOCUS_SETTINGS).unwrap_or_default()
    }

    fn notifications(&self) -> NotificationOptions {
        self.get(prefs::NOTIFICATION_OPTIONS).unwrap_or_default()
    }

    /// The station that played last.
    pub fn last_station(&self) -> Option<String> {
        self.get(LAST_STATION)
    }

    /// Whether the stopwatch runs, or has time on it.
    pub fn has_timed(&self) -> bool {
        self.kept.get(STOPWATCH).is_some_and(|watch| {
            watch["startedAt"].is_number() || watch["banked"].as_f64().is_some_and(|ms| ms > 0.0)
        })
    }

    /// The home place first, and always at least that.
    fn places(&self) -> Vec<String> {
        self.get(prefs::WEATHER_PINS)
            .filter(|pins: &Vec<String>| !pins.is_empty())
            .unwrap_or_else(|| {
                let home: Option<String> = self.get(prefs::WEATHER_LOCATION);
                vec![home.unwrap_or_else(|| places::DEFAULT_PLACE.to_owned())]
            })
    }

    fn tabs(&self) -> Tabs {
        let more: Vec<String> = self.get(MORE_ORDER).unwrap_or_default();
        Tabs::arranged(self.get(TAB_BAR), &more, |route| {
            TABS.iter()
                .any(|(tab, switch)| *tab == route && self.get(switch) == Some(false))
        })
    }

    /// Until when a pause lasts, where there is one now.
    fn pause(&self, until: Option<DateTime<Utc>>) -> AssistantValue {
        chosen(if until.is_some_and(|until| until > self.now) {
            "paused"
        } else {
            "none"
        })
    }

    /// How a setting is now. `None` while nothing was ever chosen.
    fn value(&self, name: Name) -> Option<AssistantValue> {
        let (focus, options) = (self.focus(), self.notifications());
        Some(match name {
            Name::Theme => self.choice(THEME, "system"),
            Name::Language => self.choice(prefs::LANGUAGE, "en"),
            Name::Numerals => self.choice(prefs::NUMERAL_STYLE, "devanagari"),
            Name::TextSize => self.choice(TEXT_SIZE, "default"),
            Name::Accent => self.choice(ACCENT, "marigold"),
            Name::Clock => chosen(if self.get(prefs::CLOCK_24H) == Some(true) {
                "24h"
            } else {
                "12h"
            }),
            Name::HomePlace => place(self.places().first()?)?,
            Name::Rashi => AssistantValue::Sign {
                sign: self.get(prefs::SELECTED_RASHI)?,
            },
            Name::WorkHours => AssistantValue::Hours {
                from: focus.start_work_at,
                to: focus.stop_work_at,
            },
            Name::QuietHours if options.quiet.enabled => AssistantValue::Hours {
                from: options.quiet.from,
                to: options.quiet.to,
            },
            Name::QuietHours => switched(false),
            Name::EyeBreak => switched(focus.eyes.enabled),
            Name::StandBreak => switched(focus.move_break.enabled),
            Name::WaterBreak => switched(focus.water.enabled),
            Name::WaterGoal => AssistantValue::Water {
                ml: focus.water_goal_ml,
            },
            Name::Breakfast => at(focus.routine.breakfast),
            Name::Lunch => at(focus.routine.lunch),
            Name::Dinner => at(focus.routine.dinner),
            Name::Bedtime => at(focus.routine.bedtime),
            Name::Notifications => switched(!options.all_off),
            Name::NotificationsPause => self.pause(options.paused_until),
            Name::BreaksPause => self.pause(self.get(BREAKS_PAUSED)),
            Name::HolidayReminder => switched(options.eve_of_public_holiday),
            Name::FestivalReminder => switched(options.eve_of_festival),
            Name::IpoReminder => switched(options.ipo_closing_day),
            Name::RashifalReminder => switched(options.daily_rashifal),
            Name::QuizReminder => switched(options.daily_quiz),
            Name::WeatherCard => self.switch(prefs::WEATHER_ENABLED),
            Name::NepseCard => self.switch(NEPSE_CARD),
            Name::GoldCard => self.switch(GOLD_CARD),
            Name::SilverCard => self.switch(SILVER_CARD),
            Name::ForexCard => self.switch(prefs::FOREX_ENABLED),
            // Off to begin with; a city picked before there was a switch
            // turned it on.
            Name::ClocksCard => switched(self.get(CLOCKS_ENABLED).unwrap_or_else(|| {
                self.get(CLOCKS)
                    .is_some_and(|zones: Vec<String>| !zones.is_empty())
            })),
        })
    }

    /// What to store so that `name` is `to`. `None` where that is nothing it
    /// can be.
    fn with(&self, name: Name, to: &AssistantValue) -> Option<Kept> {
        match name {
            Name::Theme => word(THEME, to, &["system", "light", "dark"]),
            Name::Language => word(prefs::LANGUAGE, to, &["ne", "en"]),
            Name::Numerals => word(prefs::NUMERAL_STYLE, to, &["devanagari", "latin"]),
            Name::TextSize => word(TEXT_SIZE, to, &["small", "default", "large"]),
            Name::Accent => word(ACCENT, to, &ACCENTS.map(|(accent, _)| accent)),
            Name::Clock => match to {
                AssistantValue::Choice { choice } => {
                    Some(one(prefs::CLOCK_24H, json!(choice == "24h")))
                }
                _ => None,
            },
            Name::HomePlace => {
                let AssistantValue::Place { id, .. } = to else {
                    return None;
                };
                let mut pins = self.places();
                pins.retain(|pin| pin != id);
                pins.insert(0, id.clone());
                Some(with_places(&pins))
            }
            Name::Rashi => match to {
                AssistantValue::Sign { sign } => Some(one(prefs::SELECTED_RASHI, json!(sign))),
                _ => None,
            },
            Name::WorkHours
            | Name::EyeBreak
            | Name::StandBreak
            | Name::WaterBreak
            | Name::WaterGoal
            | Name::Breakfast
            | Name::Lunch
            | Name::Dinner
            | Name::Bedtime => with_focus(self.focus(), name, to),
            Name::QuietHours
            | Name::Notifications
            | Name::NotificationsPause
            | Name::HolidayReminder
            | Name::FestivalReminder
            | Name::IpoReminder
            | Name::RashifalReminder
            | Name::QuizReminder => with_notifications(self.notifications(), name, to, self.now),
            Name::BreaksPause => {
                let AssistantValue::Choice { choice } = to else {
                    return None;
                };
                let choice = match choice.as_str() {
                    "halfHour" => PauseChoice::HalfHour,
                    "hour" => PauseChoice::Hour,
                    "restOfDay" => PauseChoice::RestOfDay,
                    "untilResumed" => PauseChoice::UntilResumed,
                    "none" => PauseChoice::Resume,
                    _ => return None,
                };
                let mut state = FocusState::default();
                focus::pause(&mut state, choice, self.now, self.local);
                Some(one(BREAKS_PAUSED, json!(state.paused_until)))
            }
            Name::WeatherCard => switch(prefs::WEATHER_ENABLED, to),
            Name::NepseCard => switch(NEPSE_CARD, to),
            Name::GoldCard => switch(GOLD_CARD, to),
            Name::SilverCard => switch(SILVER_CARD, to),
            Name::ForexCard => switch(prefs::FOREX_ENABLED, to),
            Name::ClocksCard => switch(CLOCKS_ENABLED, to),
        }
    }

    /// What `wanted` would change. Several where several things go by a name;
    /// none where there is no such thing, or no room for it.
    pub fn find(&self, wanted: &Wanted) -> Vec<Found> {
        match wanted {
            // Resumed means switched on again, where they are off altogether.
            Wanted::Set {
                name: Name::NotificationsPause,
                to: AssistantValue::Choice { choice },
            } if choice == "none" && self.notifications().all_off => self
                .set(Name::Notifications, &switched(true))
                .into_iter()
                .collect(),
            Wanted::Set { name, to } => self.set(*name, to).into_iter().collect(),
            Wanted::Tab { route, on_bar } => self.move_tab(route, *on_bar).into_iter().collect(),
            Wanted::Pin { list, item, pin } => self
                .called(*list, item)
                .into_iter()
                .filter_map(|(id, name)| self.pin(*list, id, name, *pin))
                .collect(),
        }
    }

    fn set(&self, name: Name, to: &AssistantValue) -> Option<Found> {
        let from = self.value(name);
        // As it would read afterwards: "on" gives the hours it comes back
        // with, and a goal is rounded to what the page has.
        let mut after = self.clone();
        after.take(self.with(name, to)?);
        let to = match to {
            // Read back it would only be "paused".
            AssistantValue::Choice { .. } => to.clone(),
            _ => after.value(name)?,
        };
        let same = from.as_ref() == Some(&to);
        let setting = AssistantSetting::Set { name, from, to };
        Some(if same {
            Found::Already(setting)
        } else {
            Found::Change(setting)
        })
    }

    fn take(&mut self, kept: Kept) {
        for (key, value) in kept {
            match value {
                Some(value) => self.kept.insert(key, value),
                None => self.kept.remove(&key),
            };
        }
    }

    /// Off the bar means under More; from there, or where More can't have it,
    /// it is hidden.
    fn move_tab(&self, route: &str, on_bar: bool) -> Option<Found> {
        let tabs = self.tabs();
        let from = tabs.group_of(route)?;
        let ways: &[Group] = match (on_bar, from) {
            (true, _) => &[Group::Bar],
            (false, Group::Bar) => &[Group::More, Group::Hidden],
            (false, _) => &[Group::Hidden],
        };
        let tab = |to, pushed| AssistantSetting::Tab {
            route: route.to_owned(),
            from: tab_place(from),
            to: tab_place(to),
            pushed,
        };
        if ways.contains(&from) {
            return Some(Found::Already(tab(from, None)));
        }
        ways.iter().find_map(|to| {
            let next = tabs.with(route, *to)?;
            let pushed = tabs
                .bar
                .iter()
                .find(|other| other.as_str() != route && next.group_of(other) == Some(Group::More));
            Some(Found::Change(tab(*to, pushed.cloned())))
        })
    }

    pub fn list(&self, list: AssistantList) -> Vec<String> {
        match list {
            AssistantList::Places => self.places(),
            AssistantList::Currencies => self
                .get(prefs::FOREX_FAVOURITES)
                .unwrap_or_else(|| DEFAULT_CURRENCIES.map(str::to_owned).to_vec()),
            _ => self.get(list_key(list)).unwrap_or_default(),
        }
    }

    /// The things `item` can mean, by what they are stored as and are shown as.
    pub fn called(&self, list: AssistantList, item: &str) -> Vec<(String, String)> {
        let of = |all: &[Named]| -> Vec<(String, String)> {
            let names: Vec<(&Named, &String)> = all
                .iter()
                .flat_map(|named| {
                    let id = std::iter::once(&named.id);
                    id.chain(&named.names).map(move |name| (named, name))
                })
                .collect();
            let mut found: Vec<(String, String)> = Vec::new();
            for (named, _) in called(&names, |(_, name)| name, item) {
                if !found.iter().any(|(id, _)| *id == named.id) {
                    let shown = named.names.first().unwrap_or(&named.id);
                    found.push((named.id.clone(), shown.clone()));
                }
            }
            found
        };
        match list {
            AssistantList::Shares => of(&self.shares),
            AssistantList::Stations => of(&self.stations),
            AssistantList::Vegetables => of(&self.vegetables),
            AssistantList::Places => places::called(item)
                .map(|place| (place.id.clone(), place.name.clone()))
                .into_iter()
                .collect(),
            AssistantList::Clocks => places_called(item)
                .into_iter()
                .map(|place| (place.time_zone, place.name))
                .collect(),
            AssistantList::Currencies => CURRENCIES
                .into_iter()
                .filter(|code| code.eq_ignore_ascii_case(item))
                .map(|code| (code.to_owned(), code.to_owned()))
                .collect(),
        }
    }

    fn pin(&self, list: AssistantList, id: String, name: String, pin: bool) -> Option<Found> {
        let pinned = self.list(list);
        let is = pinned.iter().any(|item| item.eq_ignore_ascii_case(&id));
        let full = list == AssistantList::Shares && pinned.len() >= MOST_SHARES;
        // The weather always has one place.
        let last = list == AssistantList::Places && pinned.len() == 1;
        if is != pin && ((pin && full) || (!pin && last)) {
            return None;
        }
        let setting = AssistantSetting::Pin {
            list,
            id,
            name,
            pin,
        };
        Some(if is == pin {
            Found::Already(setting)
        } else {
            Found::Change(setting)
        })
    }

    /// What to store for a change the user said yes to. `None` where it isn't
    /// possible, or no longer.
    pub fn writes(&self, setting: &AssistantSetting) -> Option<Kept> {
        match setting {
            AssistantSetting::Set { name, to, .. } => self.with(*name, to),
            AssistantSetting::Tab { route, to, .. } => {
                let to = match to {
                    AssistantTabPlace::Bar => Group::Bar,
                    AssistantTabPlace::More => Group::More,
                    AssistantTabPlace::Hidden => Group::Hidden,
                };
                let next = self.tabs().with(route, to)?;
                let mut kept = one(TAB_BAR, json!(next.bar));
                kept.insert(MORE_ORDER.to_owned(), Some(json!(next.more)));
                for (tab, switch) in TABS {
                    let shown = next.group_of(tab) != Some(Group::Hidden);
                    kept.insert(switch.to_owned(), Some(json!(shown)));
                }
                Some(kept)
            }
            AssistantSetting::Pin { list, id, pin, .. } => {
                let mut pinned = self.list(*list);
                pinned.retain(|item| !item.eq_ignore_ascii_case(id));
                if *pin {
                    pinned.push(id.clone());
                }
                Some(match list {
                    AssistantList::Places if pinned.is_empty() => return None,
                    AssistantList::Places => with_places(&pinned),
                    _ => one(list_key(*list), json!(pinned)),
                })
            }
        }
    }

    /// How the keys of `kept` are now, to put them back.
    pub fn before(&self, kept: &Kept) -> Kept {
        kept.keys()
            .map(|key| (key.clone(), self.kept.get(key).cloned()))
            .collect()
    }
}

/// The accents, each with the colour someone would call it.
pub const ACCENTS: [(&str, &[&str]); 9] = [
    ("marigold", &["yellow", "orange", "gold"]),
    ("himali", &["blue"]),
    ("chandi", &["grey", "gray", "silver"]),
    ("phewa", &["teal", "cyan", "turquoise"]),
    ("ilam", &["green"]),
    ("makhamali", &["purple", "violet"]),
    ("kamal", &["pink"]),
    ("dhaka", &["red"]),
    ("rudraksha", &["brown"]),
];

const fn list_key(list: AssistantList) -> &'static str {
    match list {
        AssistantList::Shares => prefs::STOCK_WATCHLIST,
        AssistantList::Stations => prefs::RADIO_FAVOURITES,
        AssistantList::Vegetables => prefs::VEGETABLE_FAVOURITES,
        AssistantList::Places => prefs::WEATHER_PINS,
        AssistantList::Clocks => CLOCKS,
        AssistantList::Currencies => prefs::FOREX_FAVOURITES,
    }
}

const fn tab_place(group: Group) -> AssistantTabPlace {
    match group {
        Group::Bar => AssistantTabPlace::Bar,
        Group::More => AssistantTabPlace::More,
        Group::Hidden => AssistantTabPlace::Hidden,
    }
}

pub const fn switched(on: bool) -> AssistantValue {
    AssistantValue::Switch { on }
}

pub fn chosen(choice: &str) -> AssistantValue {
    AssistantValue::Choice {
        choice: choice.to_owned(),
    }
}

const fn at(rule: TimedRule) -> AssistantValue {
    if rule.enabled {
        AssistantValue::At { at: rule.at }
    } else {
        switched(false)
    }
}

pub fn place(id: &str) -> Option<AssistantValue> {
    places::find(id).map(|place| AssistantValue::Place {
        id: place.id.clone(),
        name: place.name.clone(),
        name_ne: place.name_ne.clone(),
    })
}

fn one(key: &str, value: Value) -> Kept {
    let value = (!value.is_null()).then_some(value);
    Kept::from([(key.to_owned(), value)])
}

fn as_one(key: &str, value: &impl Serialize) -> Option<Kept> {
    Some(one(key, serde_json::to_value(value).ok()?))
}

fn word(key: &str, to: &AssistantValue, words: &[&str]) -> Option<Kept> {
    match to {
        AssistantValue::Choice { choice } if words.contains(&choice.as_str()) => {
            Some(one(key, json!(choice)))
        }
        _ => None,
    }
}

fn switch(key: &str, to: &AssistantValue) -> Option<Kept> {
    match to {
        AssistantValue::Switch { on } => Some(one(key, json!(on))),
        _ => None,
    }
}

/// The home place is kept twice: some of Sajilo knows nothing of pins.
fn with_places(pins: &[String]) -> Kept {
    let mut kept = one(prefs::WEATHER_PINS, json!(pins));
    kept.insert(
        prefs::WEATHER_LOCATION.to_owned(),
        pins.first().map(|home| json!(home)),
    );
    kept
}

fn with_focus(mut focus: FocusSettings, name: Name, to: &AssistantValue) -> Option<Kept> {
    match (name, to) {
        (Name::WorkHours, AssistantValue::Hours { from, to }) => {
            (focus.start_work_at, focus.stop_work_at) = (*from, *to);
        }
        (Name::WaterGoal, AssistantValue::Water { ml }) => focus.water_goal_ml = *ml,
        (Name::EyeBreak, AssistantValue::Switch { on }) => focus.eyes.enabled = *on,
        (Name::StandBreak, AssistantValue::Switch { on }) => focus.move_break.enabled = *on,
        (Name::WaterBreak, AssistantValue::Switch { on }) => focus.water.enabled = *on,
        (Name::Breakfast | Name::Lunch | Name::Dinner | Name::Bedtime, _) => {
            let rule = match name {
                Name::Breakfast => &mut focus.routine.breakfast,
                Name::Lunch => &mut focus.routine.lunch,
                Name::Dinner => &mut focus.routine.dinner,
                _ => &mut focus.routine.bedtime,
            };
            match to {
                AssistantValue::Switch { on } => rule.enabled = *on,
                AssistantValue::At { at } => {
                    *rule = TimedRule {
                        enabled: true,
                        at: *at,
                    }
                }
                _ => return None,
            }
        }
        _ => return None,
    }
    as_one(FOCUS_SETTINGS, &focus.normalised())
}

fn with_notifications(
    mut options: NotificationOptions,
    name: Name,
    to: &AssistantValue,
    now: DateTime<Utc>,
) -> Option<Kept> {
    match (name, to) {
        (Name::QuietHours, AssistantValue::Hours { from, to }) => {
            options.quiet.enabled = true;
            (options.quiet.from, options.quiet.to) = (*from, *to);
        }
        (Name::QuietHours, AssistantValue::Switch { on }) => options.quiet.enabled = *on,
        (Name::Notifications, AssistantValue::Switch { on }) => options.all_off = !*on,
        (Name::NotificationsPause, AssistantValue::Choice { choice }) => {
            options.paused_until = match choice.as_str() {
                "halfHour" => Some(now + Duration::minutes(30)),
                "hour" => Some(pause_end(PauseFor::OneHour, now)),
                "day" => Some(pause_end(PauseFor::OneDay, now)),
                "tomorrow" => Some(pause_end(PauseFor::UntilTomorrow, now)),
                "none" => None,
                _ => return None,
            };
        }
        (_, AssistantValue::Switch { on }) => {
            *match name {
                Name::HolidayReminder => &mut options.eve_of_public_holiday,
                Name::FestivalReminder => &mut options.eve_of_festival,
                Name::IpoReminder => &mut options.ipo_closing_day,
                Name::RashifalReminder => &mut options.daily_rashifal,
                Name::QuizReminder => &mut options.daily_quiz,
                _ => return None,
            } = *on;
        }
        _ => return None,
    }
    as_one(prefs::NOTIFICATION_OPTIONS, &options)
}

/// A sign by the word it is saved as.
pub fn sign(word: &str) -> Option<RashiSign> {
    serde_json::from_value(json!(word)).ok()
}

#[cfg(test)]
mod tests {
    use sajilo_core::planner::PlanTime;

    use super::*;

    const fn clock(hour: u32) -> PlanTime {
        PlanTime { hour, minute: 0 }
    }

    fn set(name: Name, to: AssistantValue) -> Wanted {
        Wanted::Set { name, to }
    }

    fn named(id: &str, names: &[&str]) -> Named {
        Named {
            id: id.to_owned(),
            names: names.iter().map(|&name| name.to_owned()).collect(),
        }
    }

    /// Every setting there is, with something it can be.
    fn every() -> Vec<Wanted> {
        let hours = |from, to| AssistantValue::Hours {
            from: clock(from),
            to: clock(to),
        };
        let mut all = vec![
            set(Name::Theme, chosen("dark")),
            set(Name::Language, chosen("ne")),
            set(Name::Numerals, chosen("latin")),
            set(Name::TextSize, chosen("large")),
            set(Name::Accent, chosen("himali")),
            set(Name::Clock, chosen("24h")),
            set(Name::HomePlace, place("pokhara").unwrap()),
            set(
                Name::Rashi,
                AssistantValue::Sign {
                    sign: RashiSign::Mesh,
                },
            ),
            set(Name::WorkHours, hours(10, 17)),
            set(Name::QuietHours, hours(23, 6)),
            set(Name::QuietHours, switched(false)),
            set(Name::WaterGoal, AssistantValue::Water { ml: 3000 }),
            set(Name::NotificationsPause, chosen("hour")),
            set(Name::BreaksPause, chosen("restOfDay")),
            set(Name::ClocksCard, switched(true)),
            Wanted::Tab {
                route: "/radio".to_owned(),
                on_bar: true,
            },
            // The bar this makes was once the default.
            Wanted::Tab {
                route: "/notes".to_owned(),
                on_bar: true,
            },
            Wanted::Tab {
                route: "/games".to_owned(),
                on_bar: false,
            },
            Wanted::Tab {
                route: "/jobs".to_owned(),
                on_bar: false,
            },
        ];
        for name in [Name::Breakfast, Name::Lunch, Name::Dinner, Name::Bedtime] {
            all.push(set(name, AssistantValue::At { at: clock(9) }));
            all.push(set(name, switched(true)));
        }
        for name in [
            Name::EyeBreak,
            Name::StandBreak,
            Name::WaterBreak,
            Name::Notifications,
            Name::HolidayReminder,
            Name::FestivalReminder,
            Name::IpoReminder,
            Name::RashifalReminder,
            Name::QuizReminder,
            Name::WeatherCard,
            Name::NepseCard,
            Name::GoldCard,
            Name::SilverCard,
            Name::ForexCard,
        ] {
            all.push(set(name, switched(false)));
        }
        for (list, item) in [
            (AssistantList::Shares, "nabil"),
            (AssistantList::Stations, "Radio Kantipur"),
            (AssistantList::Vegetables, "tomato"),
            (AssistantList::Places, "Pokhara"),
            (AssistantList::Clocks, "Tokyo"),
            (AssistantList::Currencies, "qar"),
        ] {
            all.push(Wanted::Pin {
                list,
                item: item.to_owned(),
                pin: true,
            });
        }
        all
    }

    fn fresh() -> Own {
        Own {
            shares: vec![named("NABIL", &["NABIL", "Nabil Bank Limited"])],
            stations: vec![
                named("radio-kantipur", &["Radio Kantipur"]),
                named("ujyaalo", &["Ujyaalo FM"]),
            ],
            vegetables: vec![named("गोलभेडा ठूलो", &["गोलभेडा ठूलो", "Tomato"])],
            now: DateTime::from_timestamp(1_800_000_000, 0).unwrap(),
            ..Own::default()
        }
    }

    fn change(own: &Own, wanted: &Wanted) -> AssistantSetting {
        match own.find(wanted).as_slice() {
            [Found::Change(setting)] => setting.clone(),
            other => panic!("{wanted:?} came to {other:?}"),
        }
    }

    /// Shown, said yes to, and there: then it is so already. And taken back,
    /// all is as it was.
    #[test]
    fn a_change_is_made_and_taken_back() {
        for wanted in every() {
            let own = fresh();
            let setting = change(&own, &wanted);
            let kept = own.writes(&setting).expect("it was offered");
            let before = own.before(&kept);

            let mut after = own.clone();
            after.take(kept);
            // From the bar it went under More, and once more would hide it.
            let hides = matches!(&wanted, Wanted::Tab { route, .. } if route == "/games");
            // One pause can follow another.
            let pauses = matches!(
                wanted,
                Wanted::Set {
                    name: Name::NotificationsPause | Name::BreaksPause,
                    ..
                }
            );
            if !hides && !pauses {
                assert!(
                    matches!(after.find(&wanted).as_slice(), [Found::Already(_)]),
                    "{wanted:?} should be so now"
                );
            }
            assert_ne!(after.kept, own.kept, "{wanted:?}");
            after.take(before);
            assert_eq!(after.kept, own.kept, "{wanted:?}");
        }
    }

    #[test]
    fn the_card_says_what_it_was_and_what_else_moves() {
        let own = fresh();
        assert_eq!(
            change(&own, &set(Name::Theme, chosen("light"))),
            AssistantSetting::Set {
                name: Name::Theme,
                from: Some(chosen("system")),
                to: chosen("light"),
            }
        );
        let radio = Wanted::Tab {
            route: "/radio".to_owned(),
            on_bar: true,
        };
        assert_eq!(
            change(&own, &radio),
            AssistantSetting::Tab {
                route: "/radio".to_owned(),
                from: AssistantTabPlace::More,
                to: AssistantTabPlace::Bar,
                pushed: Some("/games".to_owned()),
            }
        );
        // Nobody chose a sign yet, and none is made up.
        let sign = AssistantValue::Sign {
            sign: RashiSign::Mesh,
        };
        assert!(matches!(
            change(&own, &set(Name::Rashi, sign)),
            AssistantSetting::Set { from: None, .. }
        ));
    }

    /// Switched off and on again, a time is the one that was there.
    #[test]
    fn switching_on_keeps_the_time() {
        let mut own = fresh();
        for (to, reads) in [
            (switched(false), switched(false)),
            (
                switched(true),
                AssistantValue::Hours {
                    from: clock(21),
                    to: clock(7),
                },
            ),
        ] {
            let setting = change(&own, &set(Name::QuietHours, to));
            assert!(matches!(&setting, AssistantSetting::Set { to, .. } if *to == reads));
            let kept = own.writes(&setting).unwrap();
            own.take(kept);
        }
    }

    #[test]
    fn one_setting_leaves_the_others_of_its_page_alone() {
        let mut own = fresh();
        for wanted in [
            set(Name::WaterBreak, switched(false)),
            set(Name::WaterGoal, AssistantValue::Water { ml: 3000 }),
        ] {
            let kept = own.writes(&change(&own, &wanted)).unwrap();
            own.take(kept);
        }
        let focus = own.focus();
        assert!(!focus.water.enabled);
        assert_eq!(focus.water_goal_ml, 3000);
        assert!(focus.eyes.enabled);
    }

    #[test]
    fn what_there_is_none_of_or_no_room_for_is_not_offered() {
        let mut own = fresh();
        let pin = |list, item: &str, pin| Wanted::Pin {
            list,
            item: item.to_owned(),
            pin,
        };
        for wanted in [
            set(Name::Theme, chosen("purple")),
            set(Name::Theme, switched(true)),
            set(Name::Rashi, chosen("mesh")),
            pin(AssistantList::Stations, "Radio Nowhere", true),
            pin(AssistantList::Currencies, "XYZ", true),
            // The weather always has one place.
            pin(AssistantList::Places, "Kathmandu", false),
            Wanted::Tab {
                route: "/bank".to_owned(),
                on_bar: true,
            },
        ] {
            assert_eq!(own.find(&wanted), [], "{wanted:?}");
        }
        let full: Vec<String> = (0..MOST_SHARES).map(|n| format!("S{n}")).collect();
        own.kept
            .insert(prefs::STOCK_WATCHLIST.to_owned(), json!(full));
        assert_eq!(own.find(&pin(AssistantList::Shares, "NABIL", true)), []);
    }

    #[test]
    fn two_of_a_name_are_asked_about() {
        let mut own = fresh();
        own.stations = vec![
            named("a", &["Radio Nepal"]),
            named("b", &["Radio Nepal Pokhara"]),
            named("c", &["Ujyaalo FM"]),
        ];
        let find = |item: &str| {
            own.find(&Wanted::Pin {
                list: AssistantList::Stations,
                item: item.to_owned(),
                pin: true,
            })
            .len()
        };
        assert_eq!(find("radio nepal"), 1, "exactly its name");
        assert_eq!(find("nepal"), 2);
        assert_eq!(find("उज्यालो"), 1);
    }

    #[test]
    fn resuming_switches_them_on_where_they_are_off() {
        let mut own = fresh();
        let off = change(&own, &set(Name::Notifications, switched(false)));
        let kept = own.writes(&off).unwrap();
        own.take(kept);
        assert!(matches!(
            change(&own, &set(Name::NotificationsPause, chosen("none"))),
            AssistantSetting::Set {
                name: Name::Notifications,
                ..
            }
        ));
    }

    /// The pages keep these for themselves; see `settings-context.tsx`.
    #[test]
    fn the_pages_know_the_same_ones() {
        let pages = include_str!("../../../src/shared/context/settings-context.tsx");
        for (accent, _) in ACCENTS {
            assert!(pages.contains(&format!("\"{accent}\"")), "{accent}");
        }
        assert!(pages.contains(&format!("FOREX_OPTIONS = {CURRENCIES:?}")));
        assert!(pages.contains(&format!("forexFavourites: {DEFAULT_CURRENCIES:?}")));
        let shares = include_str!("../../../src/features/bazar/_lib/watchlist.ts");
        assert!(shares.contains(&format!("WATCHLIST_LIMIT = {MOST_SHARES};")));
    }
}
