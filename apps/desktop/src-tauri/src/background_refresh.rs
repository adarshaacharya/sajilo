//! Keeps enabled remote modules warm while Sajilo lives in the tray.
//!
//! Screens still own presentation and manual refresh. This scheduler only
//! asks each feed for its current value; `Feed` applies that source's own
//! refetch interval, so an hourly wake does not scrape slow-changing sources
//! such as fuel or the radio directory every hour.

use std::time::Duration;

use tauri::{AppHandle, Emitter, Wry};

use crate::{commands, db, prefs};

const INITIAL_DELAY: Duration = Duration::from_secs(15);
const REFRESH_INTERVAL: Duration = Duration::from_secs(60 * 60);
const REFRESHED_EVENT: &str = "sajilo://feeds-refreshed";

/// Module toggles default to on: a missing preference is a module nobody switched off.
pub(crate) fn enabled(app: &AppHandle<Wry>, key: &str) -> bool {
    db::get_json(app, key)
        .ok()
        .flatten()
        .and_then(|value| value.as_bool())
        .unwrap_or(true)
}

async fn refresh(app: &AppHandle<Wry>) {
    // Config first: a kill switch or a moved source published since the last
    // cycle should apply to the fetches below. Usually a 304, or skipped
    // until its own schedule comes round.
    crate::remote_config::refresh(app, false).await;
    commands::assistant::look_for_updates();

    let news_enabled = enabled(app, prefs::NEWS_ENABLED);
    let weather_enabled = enabled(app, prefs::WEATHER_ENABLED);
    let forex_enabled = enabled(app, prefs::FOREX_ENABLED);
    let bazar_enabled = enabled(app, prefs::BAZAR_ENABLED);
    let rashifal_enabled = enabled(app, prefs::RASHIFAL_ENABLED);
    let radio_enabled = enabled(app, prefs::RADIO_ENABLED);
    let jobs_enabled = enabled(app, prefs::JOBS_ENABLED);

    let news_app = app.clone();
    let weather_app = app.clone();
    let forex_app = app.clone();
    let bazar_app = app.clone();
    let stocks_app = app.clone();
    let rashifal_app = app.clone();
    let radio_app = app.clone();
    let jobs_app = app.clone();
    let electricity_app = app.clone();
    let bills_enabled = enabled(app, prefs::BILLS_ENABLED);
    let telemetry_app = app.clone();

    tokio::join!(
        async move {
            if news_enabled {
                commands::news::get_news(news_app, Some(false)).await;
            }
        },
        async move {
            if weather_enabled {
                commands::weather::get_weather(weather_app, Some(false), None).await;
            }
        },
        async move {
            if forex_enabled {
                commands::forex::get_forex(forex_app, Some(false)).await;
            }
        },
        async move {
            if bazar_enabled {
                commands::bazar::get_bazar(bazar_app, Some(false)).await;
                commands::stocks::get_stocks(stocks_app.clone(), Some(false)).await;
                // Reschedules itself when it finds a new allotment.
                commands::boid::get_boid_report(stocks_app, Some(false)).await;
            }
        },
        async move {
            if rashifal_enabled {
                commands::rashifal::get_rashifal(rashifal_app, Some(false)).await;
            }
        },
        async move {
            if radio_enabled {
                commands::radio::get_stations(radio_app, Some(false)).await;
            }
        },
        async move {
            if bills_enabled {
                commands::electricity::get_electricity(electricity_app.clone(), Some(false)).await;
                commands::internet::get_internet(electricity_app.clone(), Some(false)).await;
                // A new bill found means new reminders.
                crate::commands::notify::reschedule();
            }
        },
        async move {
            if jobs_enabled {
                commands::jobs::refresh_all(&jobs_app).await;
            }
        },
        async move {
            let _ = commands::telemetry::send_usage_ping(telemetry_app.clone()).await;
            commands::telemetry::send_computer_specs(telemetry_app.clone()).await;
            commands::error_report::report_last_crash(&telemetry_app);
            commands::error_report::send_waiting(telemetry_app.clone()).await;
            commands::ask_sharing::send(&telemetry_app).await;
        },
    );
}

pub fn spawn(app: AppHandle<Wry>) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(INITIAL_DELAY).await;
        loop {
            // Boxed: the refresh future holds every source's state at once
            // (about 17 KB), too large to keep inline in the spawned task.
            Box::pin(refresh(&app)).await;
            let _ = app.emit(REFRESHED_EVENT, ());
            tokio::time::sleep(REFRESH_INTERVAL).await;
        }
    });
}
