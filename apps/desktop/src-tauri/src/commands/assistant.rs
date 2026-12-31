//! The assistant's window: one small window over any app that takes a request,
//! typed or spoken, and shows what came of it.
//!
//! Everything here is a no-op in a build without an engine; see
//! [`crate::assistant`].

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use chrono::{Timelike, Utc};
use sajilo_api::alerts::PriceAlertInput;
use sajilo_api::assistant::{
    AssistantAction, AssistantChange, AssistantDocument, AssistantDue, AssistantHeard,
    AssistantInfo, AssistantMicrophone, AssistantNote, AssistantNumber, AssistantPart,
    AssistantParts, AssistantPerson, AssistantReply, AssistantYes,
};
use sajilo_core::NepaliDate;
use sajilo_core::calendar::bikram_sambat::nepali_date_from;
use sajilo_core::letters::{Word, Written};
use sajilo_core::numerals::to_devanagari_digits;
use sajilo_core::planner::{DayPlan, PlanTime, Reminder};
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, Emitter, Manager, Theme, WebviewWindow, Wry};

use crate::assistant::english::{self, Spoken};
use crate::assistant::gate::Gate;
use crate::assistant::meant::{Meant, Saved, SavedBill, Understood};
use crate::assistant::microphone::{self, Access};
use crate::assistant::own::{Kept, Own, STOPWATCH};
use crate::assistant::parts::{self, Parts, Tried};
use crate::assistant::programs;
use crate::assistant::releases;
use crate::assistant::sharing::Ending;
use crate::assistant::steps::Steps;
use crate::assistant::{End, Ends, Engine, Heard, Request, built, engine, meant, numbers};
use crate::commands::float_window::{self, Floating};
use crate::commands::{
    ask_place, ask_sharing, focus, keeper, notes as note_commands, notify, own_settings, plans,
    price_alerts, radio, reminder_card,
};
use crate::notes;
use crate::system::glass;

type Result<T> = std::result::Result<T, String>;

pub const ASSISTANT: &str = "assistant";
/// Tells a running page it was brought up again, or, with `true`, that the
/// shortcut was pressed there to speak.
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
/// How long today's price is waited for. An alert is asked about without it.
const PRICE_WAIT: Duration = Duration::from_secs(3);

const NO_ENGINE: &str = "This Sajilo has no assistant.";

/// The request being spoken now, if any.
static LISTENING: Mutex<Option<Arc<Ends>>> = Mutex::new(None);
/// Whether macOS lets Sajilo listen. It asks the user the first time, and its
/// question takes the focus as a click elsewhere does.
static ALLOWED: AtomicBool = AtomicBool::new(!cfg!(target_os = "macos"));
/// The changes on screen, waiting for a yes; see [`crate::assistant::gate`].
static GATE: Mutex<Gate> = Mutex::new(Gate::new());
/// What is left of the last request, and which request that was.
static STEPS: Mutex<Option<(u64, Steps)>> = Mutex::new(None);
/// How to take back the changes one request made, while that is still offered:
/// each by a number of its own.
static UNDO: Mutex<Vec<(u32, Undo)>> = Mutex::new(Vec::new());
/// The last spoken request, until another is asked.
static SPOKEN: Mutex<Option<Arc<Spoken>>> = Mutex::new(None);
/// Counts the changes.
static CHANGED: AtomicU32 = AtomicU32::new(0);
/// Whether the window holds something that a click elsewhere mustn't lose; see
/// [`assistant_keep`].
static KEPT: AtomicBool = AtomicBool::new(false);
/// Counts the requests, so a late answer to an earlier one offers nothing.
static ASKED: AtomicU64 = AtomicU64::new(0);
/// When the shortcut went down.
static PRESSED_AT: Mutex<Option<Instant>> = Mutex::new(None);

/// Looks at what is here, at launch, and goes on with a download that the
/// last run of the app left unfinished.
pub fn open_parts(app: &AppHandle<Wry>) {
    releases::this_is(app.package_info().version.to_string());
    if let Ok(resources) = app.path().resource_dir() {
        programs::are_with(&resources);
    }
    // The local folder, not the one that follows a Windows account around:
    // the parts are large, and can be downloaded again.
    let Ok(folder) = app.path().app_local_data_dir() else {
        return;
    };
    let folder = folder.join("assistant");
    let (Some(source), Some(_)) = (parts::source(&folder), built()) else {
        return;
    };
    let (pages, window) = (app.clone(), app.clone());
    // How many parts are here.
    let had = Arc::new(AtomicUsize::new(usize::MAX));
    let here = Arc::clone(&had);
    let parts = parts::open_once(|| {
        Parts::open(
            folder,
            source,
            move |state| {
                let _ = pages.emit(PARTS_CHANGED, state);
                crate::commands::shortcuts::follow_assistant(&pages);
                // The first start on this computer is the slow one. Better now
                // than when the user first asks.
                if state.have.len() > here.swap(state.have.len(), Ordering::SeqCst) {
                    std::thread::spawn(|| engine().map(Engine::wake));
                }
            },
            // Not while someone asks, or is about to: the answer would wait
            // for it, and could come from neither.
            move |part, files| {
                let asking = || {
                    window
                        .get_webview_window(ASSISTANT)
                        .is_some_and(|window| window.is_visible().unwrap_or(false))
                };
                match engine() {
                    Some(engine) if !asking() => engine.try_out(part, files, &asking),
                    _ => Tried::Later,
                }
            },
        )
    });
    had.store(parts.state().have.len(), Ordering::SeqCst);
    parts.go_on();
}

/// Looks for a newer release of what is here, once the signed list is fresh.
pub fn look_for_updates() {
    if let Some(parts) = parts::get() {
        parts.update();
    }
}

fn has(part: AssistantPart) -> bool {
    parts::get().is_some_and(|parts| parts.has(part))
}

/// Requests can be understood: the engine needs nothing more, or the part for
/// it is here.
pub fn understands() -> bool {
    has(AssistantPart::Understands) || engine().is_some_and(Engine::is_complete)
}

/// Whether the terms and privacy page was agreed to.
pub fn agreed() -> bool {
    parts::get().is_some_and(|parts| parts.state().agreed)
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
    parts::get().map(|parts| parts.state())
}

/// Runs `with` off the main thread: it may wait for a file to be let go of.
async fn with_parts(with: impl FnOnce(&Arc<Parts>) -> Result<()> + Send + 'static) -> Result<()> {
    let parts = parts::get().ok_or(NO_ENGINE)?;
    tauri::async_runtime::spawn_blocking(move || with(parts))
        .await
        .map_err(|error| error.to_string())?
}

/// Downloads one part, or whatever is missing. `agreed` says the button
/// pressed just now says that it agrees to the terms and privacy page; without
/// that, or an earlier one, nothing is downloaded.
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
pub async fn assistant_parts_remove(app: AppHandle<Wry>, part: AssistantPart) -> Result<()> {
    with_parts(move |parts| {
        // Windows doesn't remove a file that a program still reads.
        if part == AssistantPart::Understands
            && let Some(engine) = engine()
        {
            engine.rest();
        }
        parts.remove(part)
    })
    .await?;
    if part == AssistantPart::Understands {
        ask_sharing::stopped(&app);
    }
    Ok(())
}

/// Gets the newer release now, however large it is.
#[tauri::command]
pub async fn assistant_update() -> Result<()> {
    with_parts(Parts::update_now).await
}

#[tauri::command]
pub async fn assistant_update_stop() -> Result<()> {
    with_parts(|parts| parts.stop_update()).await
}

/// Not told of this one on Today any more; Settings still has it.
#[tauri::command]
pub async fn assistant_update_hide() -> Result<()> {
    with_parts(|parts| parts.hide_update()).await
}

/// Whether small updates come by themselves.
#[tauri::command]
pub async fn assistant_updates_itself(itself: bool) -> Result<()> {
    with_parts(move |parts| parts.update_itself(itself)).await
}

/// Whether English words are shown in English letters.
#[tauri::command]
pub async fn assistant_english_letters(english: bool) -> Result<()> {
    with_parts(move |parts| parts.write_english_letters(english)).await?;
    // The model is started in another way for it, which takes a while.
    tauri::async_runtime::spawn_blocking(|| engine().map(Engine::wake));
    Ok(())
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
/// The microphone stays off until it is asked for there, or with `listen`:
/// a button with a microphone on it was pressed.
#[tauri::command]
pub fn assistant_open(app: AppHandle<Wry>, listen: Option<bool>) {
    show(&app, listen.unwrap_or(false) && hears());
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
            title: "Sajilo Assistant",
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

/// The shortcut went down, or the desktop ran `--ask` for its own. It opens
/// the window ready to type. Pressed again there, it starts listening, and
/// then ends what is being said; where the engine can't hear, it closes the
/// window, like the quick note's. Whether it opened it.
pub fn shortcut_pressed(app: &AppHandle<Wry>) -> bool {
    if let Ok(mut pressed) = PRESSED_AT.lock() {
        *pressed = Some(Instant::now());
    }
    if end_listening(End::Finish) {
        return false;
    }
    if !float_window::is_up(app, ASSISTANT) {
        show(app, false);
        return true;
    }
    if hears() {
        let _ = app.emit_to(ASSISTANT, SHOWN, true);
    } else {
        put_away(app);
    }
    false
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
                Access::Refused => return Ok(AssistantHeard::Refused.into()),
                Access::Cancelled => return Ok(AssistantHeard::Cancelled.into()),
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
    let heard: Heard = heard?;
    if let AssistantHeard::Words { text } = &heard.came_to {
        *SPOKEN.lock().unwrap_or_else(PoisonError::into_inner) =
            Some(Arc::new(Spoken::new(text, heard.words)));
        ask_sharing::heard(text, heard.sound);
    }
    Ok(heard.came_to)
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

/// Works out what a request asks for, and answers with the first thing of it;
/// [`assistant_next`] has the rest. Reads only: whatever would change something
/// comes back as a card, and waits at the gate for a yes.
#[tauri::command]
pub async fn assistant_ask(app: AppHandle<Wry>, request: String) -> Result<AssistantReply> {
    let request = sajilo_core::limits::clip(&request, sajilo_core::limits::ASK);
    if !understands() {
        return Err("Understanding isn't on this computer.".to_owned());
    }
    withdraw();
    let turn = ASKED.fetch_add(1, Ordering::SeqCst) + 1;
    let request = as_heard(request);
    let window = app.clone();
    let reply = off_main(move || {
        let (engine, mut saved) = (engine().ok_or(NO_ENGINE)?, Now::look(&app)?);
        ask_sharing::asked(&app, &request, || saved.names());
        let mut steps = Steps::new(engine.understand(&saved.request(&request))?);
        let first = steps.next_part().ok_or("There was nothing in the reply.")?;
        Ok((saved.reply(&app, first), steps))
    });
    let (reply, steps) = reply.await?;
    offer(&window, turn, &reply, steps);
    Ok(reply)
}

/// What comes after the thing on screen, now that `results` came of it: one
/// for each action behind it, as JSON. `None` when that was all.
#[tauri::command]
pub async fn assistant_next(
    app: AppHandle<Wry>,
    results: Vec<String>,
) -> Result<Option<AssistantReply>> {
    let turn = ASKED.load(Ordering::SeqCst);
    // Taken, so that the same step can't be answered for twice.
    let Some((_, mut steps)) = STEPS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take_if(|(of, _)| *of == turn)
    else {
        return Ok(None);
    };
    let window = app.clone();
    let next = off_main(move || {
        steps.came_to(results);
        // Read again each time: the last step may have saved something.
        let mut saved = Now::look(&app)?;
        if steps.goes_on() {
            let request = saved.request(steps.text());
            let more = engine().ok_or(NO_ENGINE)?.go_on(&request, steps.done())?;
            steps.add(more);
        }
        Ok(steps
            .next_part()
            .map(|next| (saved.reply(&app, next), steps)))
    });
    let Some((reply, steps)) = next.await? else {
        return Ok(None);
    };
    offer(&window, turn, &reply, steps);
    Ok(Some(reply))
}

/// `request` as it was heard, when it is the last one spoken. Any other ends
/// that one.
fn as_heard(request: String) -> String {
    let mut spoken = SPOKEN.lock().unwrap_or_else(PoisonError::into_inner);
    let heard = spoken
        .as_ref()
        .and_then(|spoken| spoken.heard_as(&request).map(str::to_owned));
    heard.unwrap_or_else(|| {
        *spoken = None;
        request
    })
}

/// The request on screen with its English words in English letters. `None`
/// when it is to stay as it is, as every typed one is.
#[tauri::command]
pub async fn assistant_in_english_letters() -> Result<Option<String>> {
    off_main(|| {
        let spoken = SPOKEN
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        Ok(spoken.and_then(|spoken| {
            spoken
                .written(in_english_letters)
                .map(|written| written.line().to_owned())
        }))
    })
    .await
}

fn in_english_letters(text: &str, heard: &[Word]) -> Option<Written> {
    engine()?.in_english_letters(text, heard)
}

async fn off_main<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| error.to_string())?
}

/// Holds what `reply` would change, and the steps after it. An answer that
/// took so long that something else was asked is never shown.
fn offer(app: &AppHandle<Wry>, turn: u64, reply: &AssistantReply, steps: Steps) {
    let mut gate = GATE.lock().unwrap_or_else(PoisonError::into_inner);
    if ASKED.load(Ordering::SeqCst) == turn {
        gate.offer(reply);
        ask_sharing::came_to(app, steps.named(), reply);
        *STEPS.lock().unwrap_or_else(PoisonError::into_inner) = Some((turn, steps));
    }
}

/// The time, and what the user has saved, as of now.
struct Now {
    today: NepaliDate,
    time: PlanTime,
    plans: Vec<DayPlan>,
    notes: Vec<AssistantNote>,
    bills: Vec<SavedBill>,
    numbers: Vec<AssistantNumber>,
    people: Vec<AssistantPerson>,
    own: Option<Own>,
}

impl Now {
    fn look(app: &AppHandle<Wry>) -> Result<Self> {
        let now = sajilo_core::nepal_time::now();
        let people = people(app).unwrap_or_default();
        Ok(Self {
            today: nepali_date_from(now.date_naive()).map_err(|error| error.to_string())?,
            time: PlanTime {
                hour: now.hour(),
                minute: now.minute(),
            },
            plans: plans::load(app)?,
            // Without them only a note's name is missed.
            notes: note_names(app).unwrap_or_default(),
            bills: open_bills(app).unwrap_or_default(),
            numbers: saved_numbers(app, &people).unwrap_or_default(),
            people,
            own: own_settings::look(app).ok(),
        })
    }

    /// What the user calls their people and their documents.
    fn names(&self) -> Vec<String> {
        let people = self.people.iter().map(|person| person.name.clone());
        let labels = self.numbers.iter().map(|number| number.label.clone());
        people.chain(labels).collect()
    }

    fn request<'a>(&'a self, text: &'a str) -> Request<'a> {
        Request {
            text,
            today: self.today,
            time: self.time,
            plans: &self.plans,
        }
    }

    /// What `understood` comes to, with what has to be fetched for it. Off the
    /// main thread: that can take as long as the internet does.
    fn reply(&mut self, app: &AppHandle<Wry>, understood: Understood) -> AssistantReply {
        // The stations are fetched when their page is first opened, and it may
        // never have been.
        if matches!(understood, Understood::Act(Meant::PlayRadio { .. }))
            && let Some(own) = &mut self.own
            && own.stations.is_empty()
        {
            tauri::async_runtime::block_on(radio::get_stations(app.clone(), None));
            own.stations = radio::names(app);
        }
        let mut reply = self.checked(understood);
        let actions = match &mut reply {
            AssistantReply::Act { action, .. } => std::slice::from_mut(action),
            AssistantReply::Unsure { choices } => choices,
            _ => &mut [],
        };
        for action in actions {
            if let AssistantAction::Change {
                change: AssistantChange::SetPriceAlert { alert, .. },
            } = action
            {
                alert.now = tauri::async_runtime::block_on(async {
                    let price = price_alerts::price_now(app, &alert.item);
                    tokio::time::timeout(PRICE_WAIT, price).await.ok().flatten()
                });
            }
        }
        // Now and not once it is shown: nobody should say yes to words that
        // change under their hand.
        if english::has_own_words(&mut reply) {
            let spoken = SPOKEN
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            if let Some(written) = spoken
                .as_ref()
                .and_then(|spoken| spoken.written(in_english_letters))
            {
                english::put_into(&mut reply, written);
            }
        }
        reply
    }

    fn checked(&self, understood: Understood) -> AssistantReply {
        let saved = Saved {
            plans: &self.plans,
            notes: &self.notes,
            bills: &self.bills,
            numbers: &self.numbers,
            people: &self.people,
            own: self.own.as_ref(),
        };
        meant::checked(understood, saved, self.today)
    }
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

fn people(app: &AppHandle<Wry>) -> Result<Vec<AssistantPerson>> {
    Ok(keeper::people(app)?
        .into_iter()
        .map(|person| AssistantPerson {
            id: person.id,
            name: person.name,
        })
        .collect())
}

fn saved_numbers(app: &AppHandle<Wry>, people: &[AssistantPerson]) -> Result<Vec<AssistantNumber>> {
    Ok(keeper::records(app)?
        .into_iter()
        .filter(|record| !record.number.is_empty())
        .filter_map(|mut record| {
            let document = serde_json::from_value(record.document_type.into()).ok()?;
            let name = match document {
                AssistantDocument::Custom => "name",
                AssistantDocument::Warranty => "product",
                _ => "",
            };
            Some(AssistantNumber {
                document,
                label: record.details.remove(name).unwrap_or_default(),
                number: record.number,
                person: people
                    .iter()
                    .find(|person| Some(&person.id) == record.person_id.as_ref())
                    .cloned(),
            })
        })
        .collect())
}

/// Puts a number among the user's documents, as a new one: another of its
/// kind that is there already stays as it is.
fn keep_number(
    app: &AppHandle<Wry>,
    number: AssistantNumber,
    remind_days: Vec<u32>,
) -> Result<String> {
    let number = numbers::sound(number).ok_or("There is no number to save.")?;
    let detail = |name: &str, value: &str| (name.to_owned(), value.to_owned());
    let details = match number.document {
        AssistantDocument::Custom => {
            vec![
                detail("name", &number.label),
                detail("customKind", "record"),
            ]
        }
        AssistantDocument::Insurance => vec![detail("insuranceType", "other")],
        _ => Vec::new(),
    };
    let document = serde_json::to_value(number.document).map_err(|error| error.to_string())?;
    let id = uuid::Uuid::new_v4().to_string();
    keeper::save_keeper_record(
        app.clone(),
        keeper::KeeperRecordInput {
            id: id.clone(),
            document_type: document.as_str().unwrap_or_default().to_owned(),
            person_id: number.person.map(|person| person.id),
            number: number.number,
            issued_date: None,
            expiry_date: None,
            recurrence: keeper::no_recurrence(),
            remind_days,
            office: String::new(),
            note: String::new(),
            details: details.into_iter().collect(),
            links: Vec::new(),
            custom_fields: Vec::new(),
            created_at: String::new(),
        },
    )?;
    Ok(id)
}

/// How to take a change back.
enum Undo {
    Remove(String),
    PutBack(Box<DayPlan>),
    TakeOut(notes::Added),
    Owe(Box<keeper::KeeperItem>),
    Drink(i32),
    Forget(String),
    Unwatch(String),
    Set(Kept),
}

/// Carries out a change the user was shown and said yes to: the only way the
/// assistant ever saves anything. Answers with the number that takes it back.
#[tauri::command]
pub fn assistant_confirm(app: AppHandle<Wry>, yes: AssistantYes) -> Result<u32> {
    let offered = GATE
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take(&yes)
        .ok_or("Nothing is waiting for a yes.")?;
    match carry_out(&app, yes) {
        Ok(undo) => {
            let id = CHANGED.fetch_add(1, Ordering::SeqCst);
            UNDO.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((id, undo));
            ask_sharing::ended(Ending::Saved);
            notify::reschedule();
            Ok(id)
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
        AssistantYes::MovePlan { id, date, time } => {
            let before = plan_with(app, &id)?;
            // One that had no time had nothing to be reminded at.
            let reminder = before
                .reminder
                .or_else(|| (before.time.is_none() && time.is_some()).then_some(Reminder(0)));
            plans::save(
                app,
                &DayPlan {
                    date,
                    time,
                    reminder,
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
        AssistantYes::SaveNumber {
            number,
            remind_days,
        } => keep_number(app, number, remind_days).map(Undo::Forget),
        AssistantYes::ChangeSetting { setting } => {
            own_settings::change(app, &setting).map(Undo::Set)
        }
        AssistantYes::SetPriceAlert { alert } => price_alerts::put(
            app,
            PriceAlertInput {
                id: None,
                item: alert.item,
                direction: alert.direction,
                price: alert.price,
            },
            alert.now,
        )
        .map(Undo::Unwatch),
        AssistantYes::ResetStopwatch => {
            let before = own_settings::look(app)?.before(&Kept::from([(STOPWATCH.into(), None)]));
            own_settings::write(app, Kept::from([(STOPWATCH.into(), None)]))?;
            Ok(Undo::Set(before))
        }
    }
}

fn plan_with(app: &AppHandle<Wry>, id: &str) -> Result<DayPlan> {
    plans::load(app)?
        .into_iter()
        .find(|plan| plan.id == id)
        .ok_or_else(|| "That plan no longer exists.".to_owned())
}

/// Takes a change back, once.
#[tauri::command]
pub fn assistant_undo(app: AppHandle<Wry>, id: u32) -> Result<()> {
    let undo = {
        let mut undos = UNDO.lock().unwrap_or_else(PoisonError::into_inner);
        let at = undos.iter().position(|(of, _)| *of == id);
        undos.remove(at.ok_or("Nothing to take back.")?).1
    };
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
        Undo::Forget(id) => {
            keeper::delete_keeper_record(app.clone(), id)?;
        }
        Undo::Unwatch(id) => {
            price_alerts::delete_price_alert(app.clone(), id)?;
        }
        Undo::Set(before) => own_settings::write(&app, before)?,
    }
    ask_sharing::ended(Ending::Cancelled);
    notify::reschedule();
    Ok(())
}

/// Nothing on screen is waiting for a yes any more.
fn withdraw() {
    GATE.lock().unwrap_or_else(PoisonError::into_inner).clear();
    *STEPS.lock().unwrap_or_else(PoisonError::into_inner) = None;
    UNDO.lock().unwrap_or_else(PoisonError::into_inner).clear();
}

#[tauri::command]
pub fn assistant_hide(app: AppHandle<Wry>) {
    withdraw();
    *SPOKEN.lock().unwrap_or_else(PoisonError::into_inner) = None;
    ASKED.fetch_add(1, Ordering::SeqCst);
    end_listening(End::Cancel);
    put_away(&app);
}

fn put_away(app: &AppHandle<Wry>) {
    KEPT.store(false, Ordering::Relaxed);
    float_window::hide(app, ASSISTANT);
    ask_sharing::closed(app);
    let _ = app.emit_to(ASSISTANT, HIDDEN, ());
    ask_place::save(app);
    // One that is here waits for this moment.
    look_for_updates();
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
    float_window::when_clicked_away(window.app_handle(), ASSISTANT, focused, |app| {
        if KEPT.load(Ordering::Relaxed) {
            return;
        }
        let listening = LISTENING
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some();
        if listening && !ALLOWED.load(Ordering::Relaxed) {
            return;
        }
        end_listening(End::Cancel);
        put_away(app);
    });
}

/// Puts frosted glass behind the window, `dark` or light, or like the system.
/// Whether there is any: without it the page has to be solid.
#[tauri::command]
pub async fn assistant_glass(window: WebviewWindow<Wry>, dark: Option<bool>) -> bool {
    let theme = dark.map(|dark| if dark { Theme::Dark } else { Theme::Light });
    window.label() == ASSISTANT && glass::put(&window, theme)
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
