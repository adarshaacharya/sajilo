//! The small floating card every reminder can arrive as: a break from Focus,
//! or a festival, day plan, Keeper, IPO or SIP reminder. "Save copied link"
//! shows one too.
//!
//! Each kind has its own window label and its own page, but they share
//! everything about the window itself — where it opens, that it never takes
//! the keyboard, and where the user last dragged it. Only one card is on
//! screen at a time: whichever comes second waits for the first to close, so
//! two cards never stack on the same spot.
//!
//! A card the user asked for ([`open_asked`]) differs in both: it takes the
//! keyboard, and one already showing makes room for it and comes back after.
//!
//! One that answers something just done with the mouse ([`open_beside_pointer`])
//! differs only in where: next to the pointer, not at the cards' usual spot,
//! which it neither uses nor changes.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent, Wry};

use super::front;
use crate::db;

/// Every card's width, in logical pixels; the page fits the height to what it
/// holds.
pub const WIDTH: f64 = 380.0;
/// The height a card opens at, before its page fits it.
#[cfg(not(target_os = "linux"))]
const HEIGHT: f64 = 114.0;
/// On Linux a card opens hidden, its page measures itself, and the window
/// takes that height before it is first shown (see `fit`), so it doesn't
/// appear at the wrong size and then jump (issue #10). This is only the
/// fallback, for a page that never reports: tall enough for the tallest card.
#[cfg(target_os = "linux")]
const HEIGHT: f64 = 260.0;
/// Space between the card and the screen edge it sits against.
const MARGIN: f64 = 14.0;
/// Where the user last dragged a card, in logical pixels. One spot for every
/// kind of card: somewhere the user chose to look is where they will look.
/// The key predates reminder cards, which is why it says focus.
const PLACE_KEY: &str = "focus.cardPosition.v1";

/// The window labels of every kind of card.
pub const BREAK: &str = "break";
pub const REMINDER: &str = "reminder";
pub const SAVE: &str = "save-link";
pub const ALL: [&str; 3] = [BREAK, REMINDER, SAVE];

/// A card the user asked for is on its way up, before its window exists.
static ASKED: AtomicBool = AtomicBool::new(false);

/// Whether any card is on screen now, or about to be.
pub fn any_open(app: &AppHandle<Wry>) -> bool {
    ASKED.load(Ordering::SeqCst)
        || ALL
            .iter()
            .any(|label| app.get_webview_window(label).is_some())
}

/// Opens a card at the top of the screen, without taking focus: a reminder
/// that grabbed the keyboard would swallow whatever was being typed.
///
/// `surface` is the page's `?surface=` value. When the card closes, whichever
/// card was waiting gets its turn.
pub fn open(
    app: &AppHandle<Wry>,
    label: &'static str,
    surface: &'static str,
    title: &'static str,
) -> Option<tauri::WebviewWindow<Wry>> {
    let handle = app.clone();
    front::quietly(app, move || {
        build(&handle, label, surface, title, false, None)
    })
    .flatten()
}

/// Opens a card the user just asked for, with the keyboard in it. Another
/// card on screen makes room: what it was about is still waiting where it
/// waits, so it comes back when this one closes. Not to be called on the main
/// thread, where building a window hangs on Windows.
pub fn open_asked(
    app: &AppHandle<Wry>,
    label: &'static str,
    surface: &'static str,
    title: &'static str,
) -> Option<tauri::WebviewWindow<Wry>> {
    ASKED.store(true, Ordering::SeqCst);
    front::remember(app);
    for other in ALL.into_iter().filter(|other| *other != label) {
        if let Some(window) = app.get_webview_window(other) {
            let _ = window.destroy();
        }
    }
    let window = build(app, label, surface, title, true, None);
    ASKED.store(false, Ordering::SeqCst);
    match &window {
        Some(window) => {
            let _ = window.set_focus();
        }
        None => show_waiting(app),
    }
    window
}

/// Opens a card beside the pointer, without taking focus, or moves the one
/// with this label there if it is open. Not to be called on the main thread.
pub fn open_beside_pointer(
    app: &AppHandle<Wry>,
    label: &'static str,
    surface: &'static str,
    title: &'static str,
) -> Option<tauri::WebviewWindow<Wry>> {
    let beside = beside_pointer(app);
    if let Some(window) = app.get_webview_window(label) {
        if let Some(beside) = beside {
            BESIDE.store(true, Ordering::SeqCst);
            forget_lift();
            beside.put(&window);
        }
        return Some(window);
    }
    let handle = app.clone();
    front::quietly(app, move || {
        build(&handle, label, surface, title, false, beside)
    })
    .flatten()
}

fn build(
    app: &AppHandle<Wry>,
    label: &str,
    surface: &str,
    title: &str,
    asked: bool,
    beside: Option<Beside>,
) -> Option<tauri::WebviewWindow<Wry>> {
    let mut builder = WebviewWindowBuilder::new(
        app,
        label,
        WebviewUrl::App(format!("index.html?surface={surface}").into()),
    )
    .title(title)
    .inner_size(WIDTH, beside.map_or(HEIGHT, |_| BESIDE_HEIGHT))
    // Resizable on Linux, where GTK won't resize a fixed-size window; there
    // is no border or title bar to drag it by either way. See `resize`.
    .resizable(cfg!(target_os = "linux"))
    .maximizable(false)
    .minimizable(false)
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .visible_on_all_workspaces(true)
    .skip_taskbar(true)
    .shadow(true)
    // On Linux an unfocused start makes GTK refuse focus, and tao's switch
    // back (on first draw) doesn't happen for this borderless, transparent
    // window on GNOME Wayland: every click then goes to focusing it, and no
    // button ever responds. There the card takes focus like any window.
    .focused(asked || cfg!(target_os = "linux"))
    // Shown by `fit` once sized; see `HEIGHT`.
    .visible(!cfg!(target_os = "linux"));
    // One click presses a button, rather than the first only waking a card
    // that opened behind the app in use.
    #[cfg(target_os = "macos")]
    {
        builder = builder.accept_first_mouse(true);
    }
    let place = beside
        .map(|beside| beside.place)
        .or_else(|| remembered_place(app))
        .or_else(|| default_place(app));
    if let Some(place) = place {
        builder = builder.position(place.x, place.y);
    }
    BESIDE.store(beside.is_some(), Ordering::SeqCst);
    forget_lift();
    match builder.build() {
        Ok(window) => {
            #[cfg(target_os = "linux")]
            show_unfitted(&window);
            let _ = window.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
            #[cfg(target_os = "macos")]
            crate::window::polish_macos_chrome(&window);
            #[cfg(target_os = "windows")]
            crate::window::fit_windows_shadow(&window);
            // Dragged somewhere else, it opens there next time. A drag
            // reports every step, so the latest spot is kept in memory and
            // written once, when the card closes.
            let handle = app.clone();
            let scale = beside.map_or_else(
                || window.scale_factor().unwrap_or(1.0),
                |beside| beside.scale,
            );
            if let Some(beside) = beside {
                beside.put(&window);
            }
            let dragged_to = Mutex::new(None::<Place>);
            window.on_window_event(move |event| match event {
                WindowEvent::Moved(position) => {
                    let place = Place {
                        x: f64::from(position.x) / scale,
                        y: f64::from(position.y) / scale,
                    };
                    // A card lifted to fit its page isn't somewhere the user
                    // chose: the next, smaller card shouldn't open there.
                    if take_lift(place) {
                        return;
                    }
                    forget_lift();
                    // Beside the pointer is no spot for the next card.
                    if BESIDE.load(Ordering::SeqCst) {
                        return;
                    }
                    if let Ok(mut latest) = dragged_to.lock() {
                        *latest = Some(place);
                    }
                }
                WindowEvent::Destroyed => {
                    if let Some(place) = dragged_to.lock().ok().and_then(|latest| *latest)
                        && let Ok(value) = serde_json::to_value(place)
                    {
                        let _ = db::set_json(&handle, PLACE_KEY, &value);
                    }
                    // Off the window's own event, so the next card is built
                    // outside this callback rather than inside it.
                    let next = handle.clone();
                    tauri::async_runtime::spawn(async move { show_waiting(&next) });
                }
                _ => {}
            });
            Some(window)
        }
        Err(error) => {
            eprintln!("sajilo: could not open the {label} card: {error}");
            None
        }
    }
}

/// Where the last card lifted to fit its page was moved to, so the move it
/// causes isn't taken for a drag.
static LIFTED_TO: Mutex<Option<Place>> = Mutex::new(None);
/// How far down the open card stood before it was lifted, so that one grown
/// for a list goes back down when the list closes.
static LIFTED_FROM: Mutex<Option<f64>> = Mutex::new(None);

fn forget_lift() {
    if let Ok(mut from) = LIFTED_FROM.lock() {
        *from = None;
    }
}

/// The height a card beside the pointer opens at: one row.
const BESIDE_HEIGHT: f64 = 75.0;
/// How far from the pointer it opens: near enough to reach, not under it.
const FROM_POINTER: (f64, f64) = (14.0, 18.0);
/// Whether the open card stands beside the pointer.
static BESIDE: AtomicBool = AtomicBool::new(false);

/// A spot beside the pointer, in logical pixels of the pointer's screen, and
/// that screen's scale.
#[derive(Debug, Clone, Copy)]
struct Beside {
    place: Place,
    scale: f64,
}

impl Beside {
    /// Moves `window` there. In physical pixels off macOS, where a logical
    /// position would be read at the scale of the screen the window is leaving
    /// rather than the one it is going to.
    fn put(self, window: &tauri::WebviewWindow<Wry>) {
        let Place { x, y } = self.place;
        let _ = if cfg!(target_os = "macos") {
            window.set_position(tauri::Position::Logical(tauri::LogicalPosition::new(x, y)))
        } else {
            window.set_position(tauri::Position::Physical(tauri::PhysicalPosition::new(
                (x * self.scale).round() as i32,
                (y * self.scale).round() as i32,
            )))
        };
    }
}

/// A screen's usable area, in logical pixels.
#[derive(Debug, Clone, Copy)]
struct Area {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}

/// Where a card goes for a pointer at `pointer`: just below and to its right,
/// or on the other side when that would run off the screen.
fn beside(area: Area, pointer: (f64, f64)) -> Place {
    let (right, bottom) = (area.left + area.width, area.top + area.height);
    let mut x = pointer.0 + FROM_POINTER.0;
    if x + WIDTH > right - MARGIN {
        x = pointer.0 - FROM_POINTER.0 - WIDTH;
    }
    let mut y = pointer.1 + FROM_POINTER.1;
    if y + BESIDE_HEIGHT > bottom - MARGIN {
        y = pointer.1 - FROM_POINTER.1 - BESIDE_HEIGHT;
    }
    Place {
        x: x.min(right - MARGIN - WIDTH).max(area.left + MARGIN),
        y: y.min(bottom - MARGIN - BESIDE_HEIGHT)
            .max(area.top + MARGIN),
    }
}

/// The pointer in the coordinates `monitor_from_point` and a screen's own
/// area are worked out in.
///
/// macOS lays screens out in logical pixels, but the pointer arrives
/// multiplied by the *main* screen's scale whichever screen it is on, so that
/// is what must be divided out: a Retina laptop beside an ordinary monitor
/// would otherwise put the card half a screen away. Windows speaks in
/// physical pixels throughout.
fn pointer_on_desktop(pointer: (f64, f64), main_scale: f64) -> (f64, f64) {
    if cfg!(target_os = "macos") {
        (pointer.0 / main_scale, pointer.1 / main_scale)
    } else {
        pointer
    }
}

fn beside_pointer(app: &AppHandle<Wry>) -> Option<Beside> {
    let raw = app.cursor_position().ok()?;
    let main = app.primary_monitor().ok().flatten();
    let main_scale = main.as_ref().map_or(1.0, tauri::Monitor::scale_factor);
    let on_desktop = pointer_on_desktop((raw.x, raw.y), main_scale);
    let monitor = app
        .monitor_from_point(on_desktop.0, on_desktop.1)
        .ok()
        .flatten()
        .or(main)?;
    let scale = monitor.scale_factor();
    let work = monitor.work_area();
    let area = Area {
        left: f64::from(work.position.x) / scale,
        top: f64::from(work.position.y) / scale,
        width: f64::from(work.size.width) / scale,
        height: f64::from(work.size.height) / scale,
    };
    let pointer = if cfg!(target_os = "macos") {
        on_desktop
    } else {
        (on_desktop.0 / scale, on_desktop.1 / scale)
    };
    Some(Beside {
        place: beside(area, pointer),
        scale,
    })
}

/// Where a card `height` tall goes: at `home`, or lifted just enough for its
/// foot to clear the bottom of the screen.
fn lifted(home: f64, height: f64, top: f64, bottom: f64) -> f64 {
    if home + height > bottom - MARGIN {
        (bottom - MARGIN - height).max(top + MARGIN)
    } else {
        home
    }
}

/// Whether `place` is where a card was just lifted to; forgets it either way.
fn take_lift(place: Place) -> bool {
    let Ok(mut lifted) = LIFTED_TO.lock() else {
        return false;
    };
    lifted
        .take()
        .is_some_and(|to| (to.x - place.x).abs() < 1.5 && (to.y - place.y).abs() < 1.5)
}

/// Fits a card's window to its page's `height`, in logical pixels. A window
/// grows downwards, so a card that would then run past the bottom of the
/// screen — on Windows it opens just above the taskbar — moves up by as much
/// instead of slipping under the taskbar.
///
/// A Linux card is sized while still hidden and shown only then (see
/// `HEIGHT`); after that it is resized like anywhere else, so a part that
/// loads late or a line that wraps differently on one desktop still fits.
pub fn fit(window: &tauri::WebviewWindow<Wry>, height: f64) {
    let first_show = cfg!(target_os = "linux") && !window.is_visible().unwrap_or(true);
    if crate::system::card_probe::enabled() {
        crate::system::card_probe::log(&format!("fit height={height} first_show={first_show}"));
    }
    // The probe's check that a card sized wrong at first corrects itself.
    let height = if first_show && crate::system::card_probe::short() {
        (height - 60.0).max(1.0)
    } else {
        height
    };
    let Ok(Some(monitor)) = window.current_monitor() else {
        resize(window, height);
        if first_show {
            let _ = window.show();
        }
        return;
    };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let top = f64::from(area.position.y) / scale;
    let bottom = top + f64::from(area.size.height) / scale;
    let height = height.min(bottom - top - 2.0 * MARGIN).max(1.0);
    resize(window, height);
    if let Ok(position) = window.outer_position() {
        let x = f64::from(position.x) / scale;
        let y = f64::from(position.y) / scale;
        let home = LIFTED_FROM.lock().ok().and_then(|from| *from).unwrap_or(y);
        let wanted = lifted(home, height, top, bottom);
        if (wanted - y).abs() > 1.0 {
            let place = Place { x, y: wanted };
            if let Ok(mut from) = LIFTED_FROM.lock() {
                *from = (wanted < home).then_some(home);
            }
            if let Ok(mut lifted) = LIFTED_TO.lock() {
                *lifted = Some(place);
            }
            let _ = window.set_position(tauri::LogicalPosition::new(place.x, place.y));
        }
    }
    if first_show {
        let _ = window.show();
    }
}

/// Shows a Linux card that is still hidden after a moment, at its opening
/// height, so a page that never fits itself can't leave a card nobody sees
/// holding back every card after it.
#[cfg(target_os = "linux")]
fn show_unfitted(window: &tauri::WebviewWindow<Wry>) {
    let window = window.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(8000)).await;
        if !window.is_visible().unwrap_or(true) {
            let _ = window.show();
        }
    });
}

/// Sets a card's height. On Linux the card is resizable from the start and
/// never given a min or max size: GTK ignores a resize on a fixed-size
/// window, and min/max hints set in a row with the resize race it, so a card
/// that grew kept its first height and was cut off. A plain resize is enough;
/// the page checks the window took it and asks again if not.
fn resize(window: &tauri::WebviewWindow<Wry>, height: f64) {
    let _ = window.set_size(tauri::LogicalSize::new(WIDTH, height));
}

/// Lets a card that was held back while another was showing come up now.
fn show_waiting(app: &AppHandle<Wry>) {
    crate::commands::reminder_card::show(app);
    crate::commands::focus::sync_card(app);
}

/// Puts a card away for good. Destroyed rather than closed: the app turns a
/// close into a hide so the popover keeps its state, and a hidden card would
/// still count as showing — holding back every card after it.
///
/// A card has the keyboard only if it was clicked, and then the app it was
/// clicked from gets it back — unless the click `opened` a screen of
/// Sajilo's, which is where the user now is.
pub fn dismiss(window: &tauri::WebviewWindow<Wry>, opened: bool) {
    let clicked = window.is_focused().unwrap_or(false);
    let _ = window.destroy();
    if clicked && !opened {
        front::give_back(window.app_handle());
    }
}

/// A remembered card position, in logical pixels.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
struct Place {
    x: f64,
    y: f64,
}

/// The last place a card was dragged to, if a connected screen still shows
/// it: a spot on a monitor since unplugged falls back to the default.
fn remembered_place(app: &AppHandle<Wry>) -> Option<Place> {
    let place: Place = db::get_json(app, PLACE_KEY)
        .ok()
        .flatten()
        .and_then(|value| serde_json::from_value(value).ok())?;
    let monitors = app.available_monitors().ok()?;
    let visible = monitors.iter().any(|monitor| {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        let left = f64::from(area.position.x) / scale;
        let top = f64::from(area.position.y) / scale;
        let right = left + f64::from(area.size.width) / scale;
        let bottom = top + f64::from(area.size.height) / scale;
        // Enough of the card to grab it again, not just a sliver.
        place.x >= left - WIDTH / 2.0
            && place.x + WIDTH / 2.0 <= right
            && place.y >= top
            && place.y + 40.0 <= bottom
    });
    visible.then_some(place)
}

/// Top centre, just under the menu bar or panel; bottom centre on Windows,
/// just above the taskbar. The right-hand corner is where the system stacks
/// its own notifications, which would cover the card. Logical pixels, from the
/// primary monitor's work area so the card never sits under a bar.
fn default_place(app: &AppHandle<Wry>) -> Option<Place> {
    let monitor = app.primary_monitor().ok().flatten()?;
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let left = f64::from(area.position.x) / scale;
    let top = f64::from(area.position.y) / scale;
    let width = f64::from(area.size.width) / scale;
    let height = f64::from(area.size.height) / scale;
    let x = left + (width - WIDTH) / 2.0;
    let y = if cfg!(target_os = "windows") {
        top + height - HEIGHT - MARGIN
    } else {
        top + MARGIN
    };
    Some(Place { x, y })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_beside_the_pointer_stays_on_its_screen_and_off_the_pointer() {
        let screen = Area {
            left: 0.0,
            top: 25.0,
            width: 1440.0,
            height: 875.0,
        };
        // Room below and to the right: that is where it goes.
        let place = beside(screen, (400.0, 300.0));
        assert!((place.x - 414.0).abs() < 0.01 && (place.y - 318.0).abs() < 0.01);
        // At the right edge it opens to the pointer's left instead, and at
        // the bottom above it.
        let corner = beside(screen, (1430.0, 895.0));
        assert!(corner.x + WIDTH <= 1430.0 && corner.y + BESIDE_HEIGHT <= 895.0);
        // A second screen to the left has negative coordinates.
        let left = Area {
            left: -1280.0,
            top: 0.0,
            width: 1280.0,
            height: 720.0,
        };
        for pointer in [(-1279.0, 1.0), (-2.0, 718.0), (-640.0, 360.0)] {
            let Place { x, y } = beside(left, pointer);
            assert!(x >= -1280.0 + MARGIN && x + WIDTH <= -MARGIN, "{pointer:?}");
            assert!(
                y >= MARGIN && y + BESIDE_HEIGHT <= 720.0 - MARGIN,
                "{pointer:?}"
            );
        }
    }

    #[test]
    fn the_pointer_is_read_the_same_on_a_screen_of_another_scale() {
        // A 2x laptop as the main screen, the pointer on a 1x monitor to its
        // left at logical (-1123.8, 311.9), as macOS reported it.
        let raw = (-2247.656, 623.704);
        let read = pointer_on_desktop(raw, 2.0);
        let wanted = if cfg!(target_os = "macos") {
            (-1123.828, 311.852)
        } else {
            raw
        };
        assert!((read.0 - wanted.0).abs() < 0.01 && (read.1 - wanted.1).abs() < 0.01);
    }

    #[test]
    fn a_card_that_grows_lifts_off_the_taskbar_and_goes_back_down() {
        // Just above a taskbar, as a card opens on Windows.
        let (top, bottom) = (0.0, 1040.0);
        let home = bottom - 114.0 - MARGIN;
        assert!((lifted(home, 114.0, top, bottom) - home).abs() < f64::EPSILON);
        // Its folder list open: lifted by what it grew.
        assert!((lifted(home, 300.0, top, bottom) - (bottom - 300.0 - MARGIN)).abs() < 0.01);
        // Closed again, worked out from where it stood, not where it is.
        assert!((lifted(home, 114.0, top, bottom) - home).abs() < f64::EPSILON);
        // Taller than the screen, its head stays in sight.
        assert!((lifted(home, 2000.0, top, bottom) - MARGIN).abs() < f64::EPSILON);
    }
}
