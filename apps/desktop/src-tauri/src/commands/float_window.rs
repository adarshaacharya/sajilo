//! The small windows a shortcut brings up over whatever app is in front: the
//! quick note and the assistant. Both sit in the same place, look the same,
//! and go away when the user clicks somewhere else.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, Wry};

/// How far down the screen it opens, as a share of its height.
const DROP: f64 = 0.22;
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
    pub width: f64,
    pub height: f64,
    /// Where it was last put, its left and top edges; `None` for the usual
    /// place on the screen the pointer is on.
    pub at: Option<(f64, f64)>,
}

/// Shows the window over the app in front, on the screen the pointer is on.
///
/// `true` when it was there already and only came up again: its page is
/// running, so the caller tells it. A new one starts from its query.
pub fn show(app: &AppHandle<Wry>, floating: &Floating<'_>) -> bool {
    let place = floating.at.or_else(|| place(app, floating.width));
    note_shown(floating.label);
    if let Some(window) = app.get_webview_window(floating.label) {
        let _ = window.set_size(tauri::LogicalSize::new(floating.width, floating.height));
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
    .inner_size(floating.width, floating.height)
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

/// The window is about to be dragged. Some window managers take the focus for
/// that, which isn't a click somewhere else.
pub fn dragged(label: &str) {
    note_shown(label);
}

/// Whether losing focus means the user clicked somewhere else.
pub fn clicked_away(label: &str, focused: bool) -> bool {
    !focused && !settling(label)
}

fn place(app: &AppHandle<Wry>, width: f64) -> Option<(f64, f64)> {
    let area = Area::of(&monitor_under_pointer(app)?);
    Some((
        area.left + (area.width - width) / 2.0,
        area.top + area.height * DROP,
    ))
}

/// The part of a screen that windows may use, in the units they are placed in.
#[derive(Debug, Clone, Copy)]
pub struct Area {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

impl Area {
    pub fn of(monitor: &tauri::Monitor) -> Self {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        Self {
            left: f64::from(area.position.x) / scale,
            top: f64::from(area.position.y) / scale,
            width: f64::from(area.size.width) / scale,
            height: f64::from(area.size.height) / scale,
        }
    }

    pub fn bottom(&self) -> f64 {
        self.top + self.height
    }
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
    fn only_a_settled_window_is_clicked_away_from() {
        note_shown("just-shown");
        assert!(!clicked_away("just-shown", false), "still arriving");
        assert!(!clicked_away("just-shown", true), "gaining focus");
        assert!(clicked_away("shown-long-ago", false));
    }
}
