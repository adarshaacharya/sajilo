//! The one time the app itself asks for a plate of momo: on Today, once
//! someone has opened Sajilo on [`ASK_AFTER`] different days. Either button
//! puts it away for good, and left alone it goes by itself after
//! [`SHOWN_FOR`] days of use.

use chrono::NaiveDate;
use sajilo_core::nepal_time;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Wry};

use crate::{db, prefs};

/// Days of use before asking. Days the popover was opened, not days since
/// installing: an app sitting unopened hasn't earned anything.
const ASK_AFTER: u32 = 21;
/// Days of use the card stays up when nobody answers it.
const SHOWN_FOR: u32 = 3;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct MomoAsk {
    days: u32,
    last_day: Option<NaiveDate>,
    answered: bool,
}

impl MomoAsk {
    /// Nothing left to count or show.
    fn over(&self) -> bool {
        self.answered || self.days >= ASK_AFTER + SHOWN_FOR
    }

    /// Counts `day` once. Says whether anything changed.
    fn opened(&mut self, day: NaiveDate) -> bool {
        if self.over() || self.last_day == Some(day) {
            return false;
        }
        self.days += 1;
        self.last_day = Some(day);
        true
    }

    /// The days to thank for, while the card is due.
    fn due(&self) -> Option<u32> {
        (!self.over() && self.days >= ASK_AFTER).then_some(self.days)
    }
}

fn read(app: &AppHandle<Wry>) -> Result<MomoAsk, String> {
    Ok(db::get_json(app, prefs::MOMO_ASK)?
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default())
}

fn save(app: &AppHandle<Wry>, ask: &MomoAsk) -> Result<(), String> {
    let value = serde_json::to_value(ask).map_err(|error| error.to_string())?;
    db::set_json(app, prefs::MOMO_ASK, &value)
}

/// The popover was opened. Off the main thread, so opening never waits on it.
pub fn popover_opened(app: &AppHandle<Wry>) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // A store that can't be read is not a first day: writing then would
        // start the count again, or ask someone who already said no.
        if let Ok(mut ask) = read(&app)
            && ask.opened(nepal_time::today())
        {
            let _ = save(&app, &ask);
        }
    });
}

/// How many days Sajilo has been used, while the card should show; nothing
/// otherwise, or with Settings' "asks from Sajilo" switched off.
#[tauri::command(async)]
pub fn momo_ask(app: AppHandle<Wry>) -> Option<u32> {
    if !super::notify::options(&app).sajilo_asks {
        return None;
    }
    read(&app).ok()?.due()
}

/// Either button was pressed: never again.
#[tauri::command(async)]
pub fn momo_ask_answered(app: AppHandle<Wry>) -> Result<(), String> {
    let mut ask = read(&app)?;
    ask.answered = true;
    save(&app, &ask)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(n: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 1).unwrap() + chrono::Days::new(u64::from(n))
    }

    fn used_for(days: u32) -> MomoAsk {
        let mut ask = MomoAsk::default();
        for n in 0..days {
            ask.opened(day(n));
        }
        ask
    }

    #[test]
    fn asks_on_the_twenty_first_day_of_use() {
        assert_eq!(used_for(20).due(), None);
        assert_eq!(used_for(21).due(), Some(21));
    }

    #[test]
    fn opening_twice_in_a_day_counts_once() {
        let mut ask = MomoAsk::default();
        assert!(ask.opened(day(0)));
        assert!(!ask.opened(day(0)));
        assert_eq!(ask.days, 1);
    }

    #[test]
    fn days_unopened_do_not_count() {
        let mut ask = used_for(1);
        ask.opened(day(200));
        assert_eq!(ask.days, 2);
        assert_eq!(ask.due(), None);
    }

    #[test]
    fn ignored_it_goes_by_itself_and_stays_gone() {
        assert_eq!(used_for(23).due(), Some(23));
        assert_eq!(used_for(24).due(), None);
        assert_eq!(used_for(400).due(), None);
    }

    #[test]
    fn answered_it_never_returns() {
        let mut ask = used_for(21);
        ask.answered = true;
        assert_eq!(ask.due(), None);
        assert!(!ask.opened(day(300)));
    }
}
