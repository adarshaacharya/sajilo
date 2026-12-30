//! A stand-in for the model server, for the tests: it answers with whatever
//! it is told to and remembers what it was asked.
//!
//! It runs on a thread, or as a program of its own to be started, killed and
//! left hanging: the test program runs itself with only [`serve`] in it, which
//! works the same on every system.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

use super::server::{Address, Start};

/// What came in: the path, the key it was shown, and the body.
#[derive(Debug, Clone)]
pub struct Asked {
    pub path: String,
    pub key: Option<String>,
    pub body: String,
}

pub enum Answer {
    /// This status and body.
    Http(u16, String),
    /// Nothing, for a long time.
    Hang,
    /// Hangs up in the middle of it.
    HangUp,
}

/// A reply that names these actions.
pub fn calls(calls: &[(&str, Value)]) -> Answer {
    let calls: Vec<Value> = calls
        .iter()
        .enumerate()
        .map(|(index, (name, args))| {
            json!({
                "id": format!("call_{index}"),
                "type": "function",
                "function": { "name": name, "arguments": args.to_string() },
            })
        })
        .collect();
    reply(
        "tool_calls",
        json!({ "role": "assistant", "content": "", "tool_calls": calls }),
    )
}

/// A reply of one word.
pub fn word(word: &str) -> Answer {
    reply("stop", json!({ "role": "assistant", "content": word }))
}

/// A reply of one word, with how likely each piece of it was.
pub fn sure(word: &str, logprobs: &Value) -> Answer {
    let message = json!({ "role": "assistant", "content": word });
    let mut body = envelope("stop", message);
    body["choices"][0]["logprobs"] = logprobs.clone();
    Answer::Http(200, body.to_string())
}

pub fn reply(finish: &str, message: Value) -> Answer {
    Answer::Http(200, envelope(finish, message).to_string())
}

/// What llama.cpp's server puts around a reply.
fn envelope(finish: &str, message: Value) -> Value {
    json!({
        "id": "chatcmpl-1",
        "object": "chat.completion",
        "created": 1,
        "model": "model",
        "choices": [{ "index": 0, "finish_reason": finish, "message": message }],
        "usage": { "prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2 },
    })
}

/// Answers every question with `answer` and leaves the line open for the next
/// one, but only for `idle`: llama.cpp's server hangs up after five seconds.
pub fn that_hangs_up_after(idle: Duration, answer: fn() -> Answer) -> Address {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            std::thread::spawn(move || {
                stream.set_read_timeout(Some(idle)).unwrap();
                let mut from = BufReader::new(stream.try_clone().unwrap());
                while question(&mut from).is_ok() {
                    if let Answer::Http(status, body) = answer() {
                        let _ = http(&stream, status, &body, "keep-alive");
                    }
                }
            });
        }
    });
    Address {
        url: format!("http://127.0.0.1:{port}"),
        key: "a key".to_owned(),
    }
}

/// Runs on a thread until the test ends. `answers` gets each question, but
/// not the looks at `/health`.
pub fn on_a_thread(
    mut answers: impl FnMut(&Asked) -> Answer + Send + 'static,
) -> (Address, Arc<Mutex<Vec<Asked>>>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&asked);
    std::thread::spawn(move || {
        run(&listener, |question| {
            seen.lock().unwrap().push(question.clone());
            answers(question)
        });
    });
    let at = Address {
        url: format!("http://127.0.0.1:{port}"),
        key: "a key".to_owned(),
    };
    (at, asked)
}

fn run(listener: &TcpListener, mut answers: impl FnMut(&Asked) -> Answer) {
    for stream in listener.incoming().map_while(Result::ok) {
        let _ = one(stream, &mut answers);
    }
}

fn http(mut to: &TcpStream, status: u16, body: &str, line: &str) -> std::io::Result<()> {
    write!(
        to,
        "HTTP/1.1 {status} -\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: {line}\r\n\r\n{body}",
        body.len()
    )
}

/// One question, then the connection is closed.
fn one(stream: TcpStream, answers: &mut impl FnMut(&Asked) -> Answer) -> std::io::Result<()> {
    let asked = question(&mut BufReader::new(stream.try_clone()?))?;
    let answer = if asked.path == "/health" {
        Answer::Http(200, "{}".to_owned())
    } else {
        answers(&asked)
    };
    let mut to = stream;
    match answer {
        Answer::Http(status, body) => http(&to, status, &body, "close"),
        Answer::Hang => {
            std::thread::sleep(Duration::from_secs(60));
            Ok(())
        }
        Answer::HangUp => write!(to, "HTTP/1.1 200 -\r\nContent-Length: 500\r\n\r\n{{"),
    }
}

fn question(from: &mut BufReader<TcpStream>) -> std::io::Result<Asked> {
    let mut line = String::new();
    if from.read_line(&mut line)? == 0 {
        return Err(std::io::ErrorKind::UnexpectedEof.into());
    }
    let path = line.split(' ').nth(1).unwrap_or_default().to_owned();
    let (mut length, mut key) = (0, None);
    loop {
        line.clear();
        from.read_line(&mut line)?;
        let Some((name, value)) = line.trim().split_once(':') else {
            break;
        };
        match name.to_lowercase().as_str() {
            "content-length" => length = value.trim().parse().unwrap_or(0),
            "authorization" => key = value.trim().strip_prefix("Bearer ").map(str::to_owned),
            _ => {}
        }
    }
    let mut body = vec![0; length];
    from.read_exact(&mut body)?;
    Ok(Asked {
        path,
        key,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

const HOW: &str = "SAJILO_PRETEND_MODEL";
const PORT: &str = "SAJILO_PRETEND_PORT";
const FOLDER: &str = "SAJILO_PRETEND_FOLDER";

/// Starts [`serve`] as a program of its own, behaving as `how`. In `folder`
/// it leaves a file for each time it was started.
pub fn program(how: &'static str, folder: &Path) -> Start {
    let folder = PathBuf::from(folder);
    Box::new(move |port, _| {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", "assistant::model::pretend::serve"])
            .env(HOW, how)
            .env(PORT, port.to_string())
            .env(FOLDER, &folder);
        command
    })
}

pub fn times_started(folder: &Path) -> usize {
    std::fs::read_dir(folder).unwrap().count()
}

/// Not a test of anything: the program that [`program`] starts. Run with the
/// others it does nothing.
#[test]
fn serve() {
    let Ok(how) = std::env::var(HOW) else {
        return;
    };
    let folder = PathBuf::from(std::env::var_os(FOLDER).unwrap());
    let port: u16 = std::env::var(PORT).unwrap().parse().unwrap();
    let before = times_started(&folder);
    std::fs::write(
        folder.join(std::process::id().to_string()),
        "the program that runs the model",
    )
    .unwrap();
    if how == "won't start" {
        std::process::exit(3);
    }
    if how == "never ready" {
        std::thread::sleep(Duration::from_secs(60));
    }
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).unwrap();
    run(&listener, |asked| match how.as_str() {
        "crashes once" if before == 0 => std::process::exit(9),
        "always crashes" => std::process::exit(9),
        "hangs once" if before == 0 => Answer::Hang,
        "hangs" => Answer::Hang,
        "answers rightly" => {
            let (_, action) = super::TRIAL
                .into_iter()
                .find(|(request, _)| asked.body.contains(request))
                .unwrap();
            calls(&[(action, json!({}))])
        }
        _ => word("none"),
    });
}
