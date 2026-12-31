//! Notes outside the popover: the Notes window, notes stuck to the desktop,
//! and the quick note a global shortcut opens over any app.
//!
//! Every one of them edits the same notes through the same commands
//! (`commands::notes`); what lives here is only the windows themselves:
//! where they open, how big, what they float above, and where the user left
//! them. Each window keeps up with the others through
//! [`crate::commands::notes::CHANGED`].

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sajilo_api::notes::NoteSticky;
use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry,
};

use crate::commands::float_window::{self, Floating, monitor_under_pointer};
use crate::db;

type Result<T> = std::result::Result<T, String>;

// ------------------------------------------------------------- Notes window

/// The Notes window's label: one window, re-aimed at whichever note asks.
pub const NOTES_WINDOW: &str = "notes";
/// Tells an open Notes window which note to show.
const OPEN_IN_WINDOW: &str = "sajilo://notes-window-open";

/// Opens the Notes window, on `id` if given: a real, resizable window with
/// the list beside the note, for writing more than the popover fits. Closing
/// it hides it, like every Sajilo window, so it opens again as it was left.
#[tauri::command]
pub fn notes_open_window(app: AppHandle<Wry>, id: Option<String>) -> Result<()> {
    if let Some(window) = app.get_webview_window(NOTES_WINDOW) {
        if let Some(id) = &id {
            let _ = window.emit_to(NOTES_WINDOW, OPEN_IN_WINDOW, id);
        }
        let _ = window.unminimize();
        let _ = window.show();
        return window.set_focus().map_err(|error| error.to_string());
    }
    let query = id.map(|id| format!("&open={id}")).unwrap_or_default();
    WebviewWindowBuilder::new(
        &app,
        NOTES_WINDOW,
        WebviewUrl::App(format!("index.html?surface=notes-window{query}").into()),
    )
    .title("Sajilo — Notes")
    .inner_size(980.0, 660.0)
    .min_inner_size(620.0, 420.0)
    .center()
    .resizable(true)
    .background_color(tauri::webview::Color(14, 14, 16, 255))
    .build()
    .map(|_| ())
    .map_err(|error| error.to_string())
}

// ------------------------------------------------------------------ stickies

/// Where stickies are kept, and whether they're all hidden.
const STICKIES_KEY: &str = "notes.stickies.v1";
const STICKIES_HIDDEN_KEY: &str = "notes.stickiesHidden.v1";
/// The size a new sticky opens at, and the height of a folded one (its title
/// bar), in logical pixels.
const STICKY_SIZE: (f64, f64) = (260.0, 230.0);
const FOLDED_HEIGHT: f64 = 36.0;
const MIN_SIZE: (f64, f64) = (180.0, FOLDED_HEIGHT);
/// The strip colours a sticky can have.
const COLORS: [&str; 5] = ["gold", "green", "violet", "blue", "coral"];
/// At most this many notes on the desktop at once.
const MAX_STICKIES: usize = 24;

const STICKY_PREFIX: &str = "sticky-";

fn sticky_label(note_id: &str) -> String {
    format!("{STICKY_PREFIX}{note_id}")
}

/// Whether `label` is a sticky's window.
pub fn is_sticky(label: &str) -> bool {
    label.starts_with(STICKY_PREFIX)
}

/// One sticky as stored: what the page shows, and where its window is.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Sticky {
    note_id: String,
    x: Option<f64>,
    y: Option<f64>,
    width: f64,
    /// Its unfolded height, kept while it's folded.
    height: f64,
    on_top: bool,
    collapsed: bool,
    color: String,
}

impl Sticky {
    fn new(note_id: &str, count: usize) -> Self {
        Self {
            note_id: note_id.to_owned(),
            x: None,
            y: None,
            width: STICKY_SIZE.0,
            height: STICKY_SIZE.1,
            on_top: true,
            collapsed: false,
            color: COLORS[count % COLORS.len()].to_owned(),
        }
    }

    fn public(&self) -> NoteSticky {
        NoteSticky {
            note_id: self.note_id.clone(),
            on_top: self.on_top,
            collapsed: self.collapsed,
            color: self.color.clone(),
        }
    }

    fn shown_height(&self) -> f64 {
        if self.collapsed {
            FOLDED_HEIGHT
        } else {
            self.height
        }
    }
}

/// Every sticky, read through once and written back as a whole: there are a
/// handful at most, and one key keeps them consistent.
static STICKIES: Mutex<Option<Vec<Sticky>>> = Mutex::new(None);

fn with_stickies<T>(app: &AppHandle<Wry>, change: impl FnOnce(&mut Vec<Sticky>) -> T) -> T {
    let mut guard = STICKIES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let stickies = guard.get_or_insert_with(|| {
        db::get_json(app, STICKIES_KEY)
            .ok()
            .flatten()
            .and_then(|value| serde_json::from_value(value).ok())
            .unwrap_or_default()
    });
    change(stickies)
}

fn store_stickies(app: &AppHandle<Wry>) {
    let value = with_stickies(app, |stickies| serde_json::to_value(&*stickies));
    if let Ok(value) = value {
        let _ = db::set_json(app, STICKIES_KEY, &value);
    }
}

fn stickies_hidden(app: &AppHandle<Wry>) -> bool {
    db::get_json(app, STICKIES_HIDDEN_KEY)
        .ok()
        .flatten()
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
}

/// Puts a note on the desktop, or brings its sticky forward if it's there.
#[tauri::command]
pub fn notes_stick(app: AppHandle<Wry>, id: String) -> Result<NoteSticky> {
    if !crate::commands::notes::note_exists(&app, &id) {
        return Err("This note was deleted.".to_owned());
    }
    let (sticky, new) = with_stickies(&app, |stickies| {
        if let Some(found) = stickies.iter().find(|sticky| sticky.note_id == id) {
            return Ok((found.clone(), false));
        }
        if stickies.len() >= MAX_STICKIES {
            return Err(format!(
                "At most {MAX_STICKIES} notes fit on the desktop. Take one off first."
            ));
        }
        let sticky = Sticky::new(&id, stickies.len());
        stickies.push(sticky.clone());
        Ok((sticky, true))
    })?;
    if new {
        store_stickies(&app);
    }
    // Putting one up shows the others too: hidden stickies with a new one
    // on its own would be a puzzle.
    if stickies_hidden(&app) {
        set_stickies_hidden(&app, false);
    }
    match app.get_webview_window(&sticky_label(&id)) {
        Some(window) => {
            let _ = window.show();
            let _ = window.set_focus();
        }
        None => open_sticky(&app, &sticky, true),
    }
    crate::tray::refresh_stickies_item(&app);
    Ok(sticky.public())
}

/// Takes a note off the desktop. The note itself stays in Notes.
#[tauri::command]
pub fn notes_unstick(app: AppHandle<Wry>, id: String) -> Result<()> {
    unstick(&app, &id);
    Ok(())
}

/// Takes a sticky down, if there is one: also called when its note goes to
/// the Trash.
pub fn unstick(app: &AppHandle<Wry>, note_id: &str) {
    let removed = with_stickies(app, |stickies| {
        let before = stickies.len();
        stickies.retain(|sticky| sticky.note_id != note_id);
        before != stickies.len()
    });
    if removed {
        store_stickies(app);
    }
    if let Some(window) = app.get_webview_window(&sticky_label(note_id)) {
        let _ = window.destroy();
    }
    crate::tray::refresh_stickies_item(app);
}

/// A note's sticky, if it's on the desktop.
#[tauri::command]
pub fn notes_sticky(app: AppHandle<Wry>, id: String) -> Option<NoteSticky> {
    with_stickies(&app, |stickies| {
        stickies
            .iter()
            .find(|sticky| sticky.note_id == id)
            .map(Sticky::public)
    })
}

/// Changes how a sticky floats, folds or is coloured; `None` leaves that
/// as it is.
#[tauri::command]
pub fn notes_sticky_update(
    app: AppHandle<Wry>,
    id: String,
    on_top: Option<bool>,
    collapsed: Option<bool>,
    color: Option<String>,
) -> Result<NoteSticky> {
    if let Some(color) = &color
        && !COLORS.contains(&color.as_str())
    {
        return Err(format!("Unknown sticky colour {color}."));
    }
    let sticky = with_stickies(&app, |stickies| {
        let sticky = stickies
            .iter_mut()
            .find(|sticky| sticky.note_id == id)
            .ok_or_else(|| "This note isn't on the desktop.".to_owned())?;
        if let Some(on_top) = on_top {
            sticky.on_top = on_top;
        }
        if let Some(collapsed) = collapsed {
            sticky.collapsed = collapsed;
        }
        if let Some(color) = color {
            sticky.color = color;
        }
        Ok::<_, String>(sticky.clone())
    })?;
    store_stickies(&app);
    if let Some(window) = app.get_webview_window(&sticky_label(&id)) {
        if on_top.is_some() {
            let _ = window.set_always_on_top(sticky.on_top);
        }
        if collapsed.is_some() {
            let _ = window.set_size(tauri::LogicalSize::new(sticky.width, sticky.shown_height()));
        }
    }
    Ok(sticky.public())
}

/// Puts every sticky back where it was, at launch.
pub fn restore_stickies(app: &AppHandle<Wry>) {
    let stickies = with_stickies(app, |stickies| stickies.clone());
    if stickies_hidden(app) {
        crate::tray::refresh_stickies_item(app);
        return;
    }
    for sticky in &stickies {
        open_sticky(app, sticky, false);
    }
    crate::tray::refresh_stickies_item(app);
}

/// How many notes are on the desktop, and whether they're hidden; for the
/// tray menu's item.
pub fn stickies_state(app: &AppHandle<Wry>) -> (usize, bool) {
    (
        with_stickies(app, |stickies| stickies.len()),
        stickies_hidden(app),
    )
}

/// Hides every sticky, or shows them again; from the tray menu.
pub fn toggle_stickies(app: &AppHandle<Wry>) {
    let hidden = !stickies_hidden(app);
    set_stickies_hidden(app, hidden);
    crate::tray::refresh_stickies_item(app);
}

fn set_stickies_hidden(app: &AppHandle<Wry>, hidden: bool) {
    let _ = db::set_json(app, STICKIES_HIDDEN_KEY, &serde_json::Value::Bool(hidden));
    let stickies = with_stickies(app, |stickies| stickies.clone());
    for sticky in &stickies {
        match app.get_webview_window(&sticky_label(&sticky.note_id)) {
            Some(window) if hidden => {
                let _ = window.hide();
            }
            Some(window) => {
                let _ = window.show();
            }
            None if !hidden => open_sticky(app, sticky, false),
            None => {}
        }
    }
}

fn open_sticky(app: &AppHandle<Wry>, sticky: &Sticky, focus: bool) {
    let label = sticky_label(&sticky.note_id);
    let mut builder = WebviewWindowBuilder::new(
        app,
        &label,
        WebviewUrl::App(format!("index.html?surface=sticky&note={}", sticky.note_id).into()),
    )
    .title("Sajilo — Sticky note")
    .inner_size(sticky.width, sticky.shown_height())
    .min_inner_size(MIN_SIZE.0, MIN_SIZE.1)
    .resizable(true)
    .maximizable(false)
    .minimizable(false)
    .decorations(false)
    .transparent(true)
    .shadow(true)
    .skip_taskbar(true)
    .always_on_top(sticky.on_top)
    // Restored at launch, a sticky shouldn't take the keyboard from whatever
    // was being typed in. On Linux an undecorated window that starts
    // unfocused may refuse focus later (see `card_window::open`), so there
    // it takes focus like any window.
    .focused(focus || cfg!(target_os = "linux"));
    match sticky
        .x
        .zip(sticky.y)
        .filter(|&(x, y)| on_a_screen(app, x, y, sticky.width))
    {
        Some((x, y)) => builder = builder.position(x, y),
        None => {
            if let Some((x, y)) = new_sticky_place(app) {
                builder = builder.position(x, y);
                // Kept from the start, not only once dragged: otherwise a
                // sticky never moved would open on whichever screen the
                // pointer happens to be on at the next launch.
                with_stickies(app, |stickies| {
                    if let Some(kept) = stickies
                        .iter_mut()
                        .find(|kept| kept.note_id == sticky.note_id)
                    {
                        kept.x = Some(x);
                        kept.y = Some(y);
                    }
                });
                store_soon(app);
            }
        }
    }
    let window = match builder.build() {
        Ok(window) => window,
        Err(error) => {
            eprintln!("sajilo: could not open a sticky note: {error}");
            return;
        }
    };
    let _ = window.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
    #[cfg(target_os = "macos")]
    crate::window::polish_macos_chrome(&window);
    #[cfg(target_os = "windows")]
    crate::window::fit_windows_shadow(&window);
    follow_sticky(app, &window, &sticky.note_id);
}

/// Keeps where a sticky is dragged and how big it's made, written shortly
/// after it settles rather than on every step of a drag.
///
/// Positions arrive in physical pixels; the scale is read on every event,
/// since a sticky dragged onto a screen with another scale (a laptop beside
/// a 4K monitor, mixed DPI on Windows) changes it.
fn follow_sticky(app: &AppHandle<Wry>, window: &WebviewWindow, note_id: &str) {
    let handle = app.clone();
    let note = note_id.to_owned();
    let watched = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(position) => {
            let scale = watched.scale_factor().unwrap_or(1.0);
            let (x, y) = (f64::from(position.x) / scale, f64::from(position.y) / scale);
            with_stickies(&handle, |stickies| {
                if let Some(sticky) = stickies.iter_mut().find(|sticky| sticky.note_id == note) {
                    sticky.x = Some(x);
                    sticky.y = Some(y);
                }
            });
            store_soon(&handle);
        }
        WindowEvent::Resized(size) => {
            let scale = watched.scale_factor().unwrap_or(1.0);
            let (width, height) = (
                f64::from(size.width) / scale,
                f64::from(size.height) / scale,
            );
            with_stickies(&handle, |stickies| {
                if let Some(sticky) = stickies.iter_mut().find(|sticky| sticky.note_id == note) {
                    sticky.width = width.max(MIN_SIZE.0);
                    // Folded, its height is the title bar's, not the one to
                    // unfold back to.
                    if !sticky.collapsed && height > FOLDED_HEIGHT + 4.0 {
                        sticky.height = height;
                    }
                }
            });
            store_soon(&handle);
        }
        _ => {}
    });
}

/// The latest call wins; the write happens once things are still.
static STORE_TICKET: AtomicU64 = AtomicU64::new(0);

fn store_soon(app: &AppHandle<Wry>) {
    let ticket = STORE_TICKET.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(500)).await;
        if STORE_TICKET.load(Ordering::SeqCst) == ticket {
            store_stickies(&app);
        }
    });
}

/// Whether enough of a sticky at `x`,`y` would be on a connected screen to
/// grab it again: a spot on a monitor since unplugged isn't.
fn on_a_screen(app: &AppHandle<Wry>, x: f64, y: f64, width: f64) -> bool {
    app.available_monitors().is_ok_and(|monitors| {
        monitors.iter().any(|monitor| {
            let scale = monitor.scale_factor();
            let area = monitor.work_area();
            let left = f64::from(area.position.x) / scale;
            let top = f64::from(area.position.y) / scale;
            let right = left + f64::from(area.size.width) / scale;
            let bottom = top + f64::from(area.size.height) / scale;
            x >= left - width / 2.0
                && x + width / 2.0 <= right
                && y >= top
                && y + FOLDED_HEIGHT <= bottom
        })
    })
}

/// A new sticky's spot: the top right of the screen the pointer is on,
/// stepped down and left for each one already up so they don't cover each
/// other exactly.
fn new_sticky_place(app: &AppHandle<Wry>) -> Option<(f64, f64)> {
    let monitor = monitor_under_pointer(app)?;
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let left = f64::from(area.position.x) / scale;
    let top = f64::from(area.position.y) / scale;
    let width = f64::from(area.size.width) / scale;
    let step = with_stickies(app, |stickies| stickies.len().saturating_sub(1) % 6) as f64 * 28.0;
    Some((
        left + width - STICKY_SIZE.0 - 40.0 - step,
        top + 40.0 + step,
    ))
}

// ---------------------------------------------------------------- quick note

/// The quick note's label: one small window, hidden between uses so it comes
/// up at once.
pub const QUICK_NOTE: &str = "quick-note";
/// Tells the quick note it's been brought up, so it starts empty and focused.
const QUICK_NOTE_SHOWN: &str = "sajilo://quick-note-shown";
const QUICK_WIDTH: f64 = 560.0;
const QUICK_HEIGHT: f64 = 116.0;

/// Brings the quick note up over whatever app is in front, or puts it away
/// if it's already up: the same key opens and closes it.
pub fn toggle_quick_note(app: &AppHandle<Wry>) {
    if float_window::is_up(app, QUICK_NOTE) {
        float_window::hide(app, QUICK_NOTE);
    } else {
        show_quick_note(app);
    }
}

fn show_quick_note(app: &AppHandle<Wry>) {
    crate::commands::telemetry::record(app, "action.quick-note-open");
    let again = float_window::show(
        app,
        &Floating {
            label: QUICK_NOTE,
            title: "Sajilo — Quick note",
            query: "surface=quick-note",
            width: QUICK_WIDTH,
            height: QUICK_HEIGHT,
            at: None,
        },
    );
    if again {
        let _ = app.emit_to(QUICK_NOTE, QUICK_NOTE_SHOWN, ());
    }
}

/// Puts the quick note away when the user clicks somewhere else.
pub fn quick_note_focus(window: &tauri::Window<Wry>, focused: bool) {
    float_window::when_clicked_away(window.app_handle(), QUICK_NOTE, focused, |app| {
        float_window::hide(app, QUICK_NOTE);
    });
}

/// Puts the quick note away: saved, or Escape.
#[tauri::command]
pub fn quick_note_hide(app: AppHandle<Wry>) {
    float_window::hide(&app, QUICK_NOTE);
}

/// Opens the quick note from the Notes tab, for anyone without the
/// shortcut.
#[tauri::command]
pub fn quick_note_open(app: AppHandle<Wry>) {
    show_quick_note(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stickies_take_turns_with_colours_and_fold_to_their_title() {
        let first = Sticky::new("a", 0);
        let sixth = Sticky::new("f", 5);
        assert_eq!(first.color, "gold");
        assert_eq!(sixth.color, "gold", "round again after five");
        let mut folded = first.clone();
        folded.collapsed = true;
        assert_eq!(folded.shown_height(), FOLDED_HEIGHT);
        assert_eq!(first.shown_height(), STICKY_SIZE.1);
    }

    #[test]
    fn a_stored_sticky_reads_back_the_same() {
        let sticky = Sticky {
            x: Some(12.0),
            y: Some(40.0),
            ..Sticky::new("note", 2)
        };
        let value = serde_json::to_value(&sticky).unwrap();
        assert_eq!(value["noteId"], "note");
        let back: Sticky = serde_json::from_value(value).unwrap();
        assert_eq!(back, sticky);
    }

    #[test]
    fn sticky_windows_are_told_apart_by_label() {
        assert!(is_sticky(&sticky_label("1b2c")));
        assert!(!is_sticky(NOTES_WINDOW));
        assert!(!is_sticky(QUICK_NOTE));
    }
}
