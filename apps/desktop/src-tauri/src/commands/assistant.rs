//! The assistant's window: one small window over any app that takes a request,
//! typed or spoken, and shows what came of it.
//!
//! Everything here is a no-op in a build without an engine; see
//! [`crate::assistant`].

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use chrono::{Timelike, Utc};
use sajilo_api::assistant::{
    AssistantDue, AssistantHeard, AssistantInfo, AssistantMicrophone, AssistantNote, AssistantPart,
    AssistantParts, AssistantReply, AssistantYes,
};
use sajilo_core::numerals::to_devanagari_digits;
use sajilo_core::planner::{DayPlan, PlanTime, Reminder};
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, Wry};

use crate::assistant::gate::Gate;
use crate::assistant::meant::{Saved, SavedBill};
use crate::assistant::microphone::{self, Access};
use crate::assistant::parts::{self, Parts};
use crate::assistant::{End, Ends, Engine, Request, engine, meant};
use crate::commands::float_window::{self, Floating};
use crate::commands::{
    ask_place, focus, keeper, notes as note_commands, notify, plans, reminder_card,
};
use crate::notes;

type Result<T> = std::result::Result<T, String>;

pub const ASSISTANT: &str = "assistant";
/// Tells a running page it was brought up again, and whether to listen.
const SHOWN: &str = "sajilo://assistant-shown";
/// Sent when it went away, so that it comes back as the bar alone.
const HIDDEN: &str = "sajilo://assistant-hidden";
/// Tells every page what of the assistant is here, whenever that changes.
const PARTS_CHANGED: &str = "sajilo://assistant-parts";
/// Where the download is offered, and later undone.
const SETTINGS: &str = "/settings/assistant";
/// Keys down for longer than this are being held to talk, so letting go ends
/// the request. Shorter is a tap, and it ends by itself.
const HOLD: Duration = Duration::from_millis(400);

const NO_ENGINE: &str = "This Sajilo has no assistant.";

/// The request being spoken now, if any.
static LISTENING: Mutex<Option<Arc<Ends>>> = Mutex::new(None);
/// Whether macOS lets Sajilo listen. It asks the user the first time, and its
/// question takes the focus as a click elsewhere does.
static ALLOWED: AtomicBool = AtomicBool::new(!cfg!(target_os = "macos"));
/// The changes on screen, waiting for a yes; see [`crate::assistant::gate`].
static GATE: Mutex<Gate> = Mutex::new(Gate::new());
/// How to take back the last change, while it is still offered.
static UNDO: Mutex<Option<Undo>> = Mutex::new(None);
/// Whether the window holds something that a click elsewhere mustn't lose; see
/// [`assistant_keep`].
static KEPT: AtomicBool = AtomicBool::new(false);
/// Counts the requests, so a late answer to an earlier one offers nothing.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// When the shortcut went down.
static PRESSED_AT: Mutex<Option<Instant>> = Mutex::new(None);

/// What is on this computer. Empty in a build without an engine.
static PARTS: OnceLock<Arc<Parts>> = OnceLock::new();

/// Looks at what is here, at launch, and goes on with a download that the
/// last run of the app left unfinished.
pub fn open_parts(app: &AppHandle<Wry>) {
    let (Some(source), Some(_)) = (parts::source(), engine()) else {
        return;
    };
    // The local folder, not the one that follows a Windows account around:
    // the parts are large, and can be downloaded again.
    let Ok(folder) = app.path().app_local_data_dir() else {
        return;
    };
    let pages = app.clone();
    let parts = PARTS.get_or_init(|| {
        Arc::new(Parts::open(
            folder.join("assistant"),
            source,
            move |state| {
                let _ = pages.emit(PARTS_CHANGED, state);
                crate::commands::shortcuts::follow_assistant(&pages);
            },
        ))
    });
    parts.go_on();
}

fn has(part: AssistantPart) -> bool {
    PARTS.get().is_some_and(|parts| parts.has(part))
}

/// Requests can be understood: the engine needs nothing more, or the part for
/// it is here.
pub fn understands() -> bool {
    has(AssistantPart::Understands) || engine().is_some_and(Engine::is_complete)
}

/// Whether it can say an answer aloud.
fn speaks() -> bool {
    engine().is_some_and(|engine| engine.speaking().is_some())
}

/// It can listen: this engine knows how, and has what it needs.
fn hears() -> bool {
    engine().is_some_and(|engine| {
        engine.hearing().is_some() && (engine.is_complete() || has(AssistantPart::Hears))
    })
}

/// Whether this build has an assistant, and what it can do. The button, the
/// setting and the window's microphone show only by this.
#[tauri::command]
pub fn assistant_info() -> Option<AssistantInfo> {
    engine().map(|engine| AssistantInfo {
        ready: understands(),
        hears: hears(),
        speaks: speaks(),
        stand_in: engine.is_stand_in(),
        build: option_env!("SAJILO_TRY_BUILD").map(str::to_owned),
    })
}

/// What of the assistant is on this computer, and what is on its way.
#[tauri::command]
pub fn assistant_parts() -> Option<AssistantParts> {
    PARTS.get().map(|parts| parts.state())
}

/// Runs `with` off the main thread: it may wait for a file to be let go of.
async fn with_parts(with: impl FnOnce(&Arc<Parts>) -> Result<()> + Send + 'static) -> Result<()> {
    let parts = PARTS.get().ok_or(NO_ENGINE)?;
    tauri::async_runtime::spawn_blocking(move || with(parts))
        .await
        .map_err(|error| error.to_string())?
}

/// Downloads one part, or whatever is missing. `agreed` says the terms and
/// privacy page was ticked just now; without that, or an earlier tick,
/// nothing is downloaded.
#[tauri::command]
pub async fn assistant_parts_get(part: Option<AssistantPart>, agreed: bool) -> Result<()> {
    with_parts(move |parts| parts.get(part, agreed)).await
}

#[tauri::command]
pub async fn assistant_parts_pause() -> Result<()> {
    with_parts(|parts| parts.pause()).await
}

#[tauri::command]
pub async fn assistant_parts_resume() -> Result<()> {
    with_parts(|parts| parts.resume()).await
}

#[tauri::command]
pub async fn assistant_parts_cancel() -> Result<()> {
    with_parts(|parts| parts.cancel()).await
}

/// Removes a part from this computer; understanding takes the others along.
#[tauri::command]
pub async fn assistant_parts_remove(part: AssistantPart) -> Result<()> {
    with_parts(move |parts| parts.remove(part)).await
}

/// Answers in this voice from now on.
#[tauri::command]
pub async fn assistant_voice(voice: AssistantPart) -> Result<()> {
    with_parts(move |parts| parts.speak_as(voice)).await
}

/// The offer to download it was turned down, so it isn't made again.
#[tauri::command]
pub async fn assistant_decline() -> Result<()> {
    with_parts(|parts| parts.decline()).await
}

/// It answered something, so it needn't be shown how it works any more.
#[tauri::command]
pub async fn assistant_met() -> Result<()> {
    with_parts(|parts| parts.met()).await
}

/// Opens where the computer keeps what a microphone needs: whether Sajilo may
/// listen, when that was `refused`, or which microphone it listens to.
#[tauri::command]
pub fn assistant_sound_settings(refused: bool) -> Result<()> {
    let page = microphone::settings(refused).ok_or("This computer has no such page.")?;
    crate::system::open_link::open_link(page)
}

/// Opens the window ready to type: the button in the header, and the tray.
/// With `listen`, ready to be spoken to.
#[tauri::command]
pub fn assistant_open(app: AppHandle<Wry>, listen: Option<bool>) {
    show(&app, listen.unwrap_or(false));
}

fn show(app: &AppHandle<Wry>, listen: bool) {
    let Some(engine) = engine() else {
        return;
    };
    // Nothing to ask yet: to where it can be downloaded.
    if !understands() {
        reminder_card::open_screen(app.clone(), SETTINGS.to_owned());
        return;
    }
    let listen = listen && hears();
    engine.wake();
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
            width: ask_place::WIDTH,
            height: ask_place::BAR,
            at: ask_place::open_at(app),
        },
    );
    if again {
        let _ = app.emit_to(ASSISTANT, SHOWN, listen);
    }
}

/// The shortcut went down, or the desktop ran `--ask` for its own: starts
/// listening, or ends what is being said. Where the engine can't hear, it
/// opens and closes the window, like the quick note's. Whether it opened it.
pub fn shortcut_pressed(app: &AppHandle<Wry>) -> bool {
    if let Ok(mut pressed) = PRESSED_AT.lock() {
        *pressed = Some(Instant::now());
    }
    if end_listening(End::Finish) {
        return false;
    }
    if !hears() && float_window::is_up(app, ASSISTANT) {
        put_away(app);
        false
    } else {
        show(app, true);
        true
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
/// again cancels the one before. Says on `microphone` what it
/// does meanwhile.
#[tauri::command]
pub async fn assistant_listen(microphone: Channel<AssistantMicrophone>) -> Result<AssistantHeard> {
    if !hears() {
        return Err("Hearing isn't on this computer.".to_owned());
    }
    let ends = Arc::new(Ends::default());
    end_listening(End::Cancel);
    *LISTENING.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::clone(&ends));
    let heard = {
        let ends = Arc::clone(&ends);
        tauri::async_runtime::spawn_blocking(move || {
            let hearing = engine()
                .and_then(|engine| engine.hearing())
                .ok_or(NO_ENGINE)?;
            match microphone::access(&ends, || {
                let _ = microphone.send(AssistantMicrophone::Asks);
            }) {
                Access::Allowed => {}
                Access::Refused => return Ok(AssistantHeard::Refused),
                Access::Cancelled => return Ok(AssistantHeard::Cancelled),
            }
            ALLOWED.store(true, Ordering::Relaxed);
            hearing.hear(&ends, &|now| {
                let _ = microphone.send(now);
            })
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

/// A WAV file of a voice saying `text`, for an answer to a spoken request. A
/// Nepali voice reads 5 as "five" and ५ as "pãch".
#[tauri::command]
pub async fn assistant_say(text: String) -> Result<Response> {
    let text = sajilo_core::limits::clip(&text, sajilo_core::limits::ASK);
    tauri::async_runtime::spawn_blocking(move || {
        engine()
            .and_then(|engine| engine.speaking())
            .ok_or("There is no voice on this computer.")?
            .say(&to_devanagari_digits(&text))
            .map(Response::new)
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Stops listening: `keep` what was said so far, or forget it because typing
/// began.
#[tauri::command]
pub fn assistant_listen_end(keep: bool) {
    end_listening(if keep { End::Finish } else { End::Cancel });
}

/// Works out what a request asks for. Reads only: whatever would change
/// something comes back as a card, and waits at the gate for a yes.
#[tauri::command]
pub async fn assistant_ask(app: AppHandle<Wry>, request: String) -> Result<AssistantReply> {
    let request = sajilo_core::limits::clip(&request, sajilo_core::limits::ASK);
    if !understands() {
        return Err("Understanding isn't on this computer.".to_owned());
    }
    withdraw();
    let turn = ASKED.fetch_add(1, Ordering::SeqCst) + 1;
    let now = sajilo_core::nepal_time::now();
    let today = sajilo_core::calendar::bikram_sambat::nepali_date_from(now.date_naive())
        .map_err(|error| error.to_string())?;
    let reply = tauri::async_runtime::spawn_blocking(move || {
        let plans = plans::load(&app)?;
        // Without them only a note's name is missed.
        let notes = note_names(&app).unwrap_or_default();
        let bills = open_bills(&app).unwrap_or_default();
        let understood = engine().ok_or(NO_ENGINE)?.understand(&Request {
            text: &request,
            today,
            time: PlanTime {
                hour: now.hour(),
                minute: now.minute(),
            },
            plans: &plans,
        })?;
        let saved = Saved {
            plans: &plans,
            notes: &notes,
            bills: &bills,
        };
        Ok::<_, String>(meant::checked(understood, saved, today))
    })
    .await
    .map_err(|error| error.to_string())??;
    // An answer that took so long that something else was asked is never shown.
    let mut gate = GATE.lock().unwrap_or_else(PoisonError::into_inner);
    if ASKED.load(Ordering::SeqCst) == turn {
        gate.offer(&reply);
    }
    Ok(reply)
}

fn note_names(app: &AppHandle<Wry>) -> Result<Vec<AssistantNote>> {
    let names = notes::names(&note_commands::connection(app)?)?;
    Ok(names
        .into_iter()
        .map(|(id, title)| AssistantNote { id, title })
        .collect())
}

/// The reminders that were made as a bill of some kind.
fn open_bills(app: &AppHandle<Wry>) -> Result<Vec<SavedBill>> {
    keeper::open_items(app)?
        .into_iter()
        .filter_map(|item| {
            let service = item.template.clone()?;
            Some(keeper::due_and_next(&item).map(|(due, next)| SavedBill {
                service,
                due: AssistantDue {
                    id: item.id,
                    title: item.title,
                    due,
                    next,
                },
            }))
        })
        .collect()
}

/// How to take a change back.
enum Undo {
    Remove(String),
    PutBack(Box<DayPlan>),
    TakeOut(notes::Added),
    Owe(Box<keeper::KeeperItem>),
    Drink(i32),
}

/// Carries out a change the user was shown and said yes to: the only way the
/// assistant ever saves anything.
#[tauri::command]
pub fn assistant_confirm(app: AppHandle<Wry>, yes: AssistantYes) -> Result<()> {
    let offered = GATE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take(&yes)
        .ok_or("Nothing is waiting for a yes.")?;
    match carry_out(&app, yes) {
        Ok(undo) => {
            *UNDO.lock().unwrap_or_else(PoisonError::into_inner) = Some(undo);
            notify::reschedule();
            Ok(())
        }
        Err(error) => {
            GATE.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .put_back(offered);
            Err(error)
        }
    }
}

fn carry_out(app: &AppHandle<Wry>, yes: AssistantYes) -> Result<Undo> {
    match yes {
        AssistantYes::SavePlan { plan } => {
            let plan = meant::sound_plan(plan).ok_or("That plan has no title, day or time.")?;
            let id = uuid::Uuid::new_v4().to_string();
            plans::save(
                app,
                &DayPlan {
                    id: id.clone(),
                    date: plan.date,
                    title: plan.title,
                    time: plan.time,
                    reminder: plan.reminder.map(Reminder),
                    note: String::new(),
                    recurrence: plan.recurrence,
                    created_at: Utc::now(),
                    done: std::collections::BTreeSet::default(),
                }
                .normalised(),
            )?;
            Ok(Undo::Remove(id))
        }
        AssistantYes::MovePlan { id, date } => {
            let before = plan_with(app, &id)?;
            plans::save(
                app,
                &DayPlan {
                    date,
                    ..before.clone()
                },
            )?;
            Ok(Undo::PutBack(Box::new(before)))
        }
        AssistantYes::RemovePlan { id } => {
            let before = plan_with(app, &id)?;
            plans::delete(app, &id)?;
            Ok(Undo::PutBack(Box::new(before)))
        }
        AssistantYes::TickPlan { id, date } => {
            let before = plan_with(app, &id)?;
            let mut done = before.clone();
            done.set_done_on(date, true);
            plans::save(app, &done)?;
            Ok(Undo::PutBack(Box::new(before)))
        }
        AssistantYes::AddNote { text, to } => {
            let now = sajilo_core::nepal_time::now();
            let added = notes::add_to(
                &mut note_commands::connection(app)?,
                to.as_deref(),
                &text,
                note_commands::today_bs()?,
                now.hour() * 60 + now.minute(),
                crate::prefs::language(app),
                Utc::now(),
            )?;
            note_commands::changed(app, Some(&added.id));
            Ok(Undo::TakeOut(added))
        }
        AssistantYes::PayBill { id } => {
            let before = keeper::settle(app, &id)?;
            Ok(Undo::Owe(Box::new(before)))
        }
        AssistantYes::LogWater { glasses } => {
            focus::log_glasses(app, glasses)?;
            Ok(Undo::Drink(-glasses))
        }
    }
}

fn plan_with(app: &AppHandle<Wry>, id: &str) -> Result<DayPlan> {
    plans::load(app)?
        .into_iter()
        .find(|plan| plan.id == id)
        .ok_or_else(|| "That plan no longer exists.".to_owned())
}

/// Takes the last change back, once.
#[tauri::command]
pub fn assistant_undo(app: AppHandle<Wry>) -> Result<()> {
    let undo = UNDO
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .ok_or("Nothing to take back.")?;
    match undo {
        Undo::Remove(id) => plans::delete(&app, &id)?,
        Undo::PutBack(plan) => plans::save(&app, &plan)?,
        Undo::TakeOut(added) => {
            notes::take_back(&mut note_commands::connection(&app)?, &added, Utc::now())?;
            note_commands::changed(&app, Some(&added.id));
        }
        Undo::Owe(bill) => keeper::unsettle(&app, &bill)?,
        Undo::Drink(glasses) => {
            focus::log_glasses(&app, glasses)?;
        }
    }
    notify::reschedule();
    Ok(())
}

/// Nothing on screen is waiting for a yes any more.
fn withdraw() {
    GATE.lock().unwrap_or_else(PoisonError::into_inner).clear();
}

#[tauri::command]
pub fn assistant_hide(app: AppHandle<Wry>) {
    withdraw();
    ASKED.fetch_add(1, Ordering::SeqCst);
    end_listening(End::Cancel);
    put_away(&app);
}

fn put_away(app: &AppHandle<Wry>) {
    KEPT.store(false, Ordering::Relaxed);
    float_window::hide(app, ASSISTANT);
    let _ = app.emit_to(ASSISTANT, HIDDEN, ());
    ask_place::save(app);
}

/// Whether the window stays when the user clicks somewhere else: an answer is
/// often wanted beside the work it was asked for. The empty bar goes away.
#[tauri::command]
pub fn assistant_keep(keep: bool) {
    KEPT.store(keep, Ordering::Relaxed);
}

/// Moves the window with the pointer, from any empty part of its page.
#[tauri::command]
pub fn assistant_drag(window: WebviewWindow<Wry>) {
    if window.label() == ASSISTANT {
        float_window::dragged(ASSISTANT);
        ask_place::dragged();
        let _ = window.start_dragging();
    }
}

/// The window is somewhere else now.
pub fn window_moved(window: &tauri::Window<Wry>) {
    if let Some(window) = window.get_webview_window(ASSISTANT) {
        ask_place::moved(&window);
    }
}

/// Sajilo is closing.
pub fn quitting() {
    end_listening(End::Cancel);
    if let Some(engine) = engine() {
        engine.rest();
    }
}

/// Puts the window away when the user clicks somewhere else.
pub fn focus_changed(window: &tauri::Window<Wry>, focused: bool) {
    if float_window::clicked_away(ASSISTANT, focused) && !KEPT.load(Ordering::Relaxed) {
        let listening = LISTENING
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some();
        if listening && !ALLOWED.load(Ordering::Relaxed) {
            return;
        }
        end_listening(End::Cancel);
        put_away(window.app_handle());
    }
}

/// Fits the window to what it shows now, `smoothly` or at once. `true` when it
/// opens upwards, and the page's bar belongs at the bottom.
#[tauri::command]
pub async fn assistant_fit(
    window: WebviewWindow<Wry>,
    height: f64,
    bar: f64,
    smoothly: bool,
) -> bool {
    window.label() == ASSISTANT && ask_place::fit(&window, height, bar, smoothly)
}
