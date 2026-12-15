//! Notes outside the popover: the Notes window, notes stuck to the desktop,
//! and the quick note a global shortcut opens over any app.
//!
//! Every one of them edits the same notes through the same commands
//! (`commands::notes`); what lives here is only the windows themselves:
//! where they open, how big, what they float above, and where the user left
//! them. Each window keeps up with the others through
//! [`crate::commands::notes::CHANGED`].

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sajilo_api::notes::{NoteSticky, QuickNoteShortcut};
use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry,
};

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

fn monitor_under_pointer(app: &AppHandle<Wry>) -> Option<tauri::Monitor> {
    app.cursor_position()
        .ok()
        .and_then(|at| app.monitor_from_point(at.x, at.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())
}

// ---------------------------------------------------------------- quick note

/// The quick note's label: one small window, hidden between uses so it comes
/// up at once.
pub const QUICK_NOTE: &str = "quick-note";
/// Tells the quick note it's been brought up, so it starts empty and focused.
const QUICK_NOTE_SHOWN: &str = "sajilo://quick-note-shown";
const QUICK_SIZE: (f64, f64) = (560.0, 116.0);
/// When it was last shown, in milliseconds: a focus lost in the first moments
/// is the window still arriving, not the user clicking away.
static SHOWN_AT: AtomicU64 = AtomicU64::new(0);
const SETTLING_MS: u64 = 400;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Brings the quick note up over whatever app is in front, or puts it away
/// if it's already up: the same key opens and closes it.
pub fn toggle_quick_note(app: &AppHandle<Wry>) {
    if let Some(window) = app.get_webview_window(QUICK_NOTE)
        && window.is_visible().unwrap_or(false)
        && window.is_focused().unwrap_or(false)
    {
        let _ = window.hide();
        return;
    }
    show_quick_note(app);
}

fn show_quick_note(app: &AppHandle<Wry>) {
    crate::commands::telemetry::record(app, "action.quick-note-open");
    let place = monitor_under_pointer(app).map(|monitor| {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        let left = f64::from(area.position.x) / scale;
        let top = f64::from(area.position.y) / scale;
        let width = f64::from(area.size.width) / scale;
        let height = f64::from(area.size.height) / scale;
        (left + (width - QUICK_SIZE.0) / 2.0, top + height * 0.22)
    });
    SHOWN_AT.store(now_ms(), Ordering::SeqCst);
    if let Some(window) = app.get_webview_window(QUICK_NOTE) {
        if let Some((x, y)) = place {
            let _ = window.set_position(tauri::LogicalPosition::new(x, y));
        }
        let _ = window.emit_to(QUICK_NOTE, QUICK_NOTE_SHOWN, ());
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let mut builder = WebviewWindowBuilder::new(
        app,
        QUICK_NOTE,
        WebviewUrl::App("index.html?surface=quick-note".into()),
    )
    .title("Sajilo — Quick note")
    .inner_size(QUICK_SIZE.0, QUICK_SIZE.1)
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
        Err(error) => eprintln!("sajilo: could not open the quick note: {error}"),
    }
}

/// Puts the quick note away when the user clicks somewhere else.
pub fn quick_note_focus(window: &tauri::Window<Wry>, focused: bool) {
    if !focused && now_ms().saturating_sub(SHOWN_AT.load(Ordering::SeqCst)) > SETTLING_MS {
        let _ = window.hide();
    }
}

/// Puts the quick note away: saved, or Escape.
#[tauri::command]
pub fn quick_note_hide(app: AppHandle<Wry>) {
    if let Some(window) = app.get_webview_window(QUICK_NOTE) {
        let _ = window.hide();
    }
}

// ------------------------------------------------------- quick note shortcut

/// The quick note's shortcut, as Settings stores it: keys joined by `+`,
/// modifiers first (`Control+Alt+KeyN`), as recorded in Settings › System;
/// or `off`.
const SHORTCUT_KEY: &str = "notes.quickShortcut";
const OFF: &str = "off";
/// Longer than any real combination; a guard on what's stored.
const MAX_SHORTCUT: usize = 64;
/// Off until someone picks one in Settings › System: a key combination that
/// works over every app shouldn't start taking keys from other apps the day
/// Sajilo updates.
const DEFAULT_SHORTCUT: &str = OFF;

/// Whether a shortcut is registered now, so a failure to register is
/// reported once and then left quiet.
static REGISTERED: AtomicBool = AtomicBool::new(false);

fn stored_shortcut(app: &AppHandle<Wry>) -> String {
    db::get_json(app, SHORTCUT_KEY)
        .ok()
        .flatten()
        .and_then(|value| value.as_str().map(str::to_owned))
        .filter(|value| value == OFF || check_shortcut(value).is_ok())
        .unwrap_or_else(|| DEFAULT_SHORTCUT.to_owned())
}

/// Registers the stored shortcut at launch. Another app may hold the same
/// keys; then the quick note is still there from the Notes tab and the
/// `--quick-note` flag.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn register_shortcut(app: &AppHandle<Wry>) {
    if let Err(error) = apply_shortcut(app, &stored_shortcut(app)) {
        eprintln!("sajilo: quick note shortcut: {error}");
    }
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn apply_shortcut(app: &AppHandle<Wry>, value: &str) -> Result<()> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let shortcuts = app.global_shortcut();
    if REGISTERED.swap(false, Ordering::SeqCst) {
        let _ = shortcuts.unregister_all();
    }
    if value == OFF {
        return Ok(());
    }
    shortcuts.register(value).map_err(|_| TAKEN.to_owned())?;
    REGISTERED.store(true, Ordering::SeqCst);
    Ok(())
}

#[tauri::command]
pub fn quick_note_shortcut(app: AppHandle<Wry>) -> QuickNoteShortcut {
    let current = stored_shortcut(&app);
    QuickNoteShortcut {
        working: current == OFF || REGISTERED.load(Ordering::SeqCst),
        current,
        wayland: cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some(),
    }
}

/// Why a recorded shortcut can't be used. Settings shows each in words; the
/// codes are what it matches on.
const TAKEN: &str = "taken";
const UNREADABLE: &str = "unreadable";
const NEEDS_MODIFIER: &str = "needs-modifier";
const RESERVED: &str = "reserved";
const ALTGR: &str = "altgr";

/// Whether `value` is a shortcut Sajilo will listen for over every app, on
/// this computer.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn check_shortcut(value: &str) -> std::result::Result<(), &'static str> {
    check_shortcut_on(value, cfg!(target_os = "windows"))
}

/// Whether `value` is a shortcut Sajilo will listen for over every app. It
/// mustn't take keys people type with or that other apps rely on:
///
/// - Two of Ctrl, Alt, Shift and ⌘/Win. With Shift alone a letter is a
///   capital everywhere; Ctrl+C, ⌘W, Alt+F4 or a bare F5 are other apps'
///   and the desktop's own. Only F13–F24, which hardly any app uses, do with one.
/// - Never Esc, Enter, Tab or Backspace, which every window needs, and never
///   Ctrl+Alt with F1–F12, which switches the screen to a text console on
///   Linux.
/// - On Windows, not Ctrl+Alt with a typing key and nothing else held:
///   Windows sends AltGr as Ctrl+Alt, which is how many keyboards type
///   accents and symbols (AltGr+N is ń on a Polish one), so the shortcut
///   would take those characters from every app.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn check_shortcut_on(value: &str, windows: bool) -> std::result::Result<(), &'static str> {
    use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut};
    if value.len() > MAX_SHORTCUT {
        return Err(UNREADABLE);
    }
    let shortcut: Shortcut = value.parse().map_err(|_| UNREADABLE)?;
    let key = shortcut.key;
    let mods = shortcut.mods;
    let low_function_key = matches!(
        key,
        Code::F1
            | Code::F2
            | Code::F3
            | Code::F4
            | Code::F5
            | Code::F6
            | Code::F7
            | Code::F8
            | Code::F9
            | Code::F10
            | Code::F11
            | Code::F12
    );
    let high_function_key = matches!(
        key,
        Code::F13
            | Code::F14
            | Code::F15
            | Code::F16
            | Code::F17
            | Code::F18
            | Code::F19
            | Code::F20
            | Code::F21
            | Code::F22
            | Code::F23
            | Code::F24
    );
    let ctrl_alt = mods.contains(Modifiers::CONTROL | Modifiers::ALT);
    if matches!(
        key,
        Code::Escape | Code::Enter | Code::Tab | Code::Backspace
    ) || (ctrl_alt && low_function_key)
    {
        return Err(RESERVED);
    }
    let held = (mods & (Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT | Modifiers::SUPER))
        .bits()
        .count_ones();
    if held < if high_function_key { 1 } else { 2 } {
        return Err(NEEDS_MODIFIER);
    }
    if windows
        && ctrl_alt
        && !mods.intersects(Modifiers::SHIFT | Modifiers::SUPER)
        && !low_function_key
        && !high_function_key
    {
        return Err(ALTGR);
    }
    Ok(())
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn check_shortcut(_value: &str) -> std::result::Result<(), &'static str> {
    Err(UNREADABLE)
}

/// Lets go of the shortcut while Settings listens for a new one, so pressing
/// the current keys records them instead of opening the quick note; takes it
/// back when listening ends.
#[tauri::command]
pub fn quick_note_shortcut_listening(app: AppHandle<Wry>, listening: bool) {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let value = if listening {
            OFF.to_owned()
        } else {
            stored_shortcut(&app)
        };
        let _ = apply_shortcut(&app, &value);
    }
}

#[tauri::command]
pub fn set_quick_note_shortcut(app: AppHandle<Wry>, value: String) -> Result<()> {
    if value != OFF {
        check_shortcut(&value).map_err(str::to_owned)?;
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let applied = apply_shortcut(&app, &value);
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let applied = Ok(());
    // Kept even when another app holds it, so Settings says which one was
    // picked and that it isn't working.
    db::set_json(&app, SHORTCUT_KEY, &serde_json::Value::String(value))?;
    applied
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
    fn a_recorded_shortcut_must_leave_typing_and_other_apps_alone() {
        for fine in [
            "Control+Alt+KeyN",
            "Alt+Shift+KeyN",
            "Super+Shift+Space",
            "Control+Shift+Digit1",
            "Alt+Shift+F9",
            "Shift+F20",
            "CommandOrControl+Shift+Space",
        ] {
            assert_eq!(check_shortcut_on(fine, false), Ok(()), "{fine}");
        }
        for (taken_from_typing, why) in [
            ("KeyN", NEEDS_MODIFIER),
            ("Shift+KeyN", NEEDS_MODIFIER),
            ("Control+KeyC", NEEDS_MODIFIER),
            ("Super+KeyW", NEEDS_MODIFIER),
            ("Alt+Space", NEEDS_MODIFIER),
            ("F5", NEEDS_MODIFIER),
            ("F13", NEEDS_MODIFIER),
            ("Alt+F4", NEEDS_MODIFIER),
            ("Shift+F10", NEEDS_MODIFIER),
            ("Control+Shift+Escape", RESERVED),
            ("Alt+Shift+Tab", RESERVED),
            ("Control+Alt+Enter", RESERVED),
            ("Control+Alt+F1", RESERVED),
            ("Control+Alt+F12", RESERVED),
            ("Control+Alt+Shift+F2", RESERVED),
            ("Control+Alt", UNREADABLE),
            ("Control+Alt+NotAKey", UNREADABLE),
            ("", UNREADABLE),
        ] {
            assert_eq!(
                check_shortcut_on(taken_from_typing, false),
                Err(why),
                "{taken_from_typing}"
            );
        }
        assert_eq!(
            check_shortcut_on(&"Control+".repeat(20), false),
            Err(UNREADABLE)
        );
    }

    #[test]
    fn on_windows_ctrl_alt_with_a_typing_key_is_altgr() {
        for altgr in [
            "Control+Alt+KeyN",
            "Control+Alt+Digit2",
            "Control+Alt+BracketLeft",
        ] {
            assert_eq!(check_shortcut_on(altgr, true), Err(ALTGR), "{altgr}");
        }
        for fine in [
            "Control+Alt+Shift+KeyN",
            "Control+Alt+Super+KeyN",
            "Control+Shift+KeyN",
            "Alt+Shift+KeyN",
            "Control+Alt+F13",
        ] {
            assert_eq!(check_shortcut_on(fine, true), Ok(()), "{fine}");
        }
    }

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
