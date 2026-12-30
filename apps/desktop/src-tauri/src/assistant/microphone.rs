//! Whether the computer lets Sajilo listen, asked before the microphone is
//! opened: macOS opens it either way, and gives silence where the user said
//! no.

use super::Ends;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Allowed,
    Refused,
    /// The window went away before the user had answered.
    Cancelled,
}

/// Waits for the user's answer when the computer has to ask, which it tells
/// `asks`. Called off the main thread.
#[cfg(not(target_os = "macos"))]
pub fn access(_ends: &Ends, _asks: impl FnOnce()) -> Access {
    Access::Allowed
}

/// Waits for the user's answer when the computer has to ask, which it tells
/// `asks`. Called off the main thread.
#[cfg(target_os = "macos")]
pub fn access(ends: &Ends, asks: impl FnOnce()) -> Access {
    use std::sync::mpsc::{RecvTimeoutError, channel};
    use std::time::Duration;

    use block2::RcBlock;
    use objc2::runtime::Bool;
    use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};

    use super::End;

    /// How often it looks whether the window went away.
    const LOOK: Duration = Duration::from_millis(100);

    // SAFETY: a constant of the system's, there since macOS 10.7.
    let Some(sound) = (unsafe { AVMediaTypeAudio }) else {
        return Access::Allowed;
    };
    // SAFETY: may be asked from any thread, with one of its own media types.
    let status = unsafe { AVCaptureDevice::authorizationStatusForMediaType(sound) };
    match status {
        AVAuthorizationStatus::NotDetermined => {}
        AVAuthorizationStatus::Denied | AVAuthorizationStatus::Restricted => {
            return Access::Refused;
        }
        _ => return Access::Allowed,
    }
    asks();
    let (answer, answered) = channel();
    let told = RcBlock::new(move |allowed: Bool| {
        let _ = answer.send(allowed.as_bool());
    });
    // SAFETY: the block only sends on a channel, from whichever thread it is
    // called on, and the system keeps its own copy of it.
    unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(sound, &told) };
    loop {
        match ends.wait(Duration::ZERO) {
            Some(End::Cancel) => return Access::Cancelled,
            // The keys were let go of, before there was anything to end.
            Some(End::Finish) => ends.start_over(),
            None => {}
        }
        match answered.recv_timeout(LOOK) {
            Ok(true) => return Access::Allowed,
            Ok(false) | Err(RecvTimeoutError::Disconnected) => return Access::Refused,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

/// The page of the computer's own settings for a microphone that was
/// `refused`, or for choosing another one. Linux has none that is the same
/// everywhere.
pub const fn settings(refused: bool) -> Option<&'static str> {
    if cfg!(target_os = "macos") {
        Some(if refused {
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"
        } else {
            "x-apple.systempreferences:com.apple.preference.sound?input"
        })
    } else if cfg!(target_os = "windows") {
        Some(if refused {
            "ms-settings:privacy-microphone"
        } else {
            "ms-settings:sound"
        })
    } else {
        None
    }
}
