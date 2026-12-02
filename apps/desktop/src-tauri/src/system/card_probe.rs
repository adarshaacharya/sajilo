//! A self-test for card windows, for CI on a Linux desktop no one is sitting
//! at. With `SAJILO_CARD_PROBE` set, Sajilo opens example break cards, prints
//! what each card's page asked for and what size the window really took, and
//! quits. GTK honours window sizes differently per desktop, so this is the
//! one way to see a card's size without a person looking at it.
//!
//! `SAJILO_CARD_PROBE=short` sizes each card 60px too short when it is first
//! shown, the way a card on some desktops measures itself wrong, to check the
//! card corrects itself once on screen. The probe also fits the update
//! window taller and shorter while it is shown.

use std::time::Duration;

use sajilo_core::focus::BreakKind;
use tauri::{AppHandle, Manager, Wry};

/// Set to anything to run the probe.
pub const ENV: &str = "SAJILO_CARD_PROBE";

pub fn enabled() -> bool {
    std::env::var_os(ENV).is_some()
}

/// Whether to size each card too short at first; see the module docs.
pub fn short() -> bool {
    std::env::var_os(ENV).is_some_and(|value| value == "short")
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
        for kind in [BreakKind::Move, BreakKind::Eyes, BreakKind::Water] {
            log(&format!("open {kind:?}"));
            crate::commands::focus::preview_focus_break(app.clone(), kind);
            tokio::time::sleep(Duration::from_secs(6)).await;
            report(&app);
            shoot(&format!("{kind:?}"));
            // Skipped like a person would, so the next example isn't held
            // behind this one.
            let _ = crate::commands::focus::finish_focus_break(
                app.clone(),
                sajilo_core::focus::BreakOutcome::Skip,
            );
            // The next card waits for this one's window to be gone.
            tokio::time::sleep(Duration::from_secs(4)).await;
        }
        update_window(&app).await;
        log("done");
        app.exit(0);
    });
}

/// Shows the update window and fits it taller, then shorter, reporting the
/// size it really took each time.
async fn update_window(app: &AppHandle<Wry>) {
    let Some(window) = app.get_webview_window(crate::window::UPDATE) else {
        log("update no window");
        return;
    };
    let _ = window.show();
    tokio::time::sleep(Duration::from_secs(1)).await;
    for height in [320.0, 200.0, 260.0] {
        crate::window::fit_update(&window, height);
        tokio::time::sleep(Duration::from_secs(2)).await;
        let scale = window.scale_factor().unwrap_or(1.0);
        let size = window
            .inner_size()
            .map(|size| size.to_logical::<f64>(scale))
            .map_or_else(
                |error| format!("unknown ({error})"),
                |size| format!("{}x{}", size.width, size.height),
            );
        let visible = window.is_visible().unwrap_or(false);
        log(&format!(
            "update asked={height} visible={visible} window={size}"
        ));
    }
    let _ = window.hide();
}

/// With `SAJILO_CARD_PROBE_SHOTS` set to a folder (X11 only, with
/// ImageMagick's `import`), saves the screen as `<name>.png` there, so each
/// card's picture is taken at the moment its size is reported.
fn shoot(name: &str) {
    let Some(dir) = std::env::var_os("SAJILO_CARD_PROBE_SHOTS") else {
        return;
    };
    let path = std::path::Path::new(&dir).join(format!("{name}.png"));
    let _ = std::process::Command::new("import")
        .args(["-window", "root"])
        .arg(path)
        .status();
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
