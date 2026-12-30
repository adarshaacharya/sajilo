//! Sends questions to the assistant that teach its models, once a day.
//!
//! **Switched off.** There is no [`server`] in a released build, and without
//! one nothing is kept, sent or offered to be deleted. It gets an address in
//! the same release as a privacy page and a terms page that say what is sent.
//! A development build sends to the one it is told:
//!
//! ```sh
//! cd apps/questions && bun run dev
//! SAJILO_QUESTIONS_SERVER=http://localhost:8787 bun run tauri dev
//! ```
//!
//! With a server, it is still only for who agreed to the terms, has the
//! assistant, and didn't switch the daily count off back when that had a
//! switch. What may go is decided in [`sajilo_core::sharing`], and what waits is
//! in [`crate::assistant::sharing`].

use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use chrono::{NaiveDate, Utc};
use sajilo_api::assistant::{AssistantAction, AssistantReply};
use sajilo_core::focus::Language;
use sajilo_providers::HttpClient;
use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Manager, Wry};

use super::{assistant, telemetry};
use crate::assistant::engine;
use crate::assistant::sharing::{Ending, Outbox, Ready, Said, Turn, Turns};

type Result<T> = std::result::Result<T, String>;

const SOURCE_NAME: &str = "Sajilo shared questions";
/// Outside the folder that follows a Windows account around.
const FOLDER: &str = "questions";

static TURNS: Mutex<Turns> = Mutex::new(Turns::new());
/// The last spoken request, until it is asked.
static HEARD: Mutex<Option<(String, Option<Vec<f32>>)>> = Mutex::new(None);
static OUTBOX: OnceLock<Mutex<Outbox>> = OnceLock::new();
/// One at a time, so what is to be deleted can't be overtaken by a batch that
/// was on its way.
static SENDING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Where questions go.
#[cfg(debug_assertions)]
fn server() -> Option<String> {
    std::env::var("SAJILO_QUESTIONS_SERVER").ok()
}

/// Where questions go: nowhere yet.
#[cfg(not(debug_assertions))]
const fn server() -> Option<String> {
    None
}

/// Whether what is asked here is shared.
fn shares(app: &AppHandle<Wry>) -> bool {
    server().is_some() && assistant::agreed() && assistant::understands() && telemetry::enabled(app)
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

fn outbox(app: &AppHandle<Wry>) -> Option<&'static Mutex<Outbox>> {
    server()?;
    let folder = app.path().app_local_data_dir().ok()?.join(FOLDER);
    Some(OUTBOX.get_or_init(|| Mutex::new(Outbox::open(folder))))
}

fn today() -> NaiveDate {
    Utc::now().date_naive()
}

/// A request was spoken, and is likely asked next.
pub fn heard(app: &AppHandle<Wry>, text: &str, sound: Option<Vec<f32>>) {
    if shares(app) {
        *lock(&HEARD) = Some((text.trim().to_owned(), sound));
    }
}

/// `request` is asked. `names` are the user's own, for the check.
pub fn asked(app: &AppHandle<Wry>, request: &str, names: impl FnOnce() -> Vec<String>) {
    // Corrected by hand, it isn't what the voice says any more.
    let heard = lock(&HEARD)
        .take()
        .filter(|(text, _)| text == request.trim());
    if !shares(app) {
        return;
    }
    let model = engine().map(crate::assistant::Engine::name);
    let mut turn = Turn::new(request.to_owned(), names()).to(model.unwrap_or_default());
    if let Some((_, sound)) = heard {
        turn = turn.said_aloud(sound);
    }
    let over = lock(&TURNS).begin(turn);
    keep(app, over);
}

/// The request came to `reply`, and to `actions` so far.
pub fn came_to(app: &AppHandle<Wry>, actions: &[String], reply: &AssistantReply) {
    let is_change = |action: &AssistantAction| matches!(action, AssistantAction::Change { .. });
    let change = match reply {
        AssistantReply::Act { action, .. } => is_change(action),
        AssistantReply::Unsure { choices } => choices.iter().any(is_change),
        _ => false,
    };
    let over = lock(&TURNS).came_to(actions.to_vec(), change);
    keep(app, over);
}

pub fn ended(ending: Ending) {
    lock(&TURNS).end_as(ending);
}

/// An answer was copied, or its page opened.
#[tauri::command]
pub fn assistant_used() {
    ended(Ending::Used);
}

/// The window went away.
pub fn closed(app: &AppHandle<Wry>) {
    *lock(&HEARD) = None;
    let over = lock(&TURNS).close();
    keep(app, over);
}

/// Checks what is over and keeps what may be shared, without anyone waiting.
fn keep(app: &AppHandle<Wry>, over: impl IntoIterator<Item = Turn>) {
    let over: Vec<Turn> = over.into_iter().collect();
    if over.is_empty() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if !shares(&app) {
            return;
        }
        let Some(outbox) = outbox(&app) else {
            return;
        };
        for turn in over {
            lock(outbox).add(turn, today(), clip);
        }
    });
}

#[cfg(feature = "speech")]
fn clip(sound: &[f32]) -> Option<Vec<u8>> {
    crate::assistant::clip::ogg(sound)
}

/// A build that can't hear has no voice to keep.
#[cfg(not(feature = "speech"))]
const fn clip(_: &[f32]) -> Option<Vec<u8>> {
    None
}

/// The assistant was removed: nothing more is sent.
pub fn stopped(app: &AppHandle<Wry>) {
    lock(&TURNS).close();
    if let Some(outbox) = outbox(app) {
        let _ = lock(outbox).clear();
    }
}

/// Whether anything was shared, or waits to be.
pub fn has_shared(app: &AppHandle<Wry>) -> bool {
    outbox(app).is_some_and(|outbox| lock(outbox).has_shared())
}

/// Deletes what was shared: at once here, and on the server too unless it can't
/// be reached now. Then it is `false`, and tried again every hour.
#[tauri::command]
pub async fn assistant_forget(app: AppHandle<Wry>) -> Result<bool> {
    lock(&TURNS).close();
    let (Some(server), Some(outbox)) = (server(), outbox(&app)) else {
        return Err("Nothing is shared.".to_owned());
    };
    lock(outbox).forget()?;
    let _one = SENDING.lock().await;
    Ok(forget_there(&server, outbox).await)
}

/// Sends what is due. Called after launch and every hour: what couldn't be sent
/// is tried again then.
pub async fn send(app: &AppHandle<Wry>) {
    let (Some(server), Some(outbox)) = (server(), outbox(app)) else {
        return;
    };
    let _one = SENDING.lock().await;
    forget_there(&server, outbox).await;
    if shares(app) {
        let about = About {
            version: app.package_info().version.to_string(),
            language: match crate::prefs::language(app) {
                Language::En => "en",
                Language::Ne => "ne",
            },
        };
        send_there(&server, outbox, &about, today()).await;
    } else {
        let _ = lock(outbox).clear();
    }
}

/// What is the same for a whole batch.
#[derive(Serialize)]
struct About {
    version: String,
    language: &'static str,
}

#[derive(Serialize)]
struct Batch<'a> {
    #[serde(flatten)]
    ready: Ready,
    #[serde(flatten)]
    about: &'a About,
}

/// Whether the server has nothing left to forget.
async fn forget_there(server: &str, outbox: &Mutex<Outbox>) -> bool {
    loop {
        let Some(sender) = lock(outbox).to_forget() else {
            return true;
        };
        let body = json!({ "sender": sender });
        if post(server, "forget", None, body.to_string().into()).await != Said::Taken {
            return false;
        }
        lock(outbox).forgotten(&sender);
    }
}

/// Hands back what the server said to each part.
async fn send_there(
    server: &str,
    outbox: &Mutex<Outbox>,
    about: &About,
    today: NaiveDate,
) -> Vec<Said> {
    let mut answers = Vec::new();
    let ready = lock(outbox).batch(today);
    if let Some(ready) = ready {
        let id = ready.batch.clone();
        let Ok(body) = serde_json::to_vec(&Batch { ready, about }) else {
            return answers;
        };
        let said = post(server, "questions", None, body).await;
        lock(outbox).batch_was(&id, said, today);
        answers.push(said);
    }
    loop {
        let Some((clip, sound)) = lock(outbox).clip(today) else {
            return answers;
        };
        let said = post(server, "clip", Some(&clip.belongs_to), sound).await;
        lock(outbox).clip_was(&clip, said, today);
        answers.push(said);
        if said == Said::Later {
            return answers;
        }
    }
}

async fn post(server: &str, what: &str, clip: Option<&str>, body: Vec<u8>) -> Said {
    let url = format!("{server}/v1/{what}");
    let headers: Vec<_> = clip.map(|name| ("x-clip", name)).into_iter().collect();
    HttpClient::new()
        .post_bytes(SOURCE_NAME, &url, &headers, body)
        .await
        .map_or(Said::Later, Said::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(text: &str, action: &str) -> Turn {
        let mut turns = Turns::new();
        let sound: Vec<f32> = (0..32_000_u16)
            .map(|at| (f32::from(at % 80) / 40.0 - 1.0) * 0.3)
            .collect();
        turns.begin(
            Turn::new(text.to_owned(), Vec::new())
                .to("none".to_owned())
                .said_aloud(Some(sound)),
        );
        turns.came_to(vec![action.to_owned()], false);
        turns.close().remove(0)
    }

    /// Against a real server on this computer:
    ///
    /// ```sh
    /// cd apps/questions && bun run dev
    /// SAJILO_QUESTIONS_SERVER=http://localhost:8787 \
    ///     cargo test -p sajilo-desktop --features speech --lib -- --ignored a_day_with_a_real_server
    /// ```
    #[tokio::test]
    #[ignore = "needs the server of apps/questions"]
    async fn a_day_with_a_real_server() {
        let server = server().expect("SAJILO_QUESTIONS_SERVER");
        let folder = std::env::temp_dir().join(format!("sajilo-{}", uuid::Uuid::new_v4()));
        let outbox = Mutex::new(Outbox::open(folder.clone()));
        let about = About {
            version: "0.0.0".to_owned(),
            language: "ne",
        };
        let holds = |what: &str| {
            let note = std::fs::read_to_string(folder.join("waiting.json")).unwrap();
            let note: serde_json::Value = serde_json::from_str(&note).unwrap();
            !(note[what].is_null() || note[what].as_array().is_some_and(Vec::is_empty))
        };
        for text in ["aaja ko mausam", "bholi ko mausam kasto cha"] {
            lock(&outbox).add(turn(text, "get_weather"), today(), clip);
        }
        assert!(holds("waiting"));

        // Nothing listens there: it waits.
        let said = send_there("http://127.0.0.1:9", &outbox, &about, today()).await;
        assert_eq!(said, [Said::Later]);
        assert!(holds("batch") && !holds("arrived"));

        // The batch, then a clip for each question.
        let said = send_there(&server, &outbox, &about, today()).await;
        assert_eq!(said, [Said::Taken; 3]);
        assert!(holds("arrived") && !holds("batch") && !holds("clips"));
        assert!(lock(&outbox).has_shared());

        lock(&outbox).forget().unwrap();
        assert!(!forget_there("http://127.0.0.1:9", &outbox).await);
        assert!(holds("forget"));
        assert!(forget_there(&server, &outbox).await);
        assert!(!lock(&outbox).has_shared());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
