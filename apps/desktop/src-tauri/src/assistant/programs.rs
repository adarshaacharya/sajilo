//! The programs that do the assistant's work, which come with Sajilo: one runs
//! the model, one listens and one speaks. `engine/` at the top of this
//! repository builds them, and an installer carries them in a folder of its
//! own. What they need to know, the models, is downloaded; see [`super::parts`].
//!
//! Each is a program of its own and not part of Sajilo. They take a lot of
//! memory and give it back when they end, a crash in one doesn't close Sajilo,
//! and the voice has a licence that Sajilo doesn't.
//!
//! A development build has none, unless the environment names them:
//!
//! ```sh
//! SAJILO_ASSISTANT_SERVER=/path/to/llama-server     # runs the model
//! SAJILO_ASSISTANT_LISTENER=/path/to/sajilo-listener
//! SAJILO_ASSISTANT_VOICE=/path/to/piper
//! ```

use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::OnceLock;

/// Where an installed Sajilo has them.
static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// Says where Sajilo's own files are. Before anything asks for an engine.
pub fn are_with(resources: &Path) {
    // Without the `\\?\` that Windows puts in front, after which a program
    // that adds a name with `/` to where it is finds nothing.
    let _ = FOLDER.set(dunce::simplified(resources).join("engine"));
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Program {
    RunsTheModel,
    Listens,
    Speaks,
}

impl Program {
    /// In the folder that `engine/build.sh` makes.
    const fn inside(self) -> &'static str {
        match self {
            Self::RunsTheModel => "model/llama-server",
            Self::Listens => "speech/sajilo-listener",
            Self::Speaks => "voice/piper",
        }
    }

    /// Where it is, if this Sajilo has it.
    pub fn path(self) -> Option<PathBuf> {
        #[cfg(debug_assertions)]
        if let Some(named) = std::env::var_os(match self {
            Self::RunsTheModel => "SAJILO_ASSISTANT_SERVER",
            Self::Listens => "SAJILO_ASSISTANT_LISTENER",
            Self::Speaks => "SAJILO_ASSISTANT_VOICE",
        }) {
            return Some(named.into());
        }
        self.within(FOLDER.get()?)
    }

    fn within(self, folder: &Path) -> Option<PathBuf> {
        let path = folder
            .join(self.inside())
            .with_extension(std::env::consts::EXE_EXTENSION);
        path.is_file().then_some(path)
    }
}

/// Starts one of them, without a window and so that it doesn't outlive Sajilo
/// on Windows. Elsewhere they notice it themselves, or see
/// [`super::model::server`].
pub fn start(command: &mut Command) -> std::io::Result<Child> {
    // An AppImage tells what it starts to look in it for libraries first.
    // These have their own beside them, and the rest is the computer's.
    #[cfg(target_os = "linux")]
    command.env_remove("LD_LIBRARY_PATH");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Otherwise a black window opens on top of whatever the user is doing.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let child = command.spawn()?;
    #[cfg(windows)]
    ends_with_sajilo(&child);
    Ok(child)
}

/// Sajilo can be killed, and then has no chance to end what it started, which
/// would keep its two gigabytes until the next restart. Windows ends every
/// program in a job once nobody holds the job any more, and only Sajilo does.
#[cfg(windows)]
fn ends_with_sajilo(child: &Child) {
    use std::os::windows::io::AsRawHandle;

    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };

    /// Kept as a number, since a handle can't be shared between threads. It is
    /// never closed: Windows does that when Sajilo ends, however it ends.
    static JOB: OnceLock<Option<usize>> = OnceLock::new();

    let job = *JOB.get_or_init(|| {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        // SAFETY: a new job without a name, given the structure that this kind
        // of information asks for, with its size.
        unsafe {
            let job = CreateJobObjectW(None, None).ok()?;
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                size_of_val(&limits) as u32,
            )
            .ok()?;
            Some(job.0 as usize)
        }
    });
    if let Some(job) = job {
        // SAFETY: the job is never closed, and `child` holds its own handle.
        // When it fails, the program still ends whenever Sajilo closes.
        let _ = unsafe {
            AssignProcessToJobObject(HANDLE(job as *mut _), HANDLE(child.as_raw_handle()))
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_that_did_not_come_along_is_not_there() {
        let folder = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        assert_eq!(Program::Speaks.within(&folder), None);
        std::fs::create_dir_all(folder.join("voice")).unwrap();
        let name = format!("piper{}", std::env::consts::EXE_SUFFIX);
        let program = folder.join("voice").join(name);
        std::fs::write(&program, "").unwrap();
        assert_eq!(Program::Speaks.within(&folder), Some(program));
        assert_eq!(Program::RunsTheModel.within(&folder), None);
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Not a test of anything: the Sajilo that the next test kills. It starts
    /// a program that would go on for a minute, says which, and waits.
    #[cfg(windows)]
    #[test]
    fn a_sajilo_to_kill() {
        if std::env::var_os("SAJILO_TO_KILL").is_none() {
            return;
        }
        let mut command = Command::new("ping");
        command
            .args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null());
        let child = start(&mut command).unwrap();
        println!("\nstarted {}", child.id());
        std::thread::sleep(std::time::Duration::from_secs(60));
    }

    #[cfg(windows)]
    #[test]
    fn what_it_started_ends_when_sajilo_is_killed() {
        use std::io::{BufRead, BufReader};
        use std::time::{Duration, Instant};

        let mut sajilo = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "assistant::programs::tests::a_sajilo_to_kill"])
            .arg("--nocapture")
            .env("SAJILO_TO_KILL", "1")
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let started = BufReader::new(sajilo.stdout.take().unwrap())
            .lines()
            .map_while(Result::ok)
            .find_map(|line| line.strip_prefix("started ").map(str::to_owned))
            .unwrap();
        let runs = || {
            let list = Command::new("tasklist")
                .args(["/NH", "/FI", &format!("PID eq {started}")])
                .output()
                .unwrap();
            String::from_utf8_lossy(&list.stdout).contains(&started)
        };
        assert!(runs());
        sajilo.kill().unwrap();
        sajilo.wait().unwrap();
        let since = Instant::now();
        while runs() {
            assert!(since.elapsed() < Duration::from_secs(10), "it goes on");
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}
