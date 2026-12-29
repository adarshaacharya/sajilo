use std::sync::OnceLock;

use thiserror::Error;

/// A provider failure is always attributable to a source, so a partial refresh
/// can name which feed went dark instead of blanking the whole bundle.
#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("{source_name}: request failed: {message}")]
    Transport {
        source_name: &'static str,
        message: String,
    },
    #[error("{source_name}: upstream returned HTTP {status}")]
    Status {
        source_name: &'static str,
        status: u16,
    },
    /// The response arrived but did not look like what the parser expects.
    /// Distinct from a transport error because it means the *source changed*,
    /// which is a code fix rather than something that retries away.
    #[error("{source_name}: could not parse response: {message}")]
    Parse {
        source_name: &'static str,
        message: String,
    },
    /// The source answered as it should and has nothing for what was asked: a
    /// customer number it doesn't know, a fund with no prices yet. Nothing is
    /// broken, so [`watch_changed_sources`] doesn't hear of it.
    #[error("{source_name}: {message}")]
    NotFound {
        source_name: &'static str,
        message: String,
    },
}

type ChangedSourceWatcher = Box<dyn Fn(&str, &str) + Send + Sync>;

static WATCHER: OnceLock<ChangedSourceWatcher> = OnceLock::new();

/// Hears of every source that answers with something Sajilo can't read, as
/// its name and what was wrong. Set once, by the app; unset, nothing happens.
///
/// Told here rather than by whoever asked for the data: many sources have
/// another behind them, and a failure that a fallback hides is still one to
/// fix.
pub fn watch_changed_sources(watcher: impl Fn(&str, &str) + Send + Sync + 'static) {
    let _ = WATCHER.set(Box::new(watcher));
}

/// Says that `source_name` no longer answers as its parser expects.
pub fn source_changed(source_name: &str, what: &str) {
    if let Some(watcher) = WATCHER.get() {
        watcher(source_name, what);
    }
}

impl ProviderError {
    /// A response the parser can't read. Also tells [`source_changed`].
    pub fn parse(source_name: &'static str, message: impl Into<String>) -> Self {
        let message = message.into();
        source_changed(source_name, &message);
        Self::Parse {
            source_name,
            message,
        }
    }

    pub fn not_found(source_name: &'static str, message: impl Into<String>) -> Self {
        Self::NotFound {
            source_name,
            message: message.into(),
        }
    }

    /// Tells [`source_changed`] when the address itself is gone. For fixed
    /// addresses only: a 404 for one stock or article is about that one.
    pub fn note_if_gone(&self) {
        if let Self::Status {
            source_name,
            status: status @ (404 | 410),
        } = self
        {
            source_changed(source_name, &format!("HTTP {status}"));
        }
    }

    /// Whether retrying the same request could plausibly succeed. A parse
    /// failure never fixes itself, so the scheduler must not hammer the source.
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Transport { .. } => true,
            Self::Status { status, .. } => *status == 429 || *status >= 500,
            Self::Parse { .. } | Self::NotFound { .. } => false,
        }
    }

    pub fn source_name(&self) -> &'static str {
        match self {
            Self::Transport { source_name, .. }
            | Self::Status { source_name, .. }
            | Self::Parse { source_name, .. }
            | Self::NotFound { source_name, .. } => source_name,
        }
    }
}

pub type Result<T> = std::result::Result<T, ProviderError>;
