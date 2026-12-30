//! The frosted glass behind the assistant's window: what lies under it shows
//! through as colour, never as words to be read together with the answer.
//!
//! Only the system can blur what is behind a window. macOS does, and Windows 11
//! since 22H2. Before that Windows had a blur that made a window lag behind
//! the pointer while dragged, so it isn't used, and Linux desktops have none
//! that every one of them knows. There, and where the user asked their system
//! for less transparency, the page is told that there is none and stays solid.

use tauri::{Theme, WebviewWindow, Wry};

/// Puts it behind `window`, light or dark as `theme` says, or like the system.
/// Whether it is there. Not to be called on the main thread, which it waits
/// for.
#[cfg(target_os = "macos")]
pub fn put(window: &WebviewWindow<Wry>, theme: Option<Theme>) -> bool {
    let (tell, told) = std::sync::mpsc::channel();
    let target = window.clone();
    window
        .run_on_main_thread(move || {
            let _ = tell.send(macos::put(&target, theme));
        })
        .is_ok()
        && told.recv().unwrap_or(false)
}

#[cfg(target_os = "windows")]
pub fn put(window: &WebviewWindow<Wry>, theme: Option<Theme>) -> bool {
    use tauri::utils::config::WindowEffectsConfig;
    use tauri::window::{Effect, EffectsBuilder};

    if !super::windows_version::has_backdrops() || !shows_transparency() {
        let _ = window.set_effects(None::<WindowEffectsConfig>);
        return false;
    }
    let _ = window.set_theme(theme);
    let glass = EffectsBuilder::new().effect(Effect::Acrylic).build();
    window.set_effects(glass).is_ok()
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn put(_window: &WebviewWindow<Wry>, _theme: Option<Theme>) -> bool {
    false
}

/// Settings › Personalisation › Colours › Transparency effects.
#[cfg(target_os = "windows")]
fn shows_transparency() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
        .and_then(|key| key.get_value::<u32, _>("EnableTransparency"))
        .map_or(true, |shows| shows != 0)
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_app_kit::{NSWindow, NSWorkspace};
    use objc2_foundation::NSString;
    use tauri::{Theme, WebviewWindow, Wry};

    /// On the main thread.
    pub fn put(window: &WebviewWindow<Wry>, theme: Option<Theme>) -> bool {
        let Ok(ptr) = window.ns_window() else {
            return false;
        };
        // SAFETY: Tauri owns the NSWindow for the lifetime of the WebviewWindow.
        let ns_window = unsafe { &*(ptr as *const NSWindow) };
        look(ns_window, theme);
        !reduces_transparency() && crate::window::apply_macos_vibrancy(window)
    }

    /// The glass is dark or light as its window is, and Sajilo can be the one
    /// while the system is the other. Tauri's own `set_theme` changes the
    /// whole app instead of one window.
    fn look(window: &NSWindow, theme: Option<Theme>) {
        // SAFETY: both methods are used with the types they are declared with:
        // a name for an appearance or nil, and an appearance or nil.
        unsafe {
            let appearance: Option<Retained<AnyObject>> = theme.and_then(|theme| {
                let name = NSString::from_str(match theme {
                    Theme::Dark => "NSAppearanceNameDarkAqua",
                    _ => "NSAppearanceNameAqua",
                });
                msg_send![class!(NSAppearance), appearanceNamed: &*name]
            });
            let () = msg_send![window, setAppearance: appearance.as_deref()];
        }
    }

    /// System Settings › Accessibility › Display › Reduce transparency, which
    /// "Increase contrast" turns on too.
    fn reduces_transparency() -> bool {
        let workspace = NSWorkspace::sharedWorkspace();
        // SAFETY: a property of every NSWorkspace since macOS 10.10, a BOOL.
        unsafe { msg_send![&*workspace, accessibilityDisplayShouldReduceTransparency] }
    }
}
