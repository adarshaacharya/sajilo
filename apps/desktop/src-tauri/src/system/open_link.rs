//! Hands a link to the system's default browser or mail app.

/// Opens `url`, or says why it couldn't. Blocks for as long as the hand-off
/// takes, a few seconds at most.
#[cfg(target_os = "linux")]
pub fn open_link(url: &str) -> Result<(), String> {
    linux::open(url, std::env::vars_os())
}

/// Opens `url`, or says why it couldn't.
#[cfg(not(target_os = "linux"))]
pub fn open_link(url: &str) -> Result<(), String> {
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(|error| error.to_string())
}

/// Linux has no call for this, only programs that do it, run with the
/// system's own environment; see `system::host_env`.
///
/// Compiled for tests on macOS too, where everything but the real launcher
/// behaves the same.
#[cfg(any(target_os = "linux", all(test, unix)))]
mod linux {
    use std::ffi::{OsStr, OsString};
    use std::fs::File;
    use std::io::{Read, Seek};
    use std::path::PathBuf;
    use std::process::{Child, Command, ExitStatus, Stdio};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{Duration, Instant};

    use crate::system::host_env::{Env, host_env};

    const LAUNCHERS: [(&str, &[&str]); 2] = [("xdg-open", &[]), ("gio", &["open"])];

    /// Looked in after `PATH`, which a desktop's autostart may leave bare.
    const USUAL_DIRS: [&str; 4] = [
        "/usr/bin",
        "/usr/local/bin",
        "/bin",
        "/run/current-system/sw/bin",
    ];

    /// How long a launcher has to fail. Without a desktop environment
    /// `xdg-open` *is* the browser until it closes, so one still running by
    /// then has opened the link.
    const HAND_OFF: Duration = Duration::from_secs(4);

    pub fn open(
        url: &str,
        vars: impl IntoIterator<Item = (OsString, OsString)>,
    ) -> Result<(), String> {
        let env = host_env(vars);
        let mut failures = Vec::new();
        for (name, args) in LAUNCHERS {
            let Some(program) = find(name, &env) else {
                failures.push(format!("{name} is not installed"));
                continue;
            };
            let said = Said::new();
            let started = Command::new(&program)
                .args(args)
                .arg(url)
                .env_clear()
                .envs(&env)
                .stdin(Stdio::null())
                .stderr(said.as_ref().map_or_else(Stdio::null, Said::stdio))
                .spawn();
            match started.and_then(wait_for_hand_off) {
                Ok(None) => return Ok(()),
                Ok(Some(status)) if status.success() => return Ok(()),
                Ok(Some(status)) => {
                    let said = said.map(Said::last_words).unwrap_or_default();
                    failures.push(format!("{} ended with {status}{said}", program.display()));
                }
                Err(error) => failures.push(format!("{}: {error}", program.display())),
            }
        }
        Err(format!("could not open the link ({})", failures.join("; ")))
    }

    /// What a launcher says about failing, which is the only clue to why.
    ///
    /// A file rather than a pipe: the browser it starts inherits this, may
    /// outlive Sajilo, and would die writing to a pipe nobody holds any more.
    /// The file has no name, so it goes when the last of them closes.
    struct Said(File);

    impl Said {
        fn new() -> Option<Self> {
            static COUNT: AtomicU32 = AtomicU32::new(0);
            let path = std::env::temp_dir().join(format!(
                "sajilo-open-link-{}-{}",
                std::process::id(),
                COUNT.fetch_add(1, Ordering::Relaxed)
            ));
            let file = File::options()
                .read(true)
                .append(true)
                .create_new(true)
                .open(&path)
                .ok()?;
            let _ = std::fs::remove_file(path);
            Some(Self(file))
        }

        fn stdio(&self) -> Stdio {
            self.0
                .try_clone()
                .map_or_else(|_| Stdio::null(), Stdio::from)
        }

        /// The last few lines, as `": …"`, or nothing.
        fn last_words(mut self) -> String {
            let mut bytes = Vec::new();
            let _ = self.0.rewind();
            let _ = self.0.take(64 * 1024).read_to_end(&mut bytes);
            let text = String::from_utf8_lossy(&bytes);
            let lines: Vec<&str> = text
                .lines()
                .filter(|line| !line.trim().is_empty())
                .collect();
            if lines.is_empty() {
                return String::new();
            }
            format!(": {}", lines[lines.len().saturating_sub(3)..].join(" | "))
        }
    }

    /// The launcher's exit, or `None` if it is still running after
    /// [`HAND_OFF`]; it is then waited for elsewhere, so it leaves no zombie.
    fn wait_for_hand_off(mut child: Child) -> std::io::Result<Option<ExitStatus>> {
        let deadline = Instant::now() + HAND_OFF;
        while Instant::now() < deadline {
            if let Some(status) = child.try_wait()? {
                return Ok(Some(status));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        std::thread::spawn(move || child.wait());
        Ok(None)
    }

    fn find(name: &str, env: &Env) -> Option<PathBuf> {
        let path = env.get(OsStr::new("PATH")).cloned().unwrap_or_default();
        std::env::split_paths(&path)
            .chain(USUAL_DIRS.iter().map(PathBuf::from))
            .map(|dir| dir.join(name))
            .find(|program| program.is_file())
    }

    #[cfg(test)]
    mod tests {
        use std::os::unix::fs::PermissionsExt;

        use super::*;

        const APPDIR: &str = "/tmp/.mount_SajiloAb12";

        fn vars(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
            pairs
                .iter()
                .map(|(name, value)| (name.into(), value.into()))
                .collect()
        }

        /// A folder holding an `xdg-open` that runs `script`.
        fn launcher(test: &str, script: &str) -> PathBuf {
            let dir = std::env::temp_dir().join(format!("sajilo-{test}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let program = dir.join("xdg-open");
            std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
            dir
        }

        /// What broke: a launcher that can't live with the bundled libraries.
        #[test]
        fn the_launcher_runs_without_the_bundled_libraries() {
            let dir = launcher(
                "clean-env",
                r#"[ -z "$LD_LIBRARY_PATH" ] && [ "$1" = "https://sajilo.fyi/" ]"#,
            );
            let path = format!("{APPDIR}/usr/bin:{}", dir.display());
            let opened = open(
                "https://sajilo.fyi/",
                vars(&[
                    ("APPDIR", APPDIR),
                    ("PATH", &path),
                    ("LD_LIBRARY_PATH", "/tmp/.mount_SajiloAb12/usr/lib"),
                ]),
            );
            std::fs::remove_dir_all(dir).unwrap();
            assert_eq!(opened, Ok(()));
        }

        #[test]
        fn a_failure_says_what_the_launcher_said() {
            let dir = launcher("says-why", "echo symbol lookup error >&2; exit 127");
            // Found before the real one, which would open the link after all.
            std::fs::copy(dir.join("xdg-open"), dir.join("gio")).unwrap();
            let opened = open(
                "https://sajilo.fyi/",
                vars(&[("PATH", dir.to_str().unwrap())]),
            );
            std::fs::remove_dir_all(dir).unwrap();
            let error = opened.unwrap_err();
            assert!(error.contains("127: symbol lookup error"), "{error}");
        }

        #[test]
        fn a_launcher_that_is_the_browser_counts_as_opened() {
            let dir = launcher("still-running", "exec /bin/sleep 6");
            let started = Instant::now();
            let opened = open(
                "https://sajilo.fyi/",
                vars(&[("PATH", dir.to_str().unwrap())]),
            );
            std::fs::remove_dir_all(dir).unwrap();
            assert_eq!(opened, Ok(()));
            assert!(started.elapsed() < Duration::from_secs(6));
        }
    }
}
