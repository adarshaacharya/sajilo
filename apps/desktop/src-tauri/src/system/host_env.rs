//! The environment for running the system's own programs, on Linux.
//!
//! An AppImage starts Sajilo with `LD_LIBRARY_PATH` and a dozen more variables
//! pointing at the libraries it carries, and every program Sajilo starts
//! inherits them. The system's `/bin/sh`, `gio` or `gsettings` then loads
//! libraries it wasn't built for and dies with "symbol lookup error". So
//! those programs run with the variables as they were before the AppImage.
//!
//! Compiled for tests on macOS too, where it behaves the same.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

pub type Env = BTreeMap<OsString, OsString>;

/// A command for one of the system's programs, which must not be started with
/// a bare `Command::new`.
#[cfg(target_os = "linux")]
pub fn host_command(program: &str) -> std::process::Command {
    let mut command = std::process::Command::new(program);
    command.env_clear().envs(host_env(std::env::vars_os()));
    command
}

/// The environment without what the AppImage, or Sajilo itself, put there.
pub fn host_env(vars: impl IntoIterator<Item = (OsString, OsString)>) -> Env {
    let mut env: Env = vars.into_iter().collect();
    // Sajilo runs under XWayland (`prefer_x11_backend`); a browser
    // shouldn't have to.
    env.remove(OsStr::new("GDK_BACKEND"));

    let Some(mounted) = env.get(OsStr::new("APPDIR")).map(PathBuf::from) else {
        return env;
    };
    // Set by the AppImage, but not to a path in it.
    for name in ["APPDIR", "APPIMAGE", "ARGV0", "OWD", "GTK_THEME"] {
        env.remove(OsStr::new(name));
    }
    env.into_iter()
        .filter_map(|(name, value)| Some((name, outside(&value, &mounted)?)))
        .collect()
}

/// `value` as it was before entries under `mounted` were added to it, or
/// `None` when that is all there was. Anything else is left untouched.
fn outside(value: &OsStr, mounted: &Path) -> Option<OsString> {
    let entries: Vec<PathBuf> = std::env::split_paths(value).collect();
    if mounted.as_os_str().is_empty() || !entries.iter().any(|e| e.starts_with(mounted)) {
        return Some(value.to_owned());
    }
    let kept: Vec<PathBuf> = entries
        .into_iter()
        // An empty entry means "the current folder" to the linker, and is
        // only what the AppImage leaves after a list that was empty.
        .filter(|entry| !entry.starts_with(mounted) && !entry.as_os_str().is_empty())
        .collect();
    if kept.is_empty() {
        return None;
    }
    std::env::join_paths(kept).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const APPDIR: &str = "/tmp/.mount_SajiloAb12";

    fn vars(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        pairs
            .iter()
            .map(|(name, value)| (name.into(), value.into()))
            .collect()
    }

    #[test]
    fn what_the_appimage_added_is_taken_out() {
        let env = host_env(vars(&[
            ("APPDIR", APPDIR),
            ("APPIMAGE", "/home/me/Sajilo.AppImage"),
            (
                "LD_LIBRARY_PATH",
                "/tmp/.mount_SajiloAb12/usr/lib/:/tmp/.mount_SajiloAb12/lib/:",
            ),
            ("PATH", "/tmp/.mount_SajiloAb12/usr/bin/:/usr/bin:/bin"),
            (
                "XDG_DATA_DIRS",
                "/tmp/.mount_SajiloAb12/usr/share:/usr/share",
            ),
            ("GTK_PATH", "/tmp/.mount_SajiloAb12/usr/lib/gtk-3.0"),
            ("GTK_THEME", "Adwaita:dark"),
            ("GDK_BACKEND", "x11"),
            ("HOME", "/home/me"),
            ("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/user/1000/bus"),
        ]));
        assert_eq!(
            env,
            vars(&[
                ("PATH", "/usr/bin:/bin"),
                ("XDG_DATA_DIRS", "/usr/share"),
                ("HOME", "/home/me"),
                ("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/user/1000/bus"),
            ])
            .into_iter()
            .collect()
        );
    }

    #[test]
    fn the_users_own_library_path_is_kept() {
        let env = host_env(vars(&[
            ("APPDIR", APPDIR),
            (
                "LD_LIBRARY_PATH",
                "/tmp/.mount_SajiloAb12/usr/lib:/opt/cuda/lib",
            ),
        ]));
        assert_eq!(env[OsStr::new("LD_LIBRARY_PATH")], "/opt/cuda/lib");
    }

    #[test]
    fn a_deb_install_keeps_its_environment() {
        let installed = vars(&[("PATH", "/usr/bin"), ("LD_LIBRARY_PATH", "/opt/lib:")]);
        assert_eq!(host_env(installed.clone()), installed.into_iter().collect());
    }
}
