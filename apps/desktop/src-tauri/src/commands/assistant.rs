//! The assistant's window: one small window over any app that takes a request,
//! typed or spoken, and shows what came of it.
//!
//! Everything here is a no-op in a build without an engine; see
//! [`crate::assistant`].

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use sajilo_api::assistant::{AssistantHeard, AssistantInfo, AssistantReply};
use tauri::{AppHandle, Emitter, WebviewWindow, Wry};

use crate::assistant::{End, Ends, engine};
use crate::commands::float_window::{self, Floating};

type Result<T> = std::result::Result<T, String>;

pub const ASSISTANT: &str = "assistant";
/// Tells a running page it was brought up again, and whether to listen.
const SHOWN: &str = "sajilo://assistant-shown";
/// The typing view's height; the page then fits the window to what it shows.
const HEIGHT: f64 = 176.0;
/// Keys down for longer than this are being held to talk, so letting go ends
/// the request. Shorter is a tap, and it ends by itself.
const HOLD: Duration = Duration::from_millis(400);

const NO_ENGINE: &str = "This Sajilo has no assistant.";

/// The request being spoken now, if any.
static LISTENING: Mutex<Option<Arc<Ends>>> = Mutex::new(None);
/// When the shortcut went down.
static PRESSED_AT: Mutex<Option<Instant>> = Mutex::new(None);

/// Whether this build has an assistant, and what it can do. The button, the
/// setting and the window's microphone show only by this.
#[tauri::command]
pub fn assistant_info() -> Option<AssistantInfo> {
    engine().map(|engine| AssistantInfo {
        hears: engine.hearing().is_some(),
        stand_in: engine.is_stand_in(),
    })
}

/// Opens the window ready to type: the button in the header, and the tray.
#[tauri::command]
pub fn assistant_open(app: AppHandle<Wry>) {
    show(&app, false);
}

fn show(app: &AppHandle<Wry>, listen: bool) {
    let Some(engine) = engine() else { return };
    let listen = listen && engine.hearing().is_some();
    end_listening(End::Cancel);
    // The popover would lie over it, and has been left for this. Pinned, it
    // stays where the user put it.
    if !crate::window::is_kept()
        && let Some(main) = crate::window::main_window(app)
        && main.is_visible().unwrap_or(false)
    {
        crate::window::hide(&main);
    }
    let again = float_window::show(
        app,
        &Floating {
            label: ASSISTANT,
            title: "Sajilo — Ask",
            query: if listen {
                "surface=assistant&listen"
            } else {
                "surface=assistant"
            },
            height: HEIGHT,
        },
    );
    if again {
        let _ = app.emit_to(ASSISTANT, SHOWN, listen);
    }
}

/// The shortcut went down, or the desktop ran `--ask` for its own: starts
/// listening, or ends what is being said. Where the engine can't hear, it
/// opens and closes the window, like the quick note's.
pub fn shortcut_pressed(app: &AppHandle<Wry>) {
    if let Ok(mut pressed) = PRESSED_AT.lock() {
        *pressed = Some(Instant::now());
    }
    if end_listening(End::Finish) {
        return;
    }
    let hears = engine().is_some_and(|engine| engine.hearing().is_some());
    if !hears && float_window::is_up(app, ASSISTANT) {
        float_window::hide(app, ASSISTANT);
    } else {
        show(app, true);
    }
}

/// The shortcut was let go: after a hold, that ends the request.
pub fn shortcut_released(_app: &AppHandle<Wry>) {
    let held = PRESSED_AT
        .lock()
        .ok()
        .and_then(|mut pressed| pressed.take())
        .is_some_and(|pressed| pressed.elapsed() >= HOLD);
    if held {
        end_listening(End::Finish);
    }
}

/// Ends the request being spoken. `false` when there was none.
fn end_listening(end: End) -> bool {
    LISTENING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .inspect(|ends| ends.end(end))
        .is_some()
}

/// Listens for one request and returns its words. One at a time: starting
/// again cancels the one before.
#[tauri::command]
pub async fn assistant_listen() -> Result<AssistantHeard> {
    let ends = Arc::new(Ends::default());
    end_listening(End::Cancel);
    *LISTENING.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&ends));
    let heard = {
        let ends = Arc::clone(&ends);
        tauri::async_runtime::spawn_blocking(move || {
            engine()
                .and_then(|engine| engine.hearing())
                .ok_or(NO_ENGINE)?
                .hear(&ends)
        })
        .await
        .map_err(|error| error.to_string())?
    };
    let mut listening = LISTENING.lock().unwrap_or_else(PoisonError::into_inner);
    if listening
        .as_ref()
        .is_some_and(|now| Arc::ptr_eq(now, &ends))
    {
        *listening = None;
    }
    drop(listening);
    heard
}

/// Stops listening: `keep` what was said so far, or forget it because typing
/// began.
#[tauri::command]
pub fn assistant_listen_end(keep: bool) {
    end_listening(if keep { End::Finish } else { End::Cancel });
}

/// Works out what a request asks for. Reads only: whatever would save
/// something comes back as a plan for the user to say yes to.
#[tauri::command]
pub async fn assistant_ask(request: String) -> Result<AssistantReply> {
    let request = sajilo_core::limits::clip(&request, sajilo_core::limits::ASK);
    let today =
        sajilo_core::calendar::bikram_sambat::nepali_date_from(sajilo_core::nepal_time::today())
            .map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        engine().ok_or(NO_ENGINE)?.understand(&request, today)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn assistant_hide(app: AppHandle<Wry>) {
    end_listening(End::Cancel);
    float_window::hide(&app, ASSISTANT);
}

/// Puts the window away when the user clicks somewhere else.
pub fn focus_changed(window: &tauri::Window<Wry>, focused: bool) {
    if float_window::clicked_away(ASSISTANT, focused) {
        end_listening(End::Cancel);
        let _ = window.hide();
    }
}

/// Fits the window to what it shows now.
#[tauri::command]
pub fn assistant_fit(window: WebviewWindow<Wry>, height: f64) {
    if window.label() == ASSISTANT {
        float_window::fit(&window, height);
    }
}
