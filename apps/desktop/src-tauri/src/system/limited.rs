//! Whether the internet connection costs money or runs out: a phone's
//! hotspot, a SIM card, or any network the user marked as metered.
//!
//! Only for downloads nobody asked for just now. Every system knows this
//! better than Sajilo could guess, and none of them knows it for certain: a
//! phone's hotspot often looks like any other Wi-Fi. `None` means that the
//! system doesn't say.

pub fn is_limited() -> Option<bool> {
    platform::is_limited()
}

#[cfg(target_os = "windows")]
mod platform {
    use windows::Networking::Connectivity::{NetworkCostType, NetworkInformation};

    pub fn is_limited() -> Option<bool> {
        let profile = NetworkInformation::GetInternetConnectionProfile().ok()?;
        let cost = profile.GetConnectionCost().ok()?;
        let kind = cost.NetworkCostType().ok()?;
        Some(
            kind == NetworkCostType::Fixed
                || kind == NetworkCostType::Variable
                || cost.Roaming().unwrap_or(false)
                || cost.OverDataLimit().unwrap_or(false),
        )
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::{CStr, c_char, c_int, c_void};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use block2::{Block, RcBlock};

    /// The system answers in milliseconds.
    const PATIENCE: Duration = Duration::from_secs(2);
    const RTLD_LAZY: c_int = 1;

    type Object = *mut c_void;

    unsafe extern "C" {
        fn dlopen(path: *const c_char, mode: c_int) -> Object;
        fn dlsym(library: Object, name: *const c_char) -> Object;
        fn dispatch_get_global_queue(identifier: isize, flags: usize) -> Object;
    }

    /// Network's functions by name. It came with macOS 10.14 and one of these
    /// with 10.15; Sajilo still starts on older ones, so it isn't linked.
    fn function(name: &CStr) -> Option<Object> {
        // SAFETY: both take strings that end in a zero and give back null
        // when there is no such library or function. The library is the
        // system's own and stays loaded.
        let found = unsafe {
            let library = dlopen(
                c"/System/Library/Frameworks/Network.framework/Network".as_ptr(),
                RTLD_LAZY,
            );
            if library.is_null() {
                return None;
            }
            dlsym(library, name.as_ptr())
        };
        (!found.is_null()).then_some(found)
    }

    pub fn is_limited() -> Option<bool> {
        type Create = unsafe extern "C" fn() -> Object;
        type With = unsafe extern "C" fn(Object);
        type SetQueue = unsafe extern "C" fn(Object, Object);
        type SetHandler = unsafe extern "C" fn(Object, &Block<dyn Fn(Object)>);
        type Asks = unsafe extern "C" fn(Object) -> bool;

        // SAFETY: each type is the one in Network's `path_monitor.h` and
        // `path.h` for the function of that name.
        let (create, start, cancel, release, set_queue, set_handler, expensive, constrained) = unsafe {
            (
                std::mem::transmute::<Object, Create>(function(c"nw_path_monitor_create")?),
                std::mem::transmute::<Object, With>(function(c"nw_path_monitor_start")?),
                std::mem::transmute::<Object, With>(function(c"nw_path_monitor_cancel")?),
                std::mem::transmute::<Object, With>(function(c"nw_release")?),
                std::mem::transmute::<Object, SetQueue>(function(c"nw_path_monitor_set_queue")?),
                std::mem::transmute::<Object, SetHandler>(function(
                    c"nw_path_monitor_set_update_handler",
                )?),
                std::mem::transmute::<Object, Asks>(function(c"nw_path_is_expensive")?),
                std::mem::transmute::<Object, Asks>(function(c"nw_path_is_constrained")?),
            )
        };
        let (say, said) = channel();
        // SAFETY: the monitor is only used between its creation and release,
        // it keeps its own copy of the handler, and the path is valid for as
        // long as the handler runs.
        unsafe {
            let monitor = create();
            if monitor.is_null() {
                return None;
            }
            let handler = RcBlock::new(move |path: Object| {
                let _ = say.send(expensive(path) || constrained(path));
            });
            set_queue(monitor, dispatch_get_global_queue(0, 0));
            set_handler(monitor, &handler);
            start(monitor);
            let limited = said.recv_timeout(PATIENCE).ok();
            cancel(monitor);
            release(monitor);
            limited
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    /// NetworkManager's `NMMetered`: yes, and yes as far as it can guess.
    const YES: u32 = 1;
    const GUESS_YES: u32 = 3;
    const UNKNOWN: u32 = 0;

    pub fn is_limited() -> Option<bool> {
        let system = zbus::blocking::Connection::system().ok()?;
        let network = zbus::blocking::Proxy::new(
            &system,
            "org.freedesktop.NetworkManager",
            "/org/freedesktop/NetworkManager",
            "org.freedesktop.NetworkManager",
        )
        .ok()?;
        let metered: u32 = network.get_property("Metered").ok()?;
        (metered != UNKNOWN).then_some(matches!(metered, YES | GUESS_YES))
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod platform {
    pub fn is_limited() -> Option<bool> {
        None
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    /// Asking must not crash, with or without a network.
    #[test]
    fn the_system_can_be_asked() {
        let _ = super::is_limited();
    }
}
