//! Shortcuts pressed in any app: the quick note's and the assistant's.
//!
//! Each target keeps its own keys, stored under its own setting and changed
//! without touching the other's. A press is told apart by which keys fired.

use std::sync::Mutex;

use sajilo_api::shortcuts::{GlobalShortcut, ShortcutTarget};
use tauri::{AppHandle, Wry};

use crate::db;

type Result<T> = std::result::Result<T, String>;

const TARGETS: [ShortcutTarget; 2] = [ShortcutTarget::QuickNote, ShortcutTarget::Assistant];

/// Where a target's keys are stored: joined by `+`, modifiers first
/// (`Control+Alt+KeyN`), as recorded in Settings › System; or `off`.
const fn setting(target: ShortcutTarget) -> &'static str {
    match target {
        ShortcutTarget::QuickNote => "notes.quickShortcut",
        ShortcutTarget::Assistant => "assistant.shortcut",
    }
}

/// The quick note's is off until someone picks it in Settings › System: a key
/// combination that works over every app shouldn't start taking keys from
/// other apps the day Sajilo updates.
const OFF: &str = "off";
/// What opens the assistant until someone picks otherwise. Whoever downloaded
/// it asked for it, and would press keys that do nothing.
const ASK: &str = "Alt+Shift+Space";
/// Longer than any real combination; a guard on what's stored.
const MAX_SHORTCUT: usize = 64;

/// How often the assistant's keys have opened it, up to [`KNOWN`]. New keys
/// start again.
const USES: &str = "assistant.shortcutUses";
/// Someone who has used the keys this often knows them.
const KNOWN: u64 = 3;

fn uses(app: &AppHandle<Wry>) -> u64 {
    db::get_json(app, USES)
        .ok()
        .flatten()
        .and_then(|value| value.as_u64())
        .unwrap_or(0)
}

/// Whether this build has what the shortcut opens.
fn offered(target: ShortcutTarget) -> bool {
    match target {
        ShortcutTarget::QuickNote => true,
        ShortcutTarget::Assistant => crate::assistant::engine().is_some(),
    }
}

/// What someone picked, `off` included; `None` while nobody has.
fn picked(app: &AppHandle<Wry>, target: ShortcutTarget) -> Option<String> {
    db::get_json(app, setting(target))
        .ok()
        .flatten()
        .and_then(|value| value.as_str().map(str::to_owned))
        .filter(|value| value == OFF || check_shortcut(value).is_ok())
}

fn stored(app: &AppHandle<Wry>, target: ShortcutTarget) -> String {
    let note = || picked(app, ShortcutTarget::QuickNote);
    picked(app, target).unwrap_or_else(|| {
        unpicked(target, crate::commands::assistant::understands(), note).to_owned()
    })
}

/// The keys for a target nobody has picked any for. `ready` says whether the
/// assistant is on this computer, `note` what the quick note opens with.
fn unpicked(
    target: ShortcutTarget,
    ready: bool,
    note: impl FnOnce() -> Option<String>,
) -> &'static str {
    match target {
        ShortcutTarget::Assistant if ready && !note().is_some_and(|keys| same_keys(&keys, ASK)) => {
            ASK
        }
        _ => OFF,
    }
}

/// The keys listened for now, by what they open.
static LISTENING: Mutex<Listening> = Mutex::new(Listening::new());

/// What's registered with the system, so changing one target's keys lets go
/// of those keys and no others.
struct Listening(Vec<(ShortcutTarget, String)>);

impl Listening {
    const fn new() -> Self {
        Self(Vec::new())
    }

    fn keys(&self, target: ShortcutTarget) -> Option<&str> {
        self.0
            .iter()
            .find(|(held, _)| *held == target)
            .map(|(_, keys)| keys.as_str())
    }

    fn take(&mut self, target: ShortcutTarget) -> Option<String> {
        let at = self.0.iter().position(|(held, _)| *held == target)?;
        Some(self.0.swap_remove(at).1)
    }

    fn set(&mut self, target: ShortcutTarget, keys: &str) {
        self.take(target);
        self.0.push((target, keys.to_owned()));
    }

    /// What a press of `fired` opens.
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    fn target_of(&self, fired: &tauri_plugin_global_shortcut::Shortcut) -> Option<ShortcutTarget> {
        self.0
            .iter()
            .find(|(_, keys)| {
                keys.parse::<tauri_plugin_global_shortcut::Shortcut>()
                    .is_ok_and(|held| held.id() == fired.id())
            })
            .map(|(target, _)| *target)
    }
}

/// Never held while calling the shortcut plugin: that waits on the main
/// thread, where a press may be waiting for this lock.
fn listening<T>(with: impl FnOnce(&mut Listening) -> T) -> T {
    with(
        &mut LISTENING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    )
}

/// Registers every stored shortcut at launch. Another app may hold the same
/// keys; what it opens is still there from Sajilo itself and from its flag
/// (see `system::autostart`).
pub fn register_stored(app: &AppHandle<Wry>) {
    for target in TARGETS {
        if let Err(error) = apply(app, target, &stored(app, target)) {
            eprintln!("sajilo: {target:?} shortcut: {error}");
        }
    }
}

/// The assistant came to this computer, or left it: its keys start or stop
/// with it.
pub fn follow_assistant(app: &AppHandle<Wry>) {
    let target = ShortcutTarget::Assistant;
    let keys = stored(app, target);
    if listening(|held| held.keys(target).unwrap_or(OFF) == keys) {
        return;
    }
    if let Err(error) = apply(app, target, &keys) {
        eprintln!("sajilo: {target:?} shortcut: {error}");
    }
}

/// Makes `keys` the ones that open `target`, letting go of its old ones.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn apply(app: &AppHandle<Wry>, target: ShortcutTarget, keys: &str) -> Result<()> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let shortcuts = app.global_shortcut();
    if let Some(old) = listening(|held| held.take(target)) {
        let _ = shortcuts.unregister(old.as_str());
    }
    if keys == OFF || !offered(target) {
        return Ok(());
    }
    shortcuts.register(keys).map_err(|_| TAKEN.to_owned())?;
    listening(|held| held.set(target, keys));
    Ok(())
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn apply(_app: &AppHandle<Wry>, _target: ShortcutTarget, _keys: &str) -> Result<()> {
    Ok(())
}

/// A shortcut was pressed or let go somewhere.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn fired(
    app: &AppHandle<Wry>,
    shortcut: &tauri_plugin_global_shortcut::Shortcut,
    state: tauri_plugin_global_shortcut::ShortcutState,
) {
    let pressed = state == tauri_plugin_global_shortcut::ShortcutState::Pressed;
    crate::commands::float_window::shortcut_keys(pressed);
    match listening(|held| held.target_of(shortcut)) {
        Some(ShortcutTarget::QuickNote) if pressed => {
            crate::commands::note_windows::toggle_quick_note(app);
        }
        Some(ShortcutTarget::Assistant) if pressed => {
            let opened = crate::commands::assistant::shortcut_pressed(app);
            let before = uses(app);
            if opened && before < KNOWN {
                let _ = db::set_json(app, USES, &serde_json::json!(before + 1));
            }
        }
        Some(ShortcutTarget::Assistant) => crate::commands::assistant::shortcut_released(app),
        Some(ShortcutTarget::QuickNote) | None => {}
    }
}

#[tauri::command]
pub fn global_shortcut(app: AppHandle<Wry>, target: ShortcutTarget) -> GlobalShortcut {
    let current = stored(&app, target);
    GlobalShortcut {
        working: current == OFF || listening(|held| held.keys(target) == Some(current.as_str())),
        current,
        wayland: cfg!(target_os = "linux") && std::env::var_os("WAYLAND_DISPLAY").is_some(),
        known: target == ShortcutTarget::Assistant && uses(&app) >= KNOWN,
    }
}

/// Lets go of every shortcut while Settings listens for a new one, so
/// pressing keys already in use records them instead of opening something;
/// takes them back when listening ends.
#[tauri::command]
pub fn global_shortcuts_recording(app: AppHandle<Wry>, recording: bool) {
    if recording {
        for target in TARGETS {
            let _ = apply(&app, target, OFF);
        }
    } else {
        register_stored(&app);
    }
}

#[tauri::command]
pub fn set_global_shortcut(
    app: AppHandle<Wry>,
    target: ShortcutTarget,
    keys: String,
) -> Result<()> {
    if keys != OFF {
        check_shortcut(&keys).map_err(str::to_owned)?;
        if TARGETS
            .into_iter()
            .any(|other| other != target && same_keys(&stored(&app, other), &keys))
        {
            return Err(IN_USE.to_owned());
        }
    }
    let applied = apply(&app, target, &keys);
    if target == ShortcutTarget::Assistant && stored(&app, target) != keys {
        db::delete_json(&app, USES)?;
    }
    // Kept even when another app holds it, so Settings says which one was
    // picked and that it isn't working.
    db::set_json(&app, setting(target), &serde_json::Value::String(keys))?;
    applied
}

/// Whether two stored shortcuts are the same keys, however they're written
/// (`Alt+Shift+KeyN`, `Shift+Alt+KeyN`).
#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn same_keys(one: &str, other: &str) -> bool {
    use tauri_plugin_global_shortcut::Shortcut;
    matches!(
        (one.parse::<Shortcut>(), other.parse::<Shortcut>()),
        (Ok(one), Ok(other)) if one.id() == other.id()
    )
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn same_keys(one: &str, other: &str) -> bool {
    one == other
}

/// Why a recorded shortcut can't be used. Settings shows each in words; the
/// codes are what it matches on.
const TAKEN: &str = "taken";
/// The other target already opens with these keys.
const IN_USE: &str = "in-use";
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Changing one target's keys must leave the other's listening: letting
    /// go of everything at once is how a second shortcut used to switch the
    /// quick note's off.
    #[test]
    fn each_target_keeps_its_own_keys() {
        let mut held = Listening::new();
        held.set(ShortcutTarget::QuickNote, "Alt+Shift+KeyN");
        held.set(ShortcutTarget::Assistant, "Alt+Shift+Space");

        assert_eq!(
            held.take(ShortcutTarget::Assistant).as_deref(),
            Some("Alt+Shift+Space")
        );
        assert_eq!(held.keys(ShortcutTarget::QuickNote), Some("Alt+Shift+KeyN"));
        assert_eq!(held.keys(ShortcutTarget::Assistant), None);

        held.set(ShortcutTarget::QuickNote, "Alt+Shift+KeyJ");
        assert_eq!(held.0.len(), 1, "new keys replace the old ones");
    }

    #[test]
    fn a_press_opens_what_its_keys_belong_to() {
        let mut held = Listening::new();
        held.set(ShortcutTarget::QuickNote, "Alt+Shift+KeyN");
        held.set(ShortcutTarget::Assistant, "Alt+Shift+Space");
        for (fired, opens) in [
            ("Alt+Shift+KeyN", Some(ShortcutTarget::QuickNote)),
            ("Shift+Alt+Space", Some(ShortcutTarget::Assistant)),
            ("Alt+Shift+KeyJ", None),
        ] {
            assert_eq!(held.target_of(&fired.parse().unwrap()), opens, "{fired}");
        }
    }

    #[test]
    fn the_assistant_has_keys_as_soon_as_it_is_here_and_no_sooner() {
        let nothing = || None;
        assert_eq!(unpicked(ShortcutTarget::Assistant, true, nothing), ASK);
        assert_eq!(unpicked(ShortcutTarget::Assistant, false, nothing), OFF);
        assert_eq!(unpicked(ShortcutTarget::QuickNote, true, nothing), OFF);
        // Keys picked for the quick note stay the quick note's.
        let note = || Some("Shift+Alt+Space".to_owned());
        assert_eq!(unpicked(ShortcutTarget::Assistant, true, note), OFF);
        for windows in [false, true] {
            assert_eq!(check_shortcut_on(ASK, windows), Ok(()));
        }
    }

    #[test]
    fn the_same_keys_are_noticed_however_they_are_written() {
        assert!(same_keys("Alt+Shift+KeyN", "Shift+Alt+KeyN"));
        assert!(!same_keys("Alt+Shift+KeyN", "Alt+Shift+KeyJ"));
        assert!(!same_keys(OFF, "Alt+Shift+KeyN"));
    }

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
}
