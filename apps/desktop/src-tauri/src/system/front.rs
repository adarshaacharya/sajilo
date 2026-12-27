//! Which app is in front, on macOS: opening a small window without Sajilo
//! taking that place, and handing it back after a click.
//!
//! Building any webview window there brings the whole app to the front,
//! whatever the window asks for: the webview library calls
//! `NSApplication.activate()` itself and has no way to be told not to. A card
//! that arrived while someone was typing took the rest of the sentence. So
//! while such a window is being built, that one call is ignored.
//!
//! Elsewhere a window that asks not to be focused isn't, and everything here
//! does nothing.

use tauri::{AppHandle, Wry};

/// Runs `open`, which builds a window, without Sajilo coming to the front.
///
/// On macOS it runs on the main thread, so nothing the user does in between,
/// such as opening the popover, can be mistaken for the window's own doing.
/// Elsewhere it runs right here: building a window inside the event loop
/// hangs on Windows. `None` if the app is on its way out.
#[cfg(target_os = "macos")]
pub fn quietly<R: Send + 'static>(
    app: &AppHandle<Wry>,
    open: impl FnOnce() -> R + Send + 'static,
) -> Option<R> {
    let (tell, told) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        macos::remember();
        let _ = tell.send(macos::ignoring_activation(open));
    })
    .ok()?;
    told.recv().ok()
}

#[cfg(not(target_os = "macos"))]
pub fn quietly<R: Send + 'static>(
    _app: &AppHandle<Wry>,
    open: impl FnOnce() -> R + Send + 'static,
) -> Option<R> {
    Some(open())
}

/// Starts Sajilo without it asking for the front, until [`started`]. Called
/// on the main thread, once the app is made and before it runs.
///
/// The window library asks at every launch. Started at login there is no
/// window to show for it, and macOS keeps the request for the first window
/// that does appear: the day's first card, whatever is being typed by then.
pub fn hold_while_starting() {
    #[cfg(target_os = "macos")]
    macos::ignore_activation(true);
}

/// Ends [`hold_while_starting`]: what Sajilo shows from here on may take the
/// front, as the popover does when Sajilo is opened on purpose.
pub fn started() {
    #[cfg(target_os = "macos")]
    macos::ignore_activation(false);
}

/// Notes which app is in front, before a window takes that place on purpose,
/// for [`give_back`].
pub fn remember(app: &AppHandle<Wry>) {
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(macos::remember);
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

/// Hands the front back after a click on a small window: clicking any window
/// brings its app forward, and what is typed next belongs to the app the user
/// was in. Does nothing if Sajilo isn't in front.
#[cfg(target_os = "macos")]
pub fn give_back(app: &AppHandle<Wry>) {
    let _ = app.run_on_main_thread(macos::give_back);
}

#[cfg(not(target_os = "macos"))]
pub fn give_back(_app: &AppHandle<Wry>) {}

#[cfg(target_os = "macos")]
mod macos {
    use std::sync::Once;
    use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

    use objc2::runtime::{AnyObject, Bool, Imp, Sel};
    use objc2::{ClassType, MainThreadMarker, ffi, msg_send, sel};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationOptions, NSRunningApplication, NSWorkspace,
    };

    /// Whether a call to bring Sajilo to the front is ignored for now. Set
    /// only on the main thread, while starting and while one window is built.
    static IGNORING: AtomicBool = AtomicBool::new(false);

    pub fn ignoring_activation<R>(open: impl FnOnce() -> R) -> R {
        let before = ignore_activation(true);
        let opened = open();
        ignore_activation(before);
        opened
    }

    /// Whether to ignore it from now on; returns how it was.
    pub fn ignore_activation(ignore: bool) -> bool {
        listen_for_activation();
        IGNORING.swap(ignore, Ordering::SeqCst)
    }

    /// Overrides the two ways an app brings itself forward on this app's own
    /// subclass of `NSApplication` (the window library makes one); AppKit's
    /// class is not touched. If there were no subclass, or it already had
    /// these, nothing is added and windows open as they would have anyway.
    fn listen_for_activation() {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            let Some(main) = MainThreadMarker::new() else {
                return;
            };
            let app = NSApplication::sharedApplication(main);
            let object: &AnyObject = &app;
            let class = object.class();
            // SAFETY: each function has the signature of the method it
            // overrides, and is stored as the untyped pointer the runtime
            // keeps them as.
            let overrides: [(Sel, Imp); 2] = unsafe {
                [
                    (
                        sel!(activate),
                        std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel), Imp>(activate),
                    ),
                    (
                        sel!(activateIgnoringOtherApps:),
                        std::mem::transmute::<extern "C-unwind" fn(&AnyObject, Sel, Bool), Imp>(
                            activate_ignoring_other_apps,
                        ),
                    ),
                ]
            };
            for (name, function) in overrides {
                // `activate` is macOS 14 and later.
                let Some(method) = NSApplication::class().instance_method(name) else {
                    continue;
                };
                // SAFETY: a live class, and the type encoding of the very
                // method being overridden. Adding never replaces a method the
                // class already has.
                unsafe {
                    ffi::class_addMethod(
                        std::ptr::from_ref(class).cast_mut(),
                        name,
                        function,
                        ffi::method_getTypeEncoding(method),
                    );
                }
            }
        });
    }

    extern "C-unwind" fn activate(app: &AnyObject, _name: Sel) {
        if !IGNORING.load(Ordering::SeqCst) {
            // SAFETY: only reached through the override, which exists only
            // where `NSApplication` has the method.
            unsafe { msg_send![super(app, NSApplication::class()), activate] }
        }
    }

    extern "C-unwind" fn activate_ignoring_other_apps(app: &AnyObject, _name: Sel, others: Bool) {
        if !IGNORING.load(Ordering::SeqCst) {
            // SAFETY: as above.
            unsafe {
                let () = msg_send![super(app, NSApplication::class()), activateIgnoringOtherApps: others];
            }
        }
    }

    /// The app in front when the latest card opened, by its process; 0 for
    /// none, or for Sajilo itself.
    static BEFORE: AtomicI32 = AtomicI32::new(0);

    pub fn remember() {
        let sajilo = NSRunningApplication::currentApplication().processIdentifier();
        let front = NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .map(|app| app.processIdentifier());
        let other = front.filter(|front| *front != sajilo).unwrap_or(0);
        BEFORE.store(other, Ordering::SeqCst);
    }

    /// An app that lives in the menu bar never owns the menus at the top of
    /// the screen, so whoever owns them is the app the user came from, even
    /// if they changed apps since the window opened. Shown in the Dock,
    /// Sajilo does own them, and the app last seen in front is the best there
    /// is to go by.
    pub fn give_back() {
        let sajilo = NSRunningApplication::currentApplication();
        if !sajilo.isActive() {
            return;
        }
        let before = NSWorkspace::sharedWorkspace()
            .menuBarOwningApplication()
            .filter(|app| app.processIdentifier() != sajilo.processIdentifier())
            .or_else(|| {
                Some(BEFORE.load(Ordering::SeqCst))
                    .filter(|before| *before != 0)
                    .and_then(NSRunningApplication::runningApplicationWithProcessIdentifier)
            });
        if let Some(before) = before {
            before.activateWithOptions(NSApplicationActivationOptions::empty());
        }
    }
}
