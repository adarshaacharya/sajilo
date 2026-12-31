//! The real source of the assistant's parts: the releases named in the signed
//! list ([`AssistantPack`]), from wherever the list says they are.
//!
//! The list is trusted, the servers are not. A file that isn't the one the
//! list names, by its hash, is thrown away and tried from the next place.

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use sajilo_api::assistant::AssistantPart;
use sajilo_api::assistant_releases::{AssistantPack, Release, ReleaseFile};
use sajilo_config::sha2::{Digest, Sha256};
use sajilo_core::config::Pack;
use sajilo_providers::download::{DownloadError, Downloader};

use super::parts::{Broke, Source};
use super::programs::Program;
use crate::system::limited;

/// How often the pages hear how far it is. A piece is a few kilobytes.
const TELL: Duration = Duration::from_millis(250);

/// This Sajilo's version, for releases that need a newer one.
static VERSION: OnceLock<String> = OnceLock::new();

pub fn this_is(version: String) {
    let _ = VERSION.set(version);
}

pub struct Listed;

/// For a development build: a list on this computer, whose files may be on
/// this computer too, to try a download before anything is published.
///
/// ```sh
/// SAJILO_ASSISTANT_RELEASES=/path/to/assistant.json bun run tauri dev
/// ```
#[cfg(debug_assertions)]
fn own_list() -> Option<AssistantPack> {
    // Read again each time, so that a new release can be tried by editing it.
    let path = std::env::var_os("SAJILO_ASSISTANT_RELEASES")?;
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

impl Source for Listed {
    fn release(&self, part: AssistantPart) -> Option<Release> {
        let version = VERSION.get()?;
        #[cfg(debug_assertions)]
        if let Some(list) = own_list() {
            return list.release(part, version).cloned();
        }
        AssistantPack::active().release(part, version).cloned()
    }

    fn runs(&self, part: AssistantPart, _folder: &Path) -> bool {
        match part {
            AssistantPart::Understands => Program::RunsTheModel,
            AssistantPart::Hears => Program::Listens,
            AssistantPart::ManVoice | AssistantPart::WomanVoice => Program::Speaks,
        }
        .starts()
    }

    fn is_limited(&self, _folder: &Path) -> bool {
        limited::is_limited().unwrap_or(false)
    }

    fn fetch(
        &self,
        file: &ReleaseFile,
        to: &Path,
        stop: &AtomicBool,
        more: &(dyn Fn() + Sync),
    ) -> std::result::Result<(), Broke> {
        fetch(file, to, stop, more)
    }
}

/// Gets `file` from the first place that has it.
fn fetch(
    file: &ReleaseFile,
    to: &Path,
    stop: &AtomicBool,
    more: &(dyn Fn() + Sync),
) -> std::result::Result<(), Broke> {
    let stopped = || stop.load(Ordering::SeqCst);
    let told = Mutex::new(None::<Instant>);
    let sometimes = || {
        let mut told = told.lock().unwrap_or_else(PoisonError::into_inner);
        if told.is_none_or(|told| told.elapsed() >= TELL) {
            *told = Some(Instant::now());
            more();
        }
    };
    // Released builds follow no server to a page without encryption.
    let downloader = Downloader::new(!cfg!(debug_assertions));
    let mut lost = false;
    let mut last = "it is nowhere to be had".to_owned();
    for url in &file.urls {
        let got = tauri::async_runtime::block_on(
            downloader.fetch(url, to, file.size, &stopped, &sometimes),
        );
        match got {
            Ok(()) => match is_right(file, to, stop) {
                Ok(Some(true)) => {
                    more();
                    return Ok(());
                }
                Ok(Some(false)) => {
                    let _ = std::fs::remove_file(to);
                    last = format!("{} from {url} isn't the file the list names", file.sha256);
                    eprintln!("sajilo: assistant download: {last}");
                }
                Ok(None) => return Err(Broke::Stopped),
                Err(error) => return Err(Broke::Other(error.to_string())),
            },
            Err(DownloadError::Stopped) => return Err(Broke::Stopped),
            Err(DownloadError::Lost(_)) => lost = true,
            Err(error @ DownloadError::Disk(_)) => return Err(Broke::Other(error.to_string())),
            Err(DownloadError::Refused(why)) => last = format!("{url}: {why}"),
        }
    }
    // One that can't be reached now may have it later.
    Err(if lost {
        Broke::Offline
    } else {
        Broke::Other(last)
    })
}

/// Whether the file at `path` is the one the list names. `None` when it was
/// stopped: reading two gigabytes takes some seconds.
fn is_right(file: &ReleaseFile, path: &Path, stop: &AtomicBool) -> std::io::Result<Option<bool>> {
    let mut from = File::open(path)?;
    let mut hash = Sha256::new();
    let mut piece = vec![0; 1024 * 1024];
    loop {
        if stop.load(Ordering::SeqCst) {
            return Ok(None);
        }
        match from.read(&mut piece) {
            Ok(0) => break,
            Ok(read) => hash.update(&piece[..read]),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(Some(
        sajilo_config::hex(&hash.finalize()) == file.sha256.to_ascii_lowercase(),
    ))
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader, Write};
    use std::net::{Ipv4Addr, TcpListener};
    use std::path::PathBuf;

    use sajilo_api::assistant_releases::FileRole;

    use super::*;

    /// A server that answers everything with `body`, or with a 404.
    fn server(body: Option<&'static [u8]>) -> String {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut line = String::new();
                let mut from = BufReader::new(stream.try_clone().unwrap());
                while from.read_line(&mut line).is_ok_and(|read| read > 2) {
                    line.clear();
                }
                let status = if body.is_some() { "200 OK" } else { "404 -" };
                let body = body.unwrap_or_default();
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(body);
            }
        });
        url
    }

    const NOBODY: &str = "http://127.0.0.1:1/file";

    fn get(urls: &[&str]) -> (std::result::Result<(), Broke>, PathBuf) {
        let file = ReleaseFile {
            role: FileRole::Model,
            sha256: sajilo_config::sha256_hex(b"the model"),
            size: 9,
            urls: urls.iter().map(|url| (*url).to_owned()).collect(),
        };
        let to = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        (fetch(&file, &to, &AtomicBool::new(false), &|| {}), to)
    }

    #[test]
    fn a_file_that_is_not_the_one_named_is_never_kept() {
        let (got, to) = get(&[&server(Some(b"not model"))]);
        assert!(matches!(got, Err(Broke::Other(why)) if why.contains("isn't the file")));
        assert!(!to.exists());
    }

    #[test]
    fn the_next_place_is_tried() {
        let (wrong, missing) = (server(Some(b"not model")), server(None));
        let (got, to) = get(&[NOBODY, &missing, &wrong, &server(Some(b"the model"))]);
        assert_eq!(got, Ok(()));
        assert_eq!(std::fs::read(to).unwrap(), b"the model");
    }

    #[test]
    fn it_waits_for_the_internet_but_not_for_a_file_nobody_has() {
        assert_eq!(get(&[NOBODY]).0, Err(Broke::Offline));
        let missing = server(None);
        assert_eq!(get(&[&missing, NOBODY]).0, Err(Broke::Offline));
        assert!(matches!(get(&[&missing]).0, Err(Broke::Other(_))));
    }

    /// Everything Sajilo offers can be had, and is what the list names.
    /// `SAJILO_ASSISTANT_FILES` is a folder to keep it in, as `hears-model`.
    #[test]
    #[ignore = "downloads all of the assistant"]
    fn all_the_list_names_can_be_downloaded() {
        let keep = std::env::var_os("SAJILO_ASSISTANT_FILES").map(PathBuf::from);
        let folder = keep.clone().unwrap_or_else(|| {
            std::env::temp_dir().join(format!("sajilo-files-{}", uuid::Uuid::new_v4()))
        });
        std::fs::create_dir_all(&folder).unwrap();
        let list: AssistantPack = serde_json::from_str(AssistantPack::bundled_json()).unwrap();
        let parts = [
            ("understands", &list.understands),
            ("hears", &list.hears),
            ("man-voice", &list.man_voice),
            ("woman-voice", &list.woman_voice),
        ];
        for (part, releases) in parts {
            for (index, release) in releases.iter().enumerate() {
                for file in &release.files {
                    // The first is the one that is offered.
                    let older = if index == 0 { "" } else { &release.version };
                    let role = serde_json::to_value(file.role).unwrap();
                    let name = format!("{part}-{}{older}", role.as_str().unwrap());
                    let (to, begun) = (folder.join(&name), Instant::now());
                    let got = fetch(file, &to, &AtomicBool::new(false), &|| {});
                    assert_eq!(got, Ok(()), "{name}");
                    println!("{name}: {} bytes in {:?}", file.size, begun.elapsed());
                }
            }
        }
        if keep.is_none() {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}
