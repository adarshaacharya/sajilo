//! Reading and changing Sajilo's own settings from the shell, when the user
//! asked for it in words. The rules are in [`crate::assistant::own`].

use std::collections::BTreeMap;

use chrono::{DateTime, Local, Utc};
use sajilo_api::assistant::AssistantSetting;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Wry};

use crate::assistant::own::{self, BREAKS_PAUSED, FOCUS_SETTINGS, Kept, Own};
use crate::commands::{bazar, focus, notify, radio, stocks, tray};
use crate::db;
use crate::prefs::NOTIFICATION_OPTIONS;

type Result<T> = std::result::Result<T, String>;

/// Tells every open page which settings changed, each with its value now.
const CHANGED: &str = "sajilo://settings-changed";

/// How Sajilo is set now, and what can be pinned as far as it is known here
/// without the internet.
pub fn look(app: &AppHandle<Wry>) -> Result<Own> {
    let mut kept = BTreeMap::new();
    for key in own::keys() {
        if let Some(value) = db::get_json(app, key)? {
            kept.insert(key.to_owned(), value);
        }
    }
    if let Some(until) = focus::paused_until(app) {
        kept.insert(BREAKS_PAUSED.to_owned(), json!(until));
    }
    Ok(Own {
        kept,
        shares: stocks::names(app),
        stations: radio::names(app),
        vegetables: bazar::vegetable_names(app),
        now: Utc::now(),
        local: Local::now().naive_local(),
    })
}

/// Makes a change, and answers with what takes it back.
pub fn change(app: &AppHandle<Wry>, setting: &AssistantSetting) -> Result<Kept> {
    let own = look(app)?;
    let kept = own.writes(setting).ok_or("That can't be changed now.")?;
    let before = own.before(&kept);
    write(app, kept)?;
    Ok(before)
}

/// Stores `kept`, and has everything that is running follow it.
pub fn write(app: &AppHandle<Wry>, kept: Kept) -> Result<()> {
    for (key, value) in &kept {
        match (key.as_str(), value) {
            (FOCUS_SETTINGS, value) => {
                let settings = value.clone().unwrap_or_else(|| json!({}));
                let settings = serde_json::from_value(settings).map_err(|e| e.to_string())?;
                focus::set_focus_settings(app.clone(), settings)?;
            }
            (BREAKS_PAUSED, until) => focus::pause_until(app, moment(until.as_ref()))?,
            (key, Some(value)) => {
                let before = notify::options(app).paused_until;
                db::set_json(app, key, value)?;
                let after = notify::options(app).paused_until;
                if key == NOTIFICATION_OPTIONS && before != after {
                    focus::follow_pause(app, before, after);
                }
            }
            (key, None) => db::delete_json(app, key)?,
        }
    }
    notify::reschedule();
    tray::refresh_tray(app.clone());
    let _ = app.emit(CHANGED, kept);
    Ok(())
}

fn moment(value: Option<&Value>) -> Option<DateTime<Utc>> {
    serde_json::from_value(value?.clone()).ok()
}
