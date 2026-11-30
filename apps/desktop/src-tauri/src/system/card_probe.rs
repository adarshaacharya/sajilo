//! A self-test for card windows, for CI on a Linux desktop no one is sitting
//! at. With `SAJILO_CARD_PROBE` set, Sajilo opens example break cards, prints
//! what each card's page asked for and what size the window really took, and
//! quits. GTK honours window sizes differently per desktop, so this is the
//! one way to see a card's size without a person looking at it.

use std::time::Duration;

use sajilo_core::focus::BreakKind;
use tauri::{AppHandle, Manager, Wry};

/// Set to anything to run the probe.
pub const ENV: &str = "SAJILO_CARD_PROBE";

pub fn enabled() -> bool {
    std::env::var_os(ENV).is_some()
}

/// Prints one probe line; CI greps for the prefix.
pub fn log(message: &str) {
    eprintln!("card-probe: {message}");
}

pub fn start(app: &AppHandle<Wry>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        // Long enough for the tray and the first window to settle.
        tokio::time::sleep(Duration::from_secs(8)).await;
        for kind in [BreakKind::Move, BreakKind::Eyes] {
            log(&format!("open {kind:?}"));
            crate::commands::focus::preview_focus_break(app.clone(), kind);
            tokio::time::sleep(Duration::from_secs(6)).await;
            report(&app);
            if let Some(window) = app.get_webview_window(crate::system::card_window::BREAK) {
                crate::system::card_window::dismiss(&window);
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        log("done");
        app.exit(0);
    });
}

fn report(app: &AppHandle<Wry>) {
    let Some(window) = app.get_webview_window(crate::system::card_window::BREAK) else {
        log("result no card window");
        return;
    };
    let scale = window.scale_factor().unwrap_or(1.0);
    let visible = window.is_visible().unwrap_or(false);
    let size = window
        .inner_size()
        .map(|size| size.to_logical::<f64>(scale))
        .map_or_else(
            |error| format!("unknown ({error})"),
            |size| format!("{}x{}", size.width, size.height),
        );
    log(&format!("result visible={visible} window={size}"));
}
