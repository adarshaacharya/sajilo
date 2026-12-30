//! Where the assistant's window sits: a slim bar that stays where the user
//! put it. What comes of a request opens under the bar, or over it when the
//! bar is low on the screen, so the bar itself never moves.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, LogicalPosition, LogicalSize, WebviewWindow, Wry};

use crate::commands::float_window::Area;
use crate::db;

pub const WIDTH: f64 = 500.0;
/// The bar alone: its text box, the row under it and the border.
pub const BAR: f64 = 98.0;
/// Kept clear of the screen's edges by what opens; the bar can go closer.
const MARGIN: f64 = 12.0;
/// A bar lower than this share of the screen opens upwards.
const LOW: f64 = 0.6;
const KEY: &str = "assistantPlace";
/// How long it takes to get taller or shorter, and how often it moves then.
const GROWS: Duration = Duration::from_millis(200);
const FRAME: Duration = Duration::from_millis(12);

/// Counts the sizes asked for, so that a newer one stops the one on its way.
static SIZE: AtomicU64 = AtomicU64::new(0);

/// The bar's left and top edges.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Spot {
    x: f64,
    y: f64,
}

struct Place {
    /// Where the user put it, if they ever did.
    kept: Option<Spot>,
    read: bool,
    saved: bool,
    /// The bar's top edge since the window was opened, whatever a tall answer
    /// has done to the window.
    here: Option<f64>,
    /// How tall the bar is with one line in it, as its page has it. It gets
    /// taller for a long request.
    slim: Option<f64>,
    /// Which way it opens; settled while only the bar shows.
    up: bool,
    /// The user has hold of it. Any other move is this file's own.
    dragged: bool,
}

static PLACE: Mutex<Place> = Mutex::new(Place {
    kept: None,
    read: false,
    saved: true,
    here: None,
    slim: None,
    up: false,
    dragged: false,
});

/// Where to open: where it was left, when a screen still shows that spot.
pub fn open_at(app: &AppHandle<Wry>) -> Option<(f64, f64)> {
    let mut place = PLACE.lock().unwrap_or_else(PoisonError::into_inner);
    if !place.read {
        place.read = true;
        place.kept = db::get_json(app, KEY)
            .ok()
            .flatten()
            .and_then(|spot| serde_json::from_value(spot).ok());
    }
    place.up = false;
    place.here = None;
    place.slim = None;
    place.dragged = false;
    let spot = place.kept?;
    let areas = app.available_monitors().ok()?;
    let spot = areas
        .iter()
        .map(Area::of)
        .find(|area| shows(area, spot))
        .map(|area| within(&area, spot))?;
    place.here = Some(spot.y);
    Some((spot.x, spot.y))
}

/// The user took hold of it to move it.
pub fn dragged() {
    PLACE.lock().unwrap_or_else(PoisonError::into_inner).dragged = true;
}

pub fn moved(window: &WebviewWindow<Wry>) {
    let mut place = PLACE.lock().unwrap_or_else(PoisonError::into_inner);
    if !place.dragged {
        return;
    }
    if let Some((at, height)) = now(window) {
        let y = if place.up {
            at.y + height - place.slim.unwrap_or(BAR)
        } else {
            at.y
        };
        place.here = Some(y);
        place.kept = Some(Spot { x: at.x, y });
        place.saved = false;
    }
}

/// Writes down where it was dragged to, once it is put away: not on every
/// step of a drag.
pub fn save(app: &AppHandle<Wry>) {
    let Ok(mut place) = PLACE.lock() else { return };
    if place.saved {
        return;
    }
    place.saved = true;
    if let Some(spot) = place.kept.and_then(|spot| serde_json::to_value(spot).ok()) {
        let _ = db::set_json(app, KEY, &spot);
    }
}

/// Makes the window as tall as its page, never taller than the screen: past
/// that its page scrolls. `bar` is how much of that is the bar. `true` when it
/// opens upwards, so the page puts its bar at the bottom.
///
/// `smoothly` where only its lower edge moves. Takes as long as that does:
/// called off the main thread.
pub fn fit(window: &WebviewWindow<Wry>, height: f64, bar: f64, smoothly: bool) -> bool {
    let mine = SIZE.fetch_add(1, Ordering::SeqCst) + 1;
    let bar = bar.max(BAR);
    let area = window
        .current_monitor()
        .ok()
        .flatten()
        .map(|screen| Area::of(&screen));
    let (Some(area), Some((at, before))) = (area, now(window)) else {
        let _ = window.set_size(LogicalSize::new(WIDTH, height.max(bar)));
        return false;
    };
    let height = height.clamp(bar, (area.height - 2.0 * MARGIN).max(bar));
    let mut place = PLACE.lock().unwrap_or_else(PoisonError::into_inner);
    let slim = place.slim.map_or(bar, |slim| slim.min(bar));
    place.slim = Some(slim);
    let here = *place.here.get_or_insert(at.y);
    // Something open keeps its way: it would jump.
    if height <= bar || before <= bar + 1.0 {
        place.up = is_low(&area, here);
    }
    let up = place.up;
    let top = top(&area, here, slim, height, up);
    let moves = (top - at.y).abs() >= 1.0;
    // Its own moves aren't the user's. While only the lower edge moves, the
    // user may well still have hold of it.
    if moves {
        place.dragged = false;
    }
    drop(place);
    if smoothly && !moves {
        grow(window, before, height, mine);
    } else {
        let _ = window.set_size(LogicalSize::new(WIDTH, height));
        if moves {
            let _ = window.set_position(LogicalPosition::new(at.x, top));
        }
    }
    up
}

fn grow(window: &WebviewWindow<Wry>, before: f64, height: f64, mine: u64) {
    let since = Instant::now();
    loop {
        let part = (since.elapsed().as_secs_f64() / GROWS.as_secs_f64()).min(1.0);
        if SIZE.load(Ordering::SeqCst) != mine {
            return;
        }
        // Quick at first, then settling.
        let far = 1.0 - (1.0 - part).powi(3);
        let _ = window.set_size(LogicalSize::new(
            WIDTH,
            (before + (height - before) * far).round(),
        ));
        if part >= 1.0 {
            return;
        }
        std::thread::sleep(FRAME);
    }
}

fn now(window: &WebviewWindow<Wry>) -> Option<(Spot, f64)> {
    let scale = window.scale_factor().ok()?;
    let at = window.outer_position().ok()?;
    let size = window.inner_size().ok()?;
    Some((
        Spot {
            x: f64::from(at.x) / scale,
            y: f64::from(at.y) / scale,
        },
        f64::from(size.height) / scale,
    ))
}

/// Whether enough of the bar is on that screen to see and take hold of.
fn shows(area: &Area, spot: Spot) -> bool {
    let middle = spot.x + WIDTH / 2.0;
    (area.left..area.left + area.width).contains(&middle)
        && (area.top - BAR..area.bottom()).contains(&spot.y)
}

/// All of the bar on the screen.
fn within(area: &Area, spot: Spot) -> Spot {
    let most = |least: f64, most: f64| most.max(least);
    Spot {
        x: spot
            .x
            .clamp(area.left, most(area.left, area.left + area.width - WIDTH)),
        y: spot.y.clamp(area.top, most(area.top, area.bottom() - BAR)),
    }
}

fn is_low(area: &Area, bar: f64) -> bool {
    bar > area.top + area.height * LOW
}

/// The window's top edge with the bar's at `here`: the bar moves only when a
/// tall answer doesn't fit on its side of it. `slim` is the bar with one line:
/// opening upwards, a taller one grows up from the same lower edge.
fn top(area: &Area, here: f64, slim: f64, height: f64, up: bool) -> f64 {
    if height <= slim {
        return here;
    }
    if up {
        (here + slim - height).max(area.top + MARGIN)
    } else {
        here.min(area.bottom() - MARGIN - height)
            .max(area.top.min(here))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area {
        left: 0.0,
        top: 25.0,
        width: 1440.0,
        height: 875.0,
    };
    const SECOND: Area = Area {
        left: 1440.0,
        ..SCREEN
    };

    const fn at(x: f64, y: f64) -> Spot {
        Spot { x, y }
    }

    #[test]
    fn the_bar_stays_and_what_it_shows_opens_beside_it() {
        assert_eq!(top(&SCREEN, 200.0, BAR, 300.0, false), 200.0);
        // Low on the screen, over the bar: its bottom edge stays.
        assert!(is_low(&SCREEN, 800.0) && !is_low(&SCREEN, 200.0));
        assert_eq!(top(&SCREEN, 800.0, BAR, 300.0, true), 800.0 + BAR - 300.0);
        // The bar alone is where it was put, at the very edge too.
        assert_eq!(top(&SCREEN, 802.0, BAR, BAR, true), 802.0);
        assert_eq!(top(&SCREEN, 802.0, BAR, BAR, false), 802.0);
    }

    #[test]
    fn a_tall_answer_moves_up_only_as_far_as_it_has_to() {
        assert_eq!(top(&SCREEN, 500.0, BAR, 500.0, false), 900.0 - 12.0 - 500.0);
        assert_eq!(top(&SCREEN, 600.0, BAR, 851.0, true), 25.0 + 12.0);
    }

    #[test]
    fn a_long_request_keeps_the_bar_on_the_screen() {
        let tall = BAR + 52.0;
        assert_eq!(top(&SCREEN, 200.0, BAR, tall, false), 200.0);
        // At the very bottom it grows up from where its lower edge was.
        assert_eq!(top(&SCREEN, 802.0, BAR, tall, true), 750.0);
    }

    #[test]
    fn a_spot_belongs_to_the_screen_that_shows_it() {
        assert!(shows(&SCREEN, at(400.0, 300.0)));
        assert!(!shows(&SCREEN, at(1600.0, 300.0)));
        assert!(shows(&SECOND, at(1600.0, 300.0)));
        assert!(!shows(&SCREEN, at(400.0, 1200.0)), "a screen now gone");
        // Partly over an edge, it opens whole.
        assert_eq!(within(&SCREEN, at(-80.0, 890.0)), at(0.0, 900.0 - BAR));
    }
}
