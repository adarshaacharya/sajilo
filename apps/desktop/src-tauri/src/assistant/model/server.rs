//! The program that runs the model, on this computer and only while needed.
//!
//! The model takes some two gigabytes of memory, so it is not kept: it starts
//! when the assistant's window opens and stops after a few quiet minutes, or
//! with Sajilo. It also makes way for the listening program; see
//! [`super::turns`]. If it stops by itself it is started again for the next
//! question.
//!
//! It listens on this computer alone, on a port and with a key picked anew
//! each time, so that neither another program nor a page in a browser can put
//! questions to it.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::asking::Shown;
use super::turns::Turns;
use crate::assistant::parts::Files;
use crate::assistant::programs;

type Result<T> = std::result::Result<T, String>;

/// Where a running server is, and what it asks to be shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub url: String,
    pub key: String,
}

/// How to start it, given the port to listen on and the key to ask for.
pub type Start = Box<dyn Fn(u16, &str) -> Command + Send + Sync>;

/// How long to wait for what.
#[derive(Debug, Clone, Copy)]
pub struct Patience {
    /// To read the model from the disk.
    pub starting: Duration,
    /// With no question, before it is stopped.
    pub quiet: Duration,
}

pub struct Server {
    start: Start,
    patience: Patience,
    running: Mutex<Option<Running>>,
    turns: Arc<Turns>,
    /// Asked to stop while it was still starting.
    unwanted: AtomicBool,
}

struct Running {
    program: Child,
    /// Ends the program if Sajilo is killed and can't; see [`outlived`].
    watch: Option<Child>,
    at: Address,
    port: u16,
    last_used: Instant,
}

/// What a slot has room for, in word pieces: the longer list and a request.
const ROOM: usize = 8192;

/// llama.cpp's server. Each list of actions has a slot of its own, and so has
/// writing English words in English letters where that is wanted; see
/// [`super::asking::Shown`]. What our training changed
/// in the model can be in it already, or a file of its own that is put on top.
/// `lists` is a folder for what it made of the lists; see [`super::lists`].
pub fn llama(program: PathBuf, files: &Files, lists: Option<PathBuf>) -> Start {
    let Files {
        model,
        trained,
        letters,
        ..
    } = files.clone();
    let slots = Shown::LISTS + usize::from(letters.is_some());
    Box::new(move |port, key| {
        let mut command = Command::new(&program);
        command
            .arg("-m")
            .arg(&model)
            .args(["-ngl", "99", "-c", &(slots * ROOM).to_string()])
            .args(["-np", &slots.to_string()])
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            .args(["--no-webui", "--jinja", "--reasoning", "off"])
            .args(["--cache-ram", "0"])
            // What the model knows of each word piece, a table of 200
            // megabytes, is read from the file where it is needed instead of
            // all of it at the start. No answer changes.
            .args(["--lazy-mode", "on"])
            // Not an argument: every program can read those.
            .env("LLAMA_API_KEY", key);
        // In the order of the numbers in `asking`, which says with each which
        // of them a request is for.
        for top in trained.iter().chain(&letters) {
            command.arg("--lora").arg(top);
        }
        if let Some(lists) = &lists {
            // As the folder it is started in: on Windows it doesn't find one
            // that is named in Nepali letters.
            command.args(["--slot-save-path", "."]).current_dir(lists);
        }
        command
    })
}

impl Server {
    pub fn new(start: Start, patience: Patience, turns: Arc<Turns>) -> Self {
        Self {
            start,
            patience,
            turns,
            running: Mutex::new(None),
            unwanted: AtomicBool::new(false),
        }
    }

    /// Where to ask, starting it first if it isn't running. Waits for that,
    /// and for a request that is still being spoken: not for the main thread.
    /// Of several who come at once the first starts it and the others wait.
    pub fn address(self: &Arc<Self>) -> Result<Address> {
        let mut running = loop {
            self.turns.wait();
            self.unwanted.store(false, Ordering::SeqCst);
            let running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
            // Not while holding it: who listens has to stop the one that runs.
            if !self.turns.is_hearing() {
                break running;
            }
        };
        if let Some(now) = running.as_mut()
            && matches!(now.program.try_wait(), Ok(None))
        {
            now.last_used = Instant::now();
            return Ok(now.at.clone());
        }
        *running = None;
        let started = self.start()?;
        let at = started.at.clone();
        *running = Some(started);
        drop(running);
        self.stop_when_quiet();
        Ok(at)
    }

    fn start(&self) -> Result<Running> {
        let port = free_port().map_err(|error| error.to_string())?;
        let key = uuid::Uuid::new_v4().simple().to_string();
        let mut command = (self.start)(port, &key);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let program = programs::start(&mut command)
            .map_err(|error| format!("The assistant's model couldn't be started: {error}"))?;
        let mut running = Running {
            watch: outlived(program.id()),
            program,
            at: Address {
                url: format!("http://127.0.0.1:{port}"),
                key,
            },
            port,
            last_used: Instant::now(),
        };
        // Dropping `running` on the way out stops the program.
        let begun = Instant::now();
        while !is_ready(running.port) {
            if let Ok(Some(status)) = running.program.try_wait() {
                return Err(format!("The assistant's model didn't start: {status}"));
            }
            if self.unwanted.load(Ordering::SeqCst) || self.makes_way() {
                return Err("The assistant's model is no longer needed.".to_owned());
            }
            if begun.elapsed() > self.patience.starting {
                return Err("The assistant's model took too long to start.".to_owned());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        running.last_used = Instant::now();
        Ok(running)
    }

    /// Stops it, or lets it not start.
    pub fn stop(&self) {
        self.unwanted.store(true, Ordering::SeqCst);
        *self.running.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Whether it may not run now, because someone speaks.
    pub fn makes_way(&self) -> bool {
        self.turns.is_hearing()
    }

    /// Stops the one at `at`, which has gone wrong. Another started since is
    /// left alone.
    pub fn give_up_on(&self, at: &Address) {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        if running.as_ref().is_some_and(|now| now.at == *at) {
            *running = None;
        }
    }

    /// Watches this start of it, until it has been quiet long enough or is
    /// gone.
    fn stop_when_quiet(self: &Arc<Self>) {
        let server = Arc::downgrade(self);
        let quiet = self.patience.quiet;
        std::thread::spawn(move || {
            let mut left = quiet;
            loop {
                std::thread::sleep(left);
                let Some(server) = server.upgrade() else {
                    return;
                };
                let mut running = server
                    .running
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                let Some(now) = running.as_ref() else {
                    return;
                };
                left = quiet.saturating_sub(now.last_used.elapsed());
                if left.is_zero() {
                    *running = None;
                    return;
                }
            }
        });
    }

    pub fn is_running(&self) -> bool {
        self.running
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_mut()
            .is_some_and(|now| matches!(now.program.try_wait(), Ok(None)))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // The watch first: once the program is gone its number may be
        // another's.
        if let Some(watch) = &mut self.watch {
            let _ = watch.kill();
            let _ = watch.wait();
        }
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

/// A port nothing listens on now.
fn free_port() -> std::io::Result<u16> {
    Ok(TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
        .local_addr()?
        .port())
}

/// Whether the server has read its model: `/health` answers 200 only then.
fn is_ready(port: u16) -> bool {
    let ask = || -> std::io::Result<bool> {
        let wait = Some(Duration::from_secs(1));
        let mut to = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
        to.set_read_timeout(wait)?;
        to.set_write_timeout(wait)?;
        to.write_all(b"GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")?;
        let mut status = [0; 12];
        to.read_exact(&mut status)?;
        Ok(status.ends_with(b" 200"))
    };
    ask().unwrap_or(false)
}

/// Sajilo can be killed, and then has no chance to stop the program, which
/// would keep its two gigabytes until the next restart. So a shell that does
/// nothing holds the other end of a pipe: when Sajilo is gone, however it
/// went, the pipe closes and the shell ends the program.
#[cfg(unix)]
fn outlived(program: u32) -> Option<Child> {
    Command::new("/bin/sh")
        .args(["-c", "cat >/dev/null; kill -9 \"$0\"", &program.to_string()])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

/// There, [`programs::start`] sees to it.
#[cfg(not(unix))]
const fn outlived(_program: u32) -> Option<Child> {
    None
}
