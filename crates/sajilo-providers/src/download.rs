//! Downloads one large file, over a connection that may come and go.
//!
//! Unlike everything else fetched here, these files are gigabytes and take
//! an hour on a slow line. So there is no limit on the whole of it, only on
//! silence, and a file that is partly here goes on from where it stopped.
//!
//! What is asked for is a file of a known size. This never writes more than
//! that, whatever the server sends. Whether it is the right file is for the
//! caller to check, by its hash.

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use reqwest::StatusCode;
use reqwest::header::{ACCEPT_ENCODING, CONTENT_RANGE, HeaderValue, RANGE};
use thiserror::Error;

use crate::http::USER_AGENT;

const CONNECT: Duration = Duration::from_secs(15);
/// With nothing arriving for this long, the connection is taken for dead.
const SILENCE: Duration = Duration::from_secs(30);
/// How soon a stop is noticed while nothing arrives.
const NOTICE: Duration = Duration::from_millis(250);

#[derive(Debug, Error)]
pub enum DownloadError {
    #[error("stopped")]
    Stopped,
    /// No connection, or one that broke. What arrived is kept.
    #[error("the connection was lost: {0}")]
    Lost(String),
    /// The server is there and doesn't have it, or not like this.
    #[error("the server answered {0}")]
    Refused(String),
    /// The file can't be written.
    #[error("{0}")]
    Disk(#[from] std::io::Error),
}

impl DownloadError {
    /// Whether the disk is full.
    pub fn no_space(&self) -> bool {
        matches!(self, Self::Disk(error)
            if matches!(error.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded))
    }
}

pub struct Downloader {
    http: reqwest::Client,
}

impl Downloader {
    /// `https_only` also holds for where a server sends us on to.
    pub fn new(https_only: bool) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .connect_timeout(CONNECT)
            .https_only(https_only)
            .build()
            .expect("the default TLS backend always builds");
        Self { http }
    }

    /// Adds what is missing of the `size` bytes at `url` to the file at `to`.
    /// `more` hears after each piece; `stop` is asked often.
    pub async fn fetch(
        &self,
        url: &str,
        to: &Path,
        size: u64,
        stop: &(dyn Fn() -> bool + Sync),
        more: &(dyn Fn() + Sync),
    ) -> Result<(), DownloadError> {
        // Not opened to append: Windows never lets such a file be emptied.
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(to)?;
        let mut here = file.seek(SeekFrom::End(0))?;
        if here > size {
            empty(&mut file)?;
            here = 0;
        }
        if here == size {
            return Ok(());
        }
        let mut request = self
            .http
            .get(url)
            // Packed, a byte of the answer would not be a byte of the file.
            .header(ACCEPT_ENCODING, HeaderValue::from_static("identity"));
        if here > 0 {
            request = request.header(RANGE, format!("bytes={here}-"));
        }
        let mut response = waited(request.send(), stop).await?;
        match response.status() {
            StatusCode::PARTIAL_CONTENT if here > 0 => {
                let from = response
                    .headers()
                    .get(CONTENT_RANGE)
                    .and_then(|range| range.to_str().ok())
                    .and_then(range_start);
                if from != Some(here) {
                    return Err(DownloadError::Refused("with another part".to_owned()));
                }
            }
            // It doesn't do parts, so all of it comes again.
            StatusCode::OK => {
                empty(&mut file)?;
                here = 0;
            }
            status if status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS => {
                return Err(DownloadError::Lost(status.to_string()));
            }
            status => return Err(DownloadError::Refused(status.to_string())),
        }
        while here < size {
            let Some(piece) = waited(response.chunk(), stop).await? else {
                return Err(DownloadError::Lost("it ended early".to_owned()));
            };
            let wanted = usize::try_from(size - here)
                .unwrap_or(usize::MAX)
                .min(piece.len());
            write(&mut file, &piece[..wanted])?;
            here += wanted as u64;
            more();
        }
        // On the disk before anyone calls it whole.
        file.sync_all()?;
        Ok(())
    }
}

fn empty(file: &mut File) -> std::io::Result<()> {
    file.set_len(0)?;
    file.rewind()
}

fn write(file: &mut File, piece: &[u8]) -> Result<(), DownloadError> {
    file.write_all(piece).map_err(DownloadError::Disk)
}

/// Waits for the network, but not after a stop, and not through a silence.
async fn waited<T>(
    what: impl Future<Output = reqwest::Result<T>>,
    stop: &(dyn Fn() -> bool + Sync),
) -> Result<T, DownloadError> {
    let mut what = std::pin::pin!(what);
    let since = Instant::now();
    loop {
        if stop() {
            return Err(DownloadError::Stopped);
        }
        match tokio::time::timeout(NOTICE, &mut what).await {
            Ok(Ok(got)) => return Ok(got),
            Ok(Err(error)) => return Err(DownloadError::Lost(error.without_url().to_string())),
            Err(_) if since.elapsed() >= SILENCE => {
                return Err(DownloadError::Lost(
                    "nothing arrived for a while".to_owned(),
                ));
            }
            Err(_) => {}
        }
    }
}

/// `bytes 500-999/1000` starts at 500.
fn range_start(range: &str) -> Option<u64> {
    range
        .strip_prefix("bytes ")?
        .split_once('-')?
        .0
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::net::{Ipv4Addr, TcpListener};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use super::*;

    /// A server on this computer that answers each request with the next of
    /// `answers`, as they are, and closes. Remembers what was asked.
    fn server(answers: Vec<Vec<u8>>) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let heard = Arc::clone(&asked);
        std::thread::spawn(move || {
            for answer in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = String::new();
                let mut from = BufReader::new(stream.try_clone().unwrap());
                while !request.ends_with("\r\n\r\n") {
                    from.read_line(&mut request).unwrap();
                }
                heard.lock().unwrap().push(request.to_lowercase());
                let _ = stream.write_all(&answer);
            }
        });
        (url, asked)
    }

    fn answer(status: &str, headers: &str, body: &[u8]) -> Vec<u8> {
        let head = format!("HTTP/1.1 {status}\r\n{headers}connection: close\r\n\r\n");
        [head.as_bytes(), body].concat()
    }

    fn place() -> PathBuf {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let next = NEXT.fetch_add(1, Ordering::SeqCst);
        let place =
            std::env::temp_dir().join(format!("sajilo-download-{}-{next}", std::process::id()));
        let _ = std::fs::remove_file(&place);
        place
    }

    fn fetch(url: &str, to: &Path, size: u64) -> Result<(), DownloadError> {
        fetch_until(url, to, size, &|| false)
    }

    fn fetch_until(
        url: &str,
        to: &Path,
        size: u64,
        stop: &(dyn Fn() -> bool + Sync),
    ) -> Result<(), DownloadError> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(Downloader::new(false).fetch(url, to, size, stop, &|| {}))
    }

    #[test]
    fn a_cut_connection_goes_on_where_it_was() {
        let to = place();
        let (url, asked) = server(vec![
            answer("200 OK", "content-length: 10\r\n", b"01234"),
            answer(
                "206 Partial Content",
                "content-length: 5\r\ncontent-range: bytes 5-9/10\r\n",
                b"56789",
            ),
        ]);
        assert!(matches!(fetch(&url, &to, 10), Err(DownloadError::Lost(_))));
        assert_eq!(std::fs::read(&to).unwrap(), b"01234");
        fetch(&url, &to, 10).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), b"0123456789");
        let asked = asked.lock().unwrap();
        assert!(!asked[0].contains("range:"));
        assert!(asked[1].contains("range: bytes=5-"));
        assert!(asked[1].contains("accept-encoding: identity"));
    }

    #[test]
    fn a_server_that_does_no_parts_sends_all_of_it_again() {
        let to = place();
        std::fs::write(&to, "xxx").unwrap();
        let (url, _) = server(vec![answer("200 OK", "content-length: 5\r\n", b"01234")]);
        fetch(&url, &to, 5).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), b"01234");
    }

    #[test]
    fn the_wrong_part_is_not_added() {
        let to = place();
        std::fs::write(&to, "012").unwrap();
        let (url, _) = server(vec![answer(
            "206 Partial Content",
            "content-length: 5\r\ncontent-range: bytes 0-4/5\r\n",
            b"01234",
        )]);
        assert!(matches!(
            fetch(&url, &to, 5),
            Err(DownloadError::Refused(_))
        ));
        assert_eq!(std::fs::read(&to).unwrap(), b"012");
    }

    #[test]
    fn never_more_than_was_asked_for() {
        let to = place();
        let (url, _) = server(vec![answer("200 OK", "", &[b'x'; 100_000])]);
        fetch(&url, &to, 10).unwrap();
        assert_eq!(std::fs::metadata(&to).unwrap().len(), 10);
    }

    #[test]
    fn what_is_whole_is_not_asked_for() {
        let to = place();
        std::fs::write(&to, "01234").unwrap();
        fetch("http://127.0.0.1:1/nobody", &to, 5).unwrap();
    }

    #[test]
    fn missing_is_not_the_same_as_unreachable() {
        let (url, _) = server(vec![
            answer("404 Not Found", "", b""),
            answer("503 Service Unavailable", "", b""),
        ]);
        let to = place();
        assert!(matches!(
            fetch(&url, &to, 5),
            Err(DownloadError::Refused(_))
        ));
        assert!(matches!(fetch(&url, &to, 5), Err(DownloadError::Lost(_))));
        assert!(matches!(
            fetch("http://127.0.0.1:1/nobody", &to, 5),
            Err(DownloadError::Lost(_))
        ));
    }

    #[test]
    fn a_stop_is_noticed_while_nothing_arrives() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let since = Instant::now();
        let stopped = fetch_until(&url, &place(), 5, &|| {
            since.elapsed() > Duration::from_millis(100)
        });
        assert!(matches!(stopped, Err(DownloadError::Stopped)));
        assert!(since.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn reads_where_a_part_begins() {
        assert_eq!(range_start("bytes 500-999/1000"), Some(500));
        assert_eq!(range_start("bytes */1000"), None);
        assert_eq!(range_start("items 5-9/10"), None);
    }
}
