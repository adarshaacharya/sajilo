//! The save card, which comes up in two ways.
//!
//! "Save copied link" saves the link first; the card then says where it went
//! and takes a few words, another folder, a reminder, or Undo. Closing it, any
//! way at all, loses nothing. It is a card like a break or a reminder
//! (`system::card_window`), with two differences, both because the user asked
//! for it: it takes the keyboard, and it doesn't wait behind another card.
//!
//! A link copied in any app (`link_watch`) only has the card offer to save it.
//! Nobody asked for that one, so it leaves the keyboard alone, never pushes
//! another card aside, and left alone it goes and nothing is saved. It opens
//! beside the pointer, where the link was copied, and pressing Save turns it
//! into the card above without moving it.
//!
//! What the card holds lives here rather than in its page, so words typed on
//! it are kept however its window goes away. Saving itself is
//! `crate::notes::save_link`, which knows of neither the clipboard nor this.

use std::sync::{Mutex, MutexGuard, PoisonError};

use chrono::{DateTime, Utc};
use rusqlite::Connection;
use sajilo_api::links::{LinkCardState, LinkCardTime, LinkCardView, LinkSaved};
use sajilo_core::nepal_time;
use sajilo_core::notes::{LinkError, web_address};
use tauri::{AppHandle, Emitter, Manager, WindowEvent, Wry};

use super::notes::{changed, clock, connection, reminder_time};
use crate::notes::{self, Clock, LINKS_FOLDER, Result};
use crate::system::card_window;

/// Tells a card already on screen that it now holds another link.
const CHANGED_EVENT: &str = "sajilo://link-card-changed";
/// The three times "Remind me" offers.
const TIMES: [&str; 3] = ["hour", "evening", "tomorrow"];

/// What the card is about, for as long as it is open.
#[derive(Debug, Clone)]
struct Card {
    state: LinkCardState,
    /// The address on offer, not saved.
    offered: Option<String>,
    link: Option<LinkSaved>,
    /// Words typed and not yet written to the link.
    typed: Option<String>,
    /// Which of [`TIMES`] was picked here.
    remind: Option<String>,
}

impl Card {
    const fn without_link(state: LinkCardState) -> Self {
        Self {
            state,
            offered: None,
            link: None,
            typed: None,
            remind: None,
        }
    }

    /// Offers to save `address`, unless it is saved already.
    fn offering(connection: &Connection, address: String) -> Option<Self> {
        match notes::link_is_saved(connection, &address) {
            Ok(false) => Some(Self {
                offered: Some(address),
                ..Self::without_link(LinkCardState::Offered)
            }),
            _ => None,
        }
    }

    /// Saves `text` if it is a web address; otherwise a card that says why
    /// not. `None` is a clipboard with no text on it.
    fn saving(connection: &mut Connection, text: Option<&str>, now: DateTime<Utc>) -> Self {
        let Some(text) = text.filter(|text| !text.trim().is_empty()) else {
            return Self::without_link(LinkCardState::Nothing);
        };
        match web_address(text) {
            Err(LinkError::NotWeb) => Self::without_link(LinkCardState::NotWeb),
            Err(LinkError::TooLong) => Self::without_link(LinkCardState::TooLong),
            Ok(address) => notes::save_link(connection, address, "", None, now).map_or_else(
                |_| Self::without_link(LinkCardState::Failed),
                |link| Self {
                    state: saved_state(&link),
                    offered: None,
                    link: Some(link),
                    typed: None,
                    remind: None,
                },
            ),
        }
    }

    /// Its link, unless Undo took it back.
    fn kept(&self) -> Option<&LinkSaved> {
        self.link
            .as_ref()
            .filter(|_| self.state != LinkCardState::Removed)
    }

    fn id(&self) -> Result<String> {
        self.kept()
            .map(|link| link.id.clone())
            .ok_or_else(|| "That link no longer exists.".to_owned())
    }

    /// Writes the words typed since the last time, if they changed. True when
    /// something was written.
    fn keep_words(&mut self, connection: &mut Connection, now: DateTime<Utc>) -> Result<bool> {
        let (Some(link), Some(typed)) = (self.kept().cloned(), self.typed.clone()) else {
            return Ok(false);
        };
        if typed.trim() == link.words {
            self.typed = None;
            return Ok(false);
        }
        // By its id, so clearing the words clears them too.
        let edited = notes::edit_link(connection, &link.id, &link.address, &typed, now)?;
        self.typed = None;
        self.link = Some(LinkSaved {
            words: edited.words,
            ..link
        });
        Ok(true)
    }

    fn move_to(&mut self, connection: &mut Connection, folder: &str) -> Result<()> {
        notes::move_note(connection, &self.id()?, folder)?;
        if let Some(link) = &mut self.link {
            folder.clone_into(&mut link.folder_id);
        }
        Ok(())
    }

    /// Sets the reminder to one of [`TIMES`], in place of the one the card
    /// shows; the one already set is taken off instead.
    fn remind(&mut self, connection: &Connection, when: &str, clock: &Clock) -> Result<()> {
        let id = self.id()?;
        let shown = reminder(connection, &id, clock)?;
        let was_picked = self
            .times(shown.as_ref().map(|one| one.fire_at.as_str()), clock)
            .iter()
            .any(|time| time.when == when && time.picked);
        if !was_picked {
            let at = reminder_time(when, None, None, clock.now)?;
            notes::add_reminder(connection, &id, None, at, clock.now)?;
        }
        if let Some(shown) = shown {
            notes::remove_reminder(connection, &shown.id)?;
        }
        self.remind = (!was_picked).then(|| when.to_owned());
        Ok(())
    }

    /// Takes the link back: to the Trash, which is also where one that had
    /// come back from there returns to.
    fn undo(&mut self, connection: &Connection, now: DateTime<Utc>) -> Result<()> {
        notes::trash_note(connection, &self.id()?, now)?;
        self.state = LinkCardState::Removed;
        self.typed = None;
        Ok(())
    }

    fn put_back(&mut self, connection: &mut Connection, now: DateTime<Utc>) -> Result<()> {
        if self.state != LinkCardState::Removed {
            return Ok(());
        }
        if let Some(link) = &self.link {
            notes::restore_note(connection, &link.id, now)?;
            self.state = saved_state(link);
        }
        Ok(())
    }

    /// The times still ahead: "This evening" goes once it is evening. One
    /// picked keeps the time it was picked at, as "In an hour" moves on.
    fn times(&self, reminder_at: Option<&str>, clock: &Clock) -> Vec<LinkCardTime> {
        use chrono::Timelike;
        let offset = nepal_time::offset();
        TIMES
            .iter()
            .filter_map(|when| {
                let set = reminder_at.and_then(|at| {
                    DateTime::parse_from_rfc3339(at)
                        .ok()
                        .map(|at| at.with_timezone(&Utc))
                });
                let next = reminder_time(when, None, None, clock.now).ok()?;
                let picked =
                    set.is_some_and(|set| self.remind.as_deref() == Some(when) || set == next);
                let at = if picked { set? } else { next }.with_timezone(&offset);
                if *when == "evening" && at.date_naive() != clock.today {
                    return None;
                }
                Some(LinkCardTime {
                    when: (*when).to_owned(),
                    hour: at.hour(),
                    minute: at.minute(),
                    picked,
                })
            })
            .collect()
    }

    fn view(&self, connection: &Connection, clock: &Clock) -> Result<LinkCardView> {
        let reminder = match self.kept() {
            Some(link) => reminder(connection, &link.id, clock)?,
            None => None,
        };
        Ok(LinkCardView {
            state: self.state,
            offered: self.offered.clone(),
            link: self.link.clone(),
            root_id: LINKS_FOLDER.to_owned(),
            folders: notes::link_folders(connection)?,
            times: self.times(reminder.as_ref().map(|one| one.fire_at.as_str()), clock),
            reminder,
        })
    }
}

/// A link taken out of the Trash is as good as new to whoever saved it: it
/// was nowhere to be seen, and Undo puts it back there.
const fn saved_state(link: &LinkSaved) -> LinkCardState {
    if link.created || link.restored {
        LinkCardState::Saved
    } else {
        LinkCardState::Already
    }
}

/// The next reminder of the link as a whole: the one its card shows.
fn reminder(
    connection: &Connection,
    id: &str,
    clock: &Clock,
) -> Result<Option<sajilo_api::notes::NoteReminder>> {
    Ok(notes::reminders(connection, id, clock.now, clock.language)?
        .into_iter()
        .find(|reminder| reminder.line.is_none()))
}

static CARD: Mutex<Option<Card>> = Mutex::new(None);
/// One save at a time, so two asked for at once don't open two windows.
static SAVING: Mutex<()> = Mutex::new(());

fn card() -> MutexGuard<'static, Option<Card>> {
    CARD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// "Save copied link": reads the clipboard once, saves the link on it, then
/// opens the card. A card already open gives way to the new link, its words
/// kept.
pub fn save_copied(app: &AppHandle<Wry>) {
    if !super::links::enabled(app) {
        return;
    }
    let app = app.clone();
    // Off the main thread: a clipboard read there can freeze the app on
    // Linux, and building a window there hangs on Windows.
    std::thread::spawn(move || {
        let _one_at_a_time = SAVING.lock().unwrap_or_else(PoisonError::into_inner);
        let text = super::links::copied_text();
        keep_words(&app);
        let next = save(&app, text.as_deref());
        *card() = Some(next);
        show(&app);
    });
}

/// Offers to save a link just copied in some app. Called off the main thread.
pub fn offer(app: &AppHandle<Wry>, address: String) {
    let _one_at_a_time = SAVING.lock().unwrap_or_else(PoisonError::into_inner);
    // A break or a reminder on screen was due; an offer isn't worth its place.
    let ours = app.get_webview_window(card_window::SAVE).is_some();
    if !ours && card_window::any_open(app) {
        return;
    }
    let Ok(connection) = connection(app) else {
        return;
    };
    let Some(next) = Card::offering(&connection, address) else {
        return;
    };
    keep_words(app);
    *card() = Some(next);
    show(app);
}

fn save(app: &AppHandle<Wry>, text: Option<&str>) -> Card {
    let Ok(mut connection) = connection(app) else {
        return Card::without_link(LinkCardState::Failed);
    };
    let card = Card::saving(&mut connection, text, Utc::now());
    if let Some(link) = &card.link {
        changed(app, Some(&link.id));
        super::telemetry::record(app, "action.link-save");
    }
    card
}

fn show(app: &AppHandle<Wry>) {
    let asked = card()
        .as_ref()
        .is_some_and(|card| card.state != LinkCardState::Offered);
    let showing = app.get_webview_window(card_window::SAVE);
    if let Some(window) = &showing {
        let _ = window.emit(CHANGED_EVENT, ());
        if asked {
            let _ = window.set_focus();
            return;
        }
    }
    let open = if asked {
        card_window::open_asked
    } else {
        // Where the link was just copied; one already up moves there.
        card_window::open_beside_pointer
    };
    let Some(window) = open(app, card_window::SAVE, "save-link", "Save link") else {
        // A link already saved is saved all the same.
        *card() = None;
        return;
    };
    if showing.is_some() {
        return;
    }
    let handle = app.clone();
    window.on_window_event(move |event| {
        if matches!(event, WindowEvent::Destroyed) {
            keep_words(&handle);
            // Another link saved while this window was on its way out found
            // it still there, and has no window of its own yet.
            if card().is_some() {
                let handle = handle.clone();
                std::thread::spawn(move || show(&handle));
            }
        }
    });
}

/// Writes any words typed and not yet kept.
fn keep_words(app: &AppHandle<Wry>) {
    let mut held = card();
    let Some(card) = held.as_mut() else { return };
    let Ok(mut connection) = connection(app) else {
        return;
    };
    // An error here is a link deleted meanwhile: its words went with it.
    let wrote = card
        .keep_words(&mut connection, Utc::now())
        .unwrap_or(false);
    let id = card.link.as_ref().map(|link| link.id.clone());
    drop(held);
    if wrote {
        changed(app, id.as_deref());
    }
}

/// Closes the card, its words kept: Enter, Escape, Done, the close button,
/// the system's own way of closing a window, or its time running out.
pub fn close(app: &AppHandle<Wry>) {
    keep_words(app);
    *card() = None;
    if let Some(window) = app.get_webview_window(card_window::SAVE) {
        card_window::dismiss(&window, false);
    }
}

/// Sajilo is quitting with the card open.
pub fn quitting(app: &AppHandle<Wry>) {
    keep_words(app);
    *card() = None;
}

/// Changes what the card holds, tells the other windows, and answers with
/// the card as it now is.
fn change(
    app: &AppHandle<Wry>,
    act: impl FnOnce(&mut Card, &mut Connection, &Clock) -> Result<()>,
) -> Result<LinkCardView> {
    let mut connection = connection(app)?;
    let clock = clock(app);
    let mut held = card();
    let card = held.as_mut().ok_or("That card was closed.")?;
    act(card, &mut connection, &clock)?;
    let view = card.view(&connection, &clock)?;
    drop(held);
    if let Some(link) = &view.link {
        changed(app, Some(&link.id));
    }
    Ok(view)
}

#[tauri::command]
pub fn link_card(app: AppHandle<Wry>) -> Result<Option<LinkCardView>> {
    let connection = connection(&app)?;
    let clock = clock(&app);
    card()
        .as_ref()
        .map(|card| card.view(&connection, &clock))
        .transpose()
}

/// Save, on a card offering a link or one with a link pasted into it. The page
/// hands back the address it shows, so what is saved is what was read there.
#[tauri::command]
pub fn link_card_save(app: AppHandle<Wry>, text: String) -> Result<LinkCardView> {
    let next = save(&app, Some(&text));
    let view = next.view(&connection(&app)?, &clock(&app))?;
    *card() = Some(next);
    // The next thing typed is the link's words.
    if let Some(window) = app.get_webview_window(card_window::SAVE) {
        let _ = window.set_focus();
    }
    Ok(view)
}

/// The words in the box, each time they change. Held here until the card
/// closes. `id` is the link they were typed for: the card may have moved on
/// to another since.
#[tauri::command]
pub fn link_card_words(id: String, words: String) {
    if let Some(card) = card().as_mut()
        && card.kept().is_some_and(|link| link.id == id)
    {
        card.typed = Some(words);
    }
}

#[tauri::command]
pub fn link_card_move(app: AppHandle<Wry>, folder: String) -> Result<LinkCardView> {
    change(&app, |card, connection, _| {
        card.move_to(connection, &folder)
    })
}

/// Makes a folder inside Links and moves the link into it.
#[tauri::command]
pub fn link_card_new_folder(app: AppHandle<Wry>, name: String) -> Result<LinkCardView> {
    change(&app, |card, connection, clock| {
        let folder = notes::create_folder(connection, &name, Some(LINKS_FOLDER), clock.now)?;
        card.move_to(connection, &folder)
    })
}

#[tauri::command]
pub fn link_card_remind(app: AppHandle<Wry>, when: String) -> Result<LinkCardView> {
    let view = change(&app, |card, connection, clock| {
        card.remind(connection, &when, clock)
    })?;
    super::notify::reschedule();
    Ok(view)
}

#[tauri::command]
pub fn link_card_undo(app: AppHandle<Wry>) -> Result<LinkCardView> {
    let view = change(&app, |card, connection, clock| {
        card.undo(connection, clock.now)
    })?;
    super::notify::reschedule();
    Ok(view)
}

#[tauri::command]
pub fn link_card_put_back(app: AppHandle<Wry>) -> Result<LinkCardView> {
    let view = change(&app, |card, connection, clock| {
        card.put_back(connection, clock.now)
    })?;
    super::notify::reschedule();
    Ok(view)
}

#[tauri::command]
pub fn link_card_close(app: AppHandle<Wry>) {
    close(&app);
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, NaiveDate};
    use sajilo_core::focus::Language;

    use super::*;

    const FLAT: &str = "https://example.com/flats/12?ref=a_b";

    fn database() -> Connection {
        let mut connection = Connection::open_in_memory().unwrap();
        crate::db::prepare(&connection).unwrap();
        notes::ensure_ready(&mut connection, Language::En, clock().now).unwrap();
        connection
    }

    /// Noon in Nepal.
    fn clock() -> Clock {
        at("2026-09-30T06:15:00Z")
    }

    fn at(time: &str) -> Clock {
        let now = DateTime::parse_from_rfc3339(time)
            .unwrap()
            .with_timezone(&Utc);
        Clock {
            now,
            today: now.with_timezone(&nepal_time::offset()).date_naive(),
            language: Language::En,
        }
    }

    fn save(connection: &mut Connection, text: &str) -> Card {
        Card::saving(connection, Some(text), clock().now)
    }

    fn on_page(connection: &Connection) -> Vec<sajilo_api::links::LinkSummary> {
        notes::links(connection, &clock()).unwrap().links
    }

    fn in_trash(connection: &Connection) -> usize {
        notes::trash(connection, clock().now).unwrap().len()
    }

    #[test]
    fn an_offered_link_is_saved_only_when_asked() {
        let mut connection = database();
        let now = clock().now;
        let mut card = Card::offering(&connection, FLAT.to_owned()).unwrap();
        let view = card.view(&connection, &clock()).unwrap();
        assert_eq!(view.state, LinkCardState::Offered);
        assert_eq!(view.offered.as_deref(), Some(FLAT));
        // Closed, or anything else short of Save: nothing is kept.
        card.typed = Some("words".to_owned());
        assert!(!card.keep_words(&mut connection, now).unwrap());
        assert!(card.undo(&connection, now).is_err());
        assert!(on_page(&connection).is_empty());

        let card = save(&mut connection, &view.offered.unwrap());
        assert_eq!(card.state, LinkCardState::Saved);
        assert!(card.view(&connection, &clock()).unwrap().offered.is_none());
        // On the page, it isn't offered again; in the Trash, it is.
        assert!(Card::offering(&connection, FLAT.to_owned()).is_none());
        notes::trash_note(&connection, &card.id().unwrap(), now).unwrap();
        assert!(Card::offering(&connection, FLAT.to_owned()).is_some());
    }

    #[test]
    fn undo_of_a_new_link_takes_it_off_the_page_and_put_back_returns_it() {
        let mut connection = database();
        let mut card = save(&mut connection, FLAT);
        assert_eq!(card.state, LinkCardState::Saved);
        assert_eq!(on_page(&connection).len(), 1);

        card.undo(&connection, clock().now).unwrap();
        assert_eq!(card.state, LinkCardState::Removed);
        assert!(on_page(&connection).is_empty());
        // Nothing on a card for a removed link can change it.
        assert!(card.move_to(&mut connection, LINKS_FOLDER).is_err());
        card.typed = Some("Too late".to_owned());
        assert!(!card.keep_words(&mut connection, clock().now).unwrap());

        card.typed = None;
        card.put_back(&mut connection, clock().now).unwrap();
        assert_eq!(card.state, LinkCardState::Saved);
        assert_eq!(on_page(&connection)[0].address.as_deref(), Some(FLAT));
        assert_eq!(in_trash(&connection), 0);
    }

    #[test]
    fn undo_of_a_link_that_came_back_from_the_trash_returns_it_there() {
        let mut connection = database();
        let old = notes::save_link(&mut connection, FLAT, "Flat", None, clock().now).unwrap();
        notes::trash_note(&connection, &old.id, clock().now).unwrap();

        let mut card = save(&mut connection, FLAT);
        // Back on the page with the words it had, and with Undo.
        assert_eq!(card.state, LinkCardState::Saved);
        let link = card.link.clone().unwrap();
        assert!(link.restored && !link.created);
        assert_eq!((link.id.as_str(), link.words.as_str()), (&*old.id, "Flat"));
        assert_eq!(in_trash(&connection), 0);

        card.undo(&connection, clock().now).unwrap();
        assert!(on_page(&connection).is_empty());
        let trash = notes::trash(&connection, clock().now).unwrap();
        assert_eq!(trash.len(), 1);
        assert_eq!(trash[0].id, old.id);
        assert_eq!(trash[0].title, "Flat");
    }

    #[test]
    fn a_link_saved_before_stays_in_its_folder_with_its_words_and_no_copy() {
        let mut connection = database();
        let now = clock().now;
        let flats =
            notes::create_folder(&mut connection, "Flats", Some(LINKS_FOLDER), now).unwrap();
        let old = notes::save_link(&mut connection, FLAT, "Two rooms", Some(&flats), now).unwrap();
        let later = now + Duration::minutes(1);
        notes::save_link(&mut connection, "https://example.org/", "", None, later).unwrap();

        let again = now + Duration::minutes(2);
        let card = Card::saving(&mut connection, Some(FLAT), again);
        assert_eq!(card.state, LinkCardState::Already);
        let link = card.link.unwrap();
        assert_eq!(link.id, old.id);
        assert_eq!(link.folder_id, flats);
        assert_eq!(link.words, "Two rooms");
        let page = on_page(&connection);
        assert_eq!(page.len(), 2);
        assert_eq!(page[0].id, old.id, "moved to the top");
    }

    #[test]
    fn a_folder_picked_or_made_on_the_card_is_where_the_link_goes() {
        let mut connection = database();
        let now = clock().now;
        let mut card = save(&mut connection, FLAT);
        let flats =
            notes::create_folder(&mut connection, "Flats", Some(LINKS_FOLDER), now).unwrap();
        card.move_to(&mut connection, &flats).unwrap();
        assert_eq!(on_page(&connection)[0].folder_id, flats);

        let view = card.view(&connection, &clock()).unwrap();
        assert_eq!(view.link.unwrap().folder_id, flats);
        assert_eq!(view.root_id, LINKS_FOLDER);
        assert_eq!(view.folders.len(), 1);
        assert_eq!(
            (view.folders[0].name.as_str(), view.folders[0].count),
            ("Flats", 1)
        );

        // Moving is not editing: words typed before it are still kept after.
        card.typed = Some("Near the ring road".to_owned());
        card.move_to(&mut connection, LINKS_FOLDER).unwrap();
        assert!(card.keep_words(&mut connection, now).unwrap());
        let link = &on_page(&connection)[0];
        assert_eq!(link.folder_id, LINKS_FOLDER);
        assert_eq!(link.words, "Near the ring road");
        // A folder deleted meanwhile is refused, and the link stays put.
        assert!(card.move_to(&mut connection, "gone").is_err());
        assert_eq!(card.link.unwrap().folder_id, LINKS_FOLDER);
    }

    // Enter, Escape, Done, the close button, the time running out, the
    // window closed by the system, another link saved, and quitting all go
    // through `keep_words`; there is no other way for a card to go.
    #[test]
    fn closing_keeps_the_words_typed() {
        let mut connection = database();
        let now = clock().now;
        let mut card = save(&mut connection, FLAT);
        assert!(
            !card.keep_words(&mut connection, now).unwrap(),
            "none typed"
        );

        card.typed = Some("  पछि हेर्ने फ्ल्याट ".to_owned());
        assert!(card.keep_words(&mut connection, now).unwrap());
        assert_eq!(on_page(&connection)[0].words, "पछि हेर्ने फ्ल्याट");
        // Twice, as when the window goes after its page asked to close.
        assert!(!card.keep_words(&mut connection, now).unwrap());

        // Words it had, cleared in the box, are cleared.
        let mut card = save(&mut connection, FLAT);
        card.typed = Some(String::new());
        assert!(card.keep_words(&mut connection, now).unwrap());
        let link = &on_page(&connection)[0];
        assert_eq!(link.words, "");
        assert_eq!(link.address.as_deref(), Some(FLAT));
    }

    #[test]
    fn a_clipboard_with_no_link_saves_nothing_and_says_why() {
        let mut connection = database();
        let now = clock().now;
        let long = format!("https://example.com/{}", "a".repeat(2_000));
        for (text, state) in [
            (None, LinkCardState::Nothing),
            (Some("  \n"), LinkCardState::Nothing),
            (Some("buy milk"), LinkCardState::NotWeb),
            (
                Some("see https://example.com/ later"),
                LinkCardState::NotWeb,
            ),
            (Some("javascript:alert(1)"), LinkCardState::NotWeb),
            (Some(long.as_str()), LinkCardState::TooLong),
        ] {
            let card = Card::saving(&mut connection, text, now);
            assert_eq!(card.state, state, "{text:?}");
            assert!(card.link.is_none());
        }
        assert!(on_page(&connection).is_empty());
        // The longest that fits is kept whole.
        let whole = format!("https://example.com/{}", "a".repeat(1_980));
        save(&mut connection, &whole);
        assert_eq!(on_page(&connection)[0].address.as_deref(), Some(&*whole));
    }

    #[test]
    fn a_reminder_is_set_changed_and_taken_off_from_the_card() {
        let mut connection = database();
        let mut card = save(&mut connection, FLAT);
        let picked = |card: &Card, connection: &Connection, clock: &Clock| {
            let view = card.view(connection, clock).unwrap();
            let picked: Vec<String> = view
                .times
                .iter()
                .filter(|time| time.picked)
                .map(|time| time.when.clone())
                .collect();
            (picked, view.reminder.map(|one| (one.hour, one.minute)))
        };
        assert_eq!(picked(&card, &connection, &clock()), (vec![], None));

        card.remind(&connection, "hour", &clock()).unwrap();
        let set = (vec!["hour".to_owned()], Some((13, 0)));
        assert_eq!(picked(&card, &connection, &clock()), set);
        // Still the one picked, at the time it was picked for, a while later.
        assert_eq!(picked(&card, &connection, &at("2026-09-30T06:27:00Z")), set);

        // Another in its place, not as well.
        card.remind(&connection, "tomorrow", &clock()).unwrap();
        assert_eq!(
            picked(&card, &connection, &clock()),
            (vec!["tomorrow".to_owned()], Some((9, 0)))
        );
        let id = card.id().unwrap();
        let held = notes::reminders(&connection, &id, clock().now, Language::En).unwrap();
        assert_eq!(held.len(), 1);

        // Saved again, the card shows the reminder the link has.
        let mut again = save(&mut connection, FLAT);
        assert_eq!(picked(&again, &connection, &clock()).0, ["tomorrow"]);
        again.remind(&connection, "tomorrow", &clock()).unwrap();
        assert_eq!(picked(&again, &connection, &clock()), (vec![], None));
    }

    #[test]
    fn this_evening_is_not_offered_once_it_has_passed() {
        let card = Card::without_link(LinkCardState::Nothing);
        let offered = |clock: &Clock| -> Vec<String> {
            card.times(None, clock)
                .into_iter()
                .map(|time| time.when)
                .collect()
        };
        assert_eq!(offered(&clock()), TIMES);
        // 7 PM in Nepal.
        let evening = at("2026-09-30T13:15:00Z");
        assert_eq!(evening.today, NaiveDate::from_ymd_opt(2026, 9, 30).unwrap());
        assert_eq!(offered(&evening), ["hour", "tomorrow"]);
    }
}
