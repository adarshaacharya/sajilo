//! The small windows a shortcut brings up over whatever app is in front: the
//! quick note and the assistant. Both sit in the same place, look the same,
//! and go away when the user clicks somewhere else.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Wry};

/// Every one of them is this wide.
pub const WIDTH: f64 = 560.0;
/// How far down the screen it opens, as a share of its height.
const DROP: f64 = 0.22;
/// Kept clear of the screen's top and bottom edges.
const MARGIN: f64 = 16.0;
/// A focus lost this soon after showing is the window still arriving, not the
/// user clicking away.
const SETTLING: Duration = Duration::from_millis(400);

/// When each was last shown, by label.
static SHOWN_AT: Mutex<Option<HashMap<String, Instant>>> = Mutex::new(None);

fn note_shown(label: &str) {
    if let Ok(mut shown) = SHOWN_AT.lock() {
        shown
            .get_or_insert_with(HashMap::new)
            .insert(label.to_owned(), Instant::now());
    }
}

fn settling(label: &str) -> bool {
    SHOWN_AT.lock().is_ok_and(|shown| {
        shown
            .as_ref()
            .and_then(|shown| shown.get(label))
            .is_some_and(|at| at.elapsed() <= SETTLING)
    })
}

/// What a floating window opens with.
pub struct Floating<'a> {
    pub label: &'a str,
    pub title: &'a str,
    /// The page's query, after `index.html?`.
    pub query: &'a str,
    pub height: f64,
}

/// Shows the window over the app in front, on the screen the pointer is on.
///
/// `true` when it was there already and only came up again: its page is
/// running, so the caller tells it. A new one starts from its query.
pub fn show(app: &AppHandle<Wry>, floating: &Floating<'_>) -> bool {
    let place = place(app);
    note_shown(floating.label);
    if let Some(window) = app.get_webview_window(floating.label) {
        if let Some((x, y)) = place {
            let _ = window.set_position(tauri::LogicalPosition::new(x, y));
        }
        let _ = window.show();
        // A hidden GTK window forgets a move, and comes back where it was.
        #[cfg(target_os = "linux")]
        if let Some((x, y)) = place {
            let _ = window.set_position(tauri::LogicalPosition::new(x, y));
        }
        let _ = window.set_focus();
        return true;
    }
    let mut builder = WebviewWindowBuilder::new(
        app,
        floating.label,
        WebviewUrl::App(format!("index.html?{}", floating.query).into()),
    )
    .title(floating.title)
    .inner_size(WIDTH, floating.height)
    // GTK won't resize a fixed-size window from code either.
    .resizable(cfg!(target_os = "linux"))
    .maximizable(false)
    .minimizable(false)
    .decorations(false)
    .transparent(true)
    .shadow(true)
    .always_on_top(true)
    .skip_taskbar(true)
    .visible_on_all_workspaces(true)
    .focused(true);
    if let Some((x, y)) = place {
        builder = builder.position(x, y);
    }
    match builder.build() {
        Ok(window) => {
            let _ = window.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
            #[cfg(target_os = "macos")]
            crate::window::polish_macos_chrome(&window);
            #[cfg(target_os = "windows")]
            crate::window::fit_windows_shadow(&window);
            let _ = window.set_focus();
        }
        Err(error) => eprintln!("sajilo: could not open {}: {error}", floating.label),
    }
    false
}

/// Whether the window is up and has the keyboard.
pub fn is_up(app: &AppHandle<Wry>, label: &str) -> bool {
    app.get_webview_window(label).is_some_and(|window| {
        window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false)
    })
}

pub fn hide(app: &AppHandle<Wry>, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.hide();
    }
}

/// Whether losing focus means the user clicked somewhere else.
pub fn clicked_away(label: &str, focused: bool) -> bool {
    !focused && !settling(label)
}

/// Makes the window as tall as its page. It grows downwards from where it is,
/// moving up only when it would run off the bottom of the screen, and never
/// gets taller than the screen: past that its page scrolls.
pub fn fit(window: &WebviewWindow, height: f64) {
    let screen = window.current_monitor().ok().flatten().map(|monitor| {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        let top = f64::from(area.position.y) / scale;
        (scale, top, top + f64::from(area.size.height) / scale)
    });
    let Some((scale, top, bottom)) = screen else {
        let _ = window.set_size(tauri::LogicalSize::new(WIDTH, height.max(1.0)));
        return;
    };
    let height = height.clamp(1.0, (bottom - top - 2.0 * MARGIN).max(1.0));
    if let Ok(at) = window.outer_position() {
        let (x, y) = (f64::from(at.x) / scale, f64::from(at.y) / scale);
        let fits = lifted(y, height, bottom);
        if fits < y {
            let _ = window.set_position(tauri::LogicalPosition::new(x, fits));
        }
    }
    let _ = window.set_size(tauri::LogicalSize::new(WIDTH, height));
}

/// Where a window at `y` has to start for all of `height` to show.
fn lifted(y: f64, height: f64, bottom: f64) -> f64 {
    y.min(bottom - MARGIN - height)
}

fn place(app: &AppHandle<Wry>) -> Option<(f64, f64)> {
    let monitor = monitor_under_pointer(app)?;
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let left = f64::from(area.position.x) / scale;
    let top = f64::from(area.position.y) / scale;
    let width = f64::from(area.size.width) / scale;
    let height = f64::from(area.size.height) / scale;
    Some((left + (width - WIDTH) / 2.0, top + height * DROP))
}

pub fn monitor_under_pointer(app: &AppHandle<Wry>) -> Option<tauri::Monitor> {
    app.cursor_position()
        .ok()
        .and_then(|at| app.monitor_from_point(at.x, at.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_moves_up_only_to_stay_on_the_screen() {
        assert_eq!(lifted(176.0, 300.0, 800.0), 176.0);
        assert_eq!(lifted(176.0, 690.0, 800.0), 94.0);
    }

    #[test]
    fn only_a_settled_window_is_clicked_away_from() {
        note_shown("just-shown");
        assert!(!clicked_away("just-shown", false), "still arriving");
        assert!(!clicked_away("just-shown", true), "gaining focus");
        assert!(clicked_away("shown-long-ago", false));
    }
}
