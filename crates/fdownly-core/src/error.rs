//! Error types for FDownly core

use thiserror::Error;
use uuid::Uuid;

/// Errors that can occur in FDownly core
#[derive(Debug, Error)]
pub enum FDownlyError {
    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Download not found: {0}")]
    NotFound(Uuid),

    #[error("Invalid URL: {0}")]
    InvalidUrl(String),

    #[error("Resume not supported for this download")]
    ResumeNotSupported,

    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("Download was cancelled")]
    Cancelled,

    #[error("Download was paused")]
    Paused,

    #[error("Invalid operation: {0}")]
    InvalidOperation(String),

    /// The file is still where it was.
    #[error("\"{file}\" could not be moved to the Recycle Bin or Trash: {reason}")]
    Recycle { file: String, reason: String },

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("Download already exists: {0}")]
    AlreadyExists(Uuid),

    #[error("Server error: {status} - {message}")]
    ServerError { status: u16, message: String },

    #[error("Authentication required for {domain} (HTTP {status})")]
    AuthenticationRequired { domain: String, url: String, status: u16 },

    #[error("Timeout")]
    Timeout,

    /// A ranged request came back as the whole file (or the wrong range).
    /// The task falls back to one connection from the start.
    #[error("The server ignored the requested byte range ({0})")]
    RangeIgnored(String),

    /// The connection ended before the expected bytes arrived. Retried.
    #[error("Connection ended early: received {received} of {expected} bytes")]
    Incomplete { received: u64, expected: u64 },

    /// After all parts finished, the total does not match the server's size.
    #[error("Downloaded {received} bytes but the server reported {expected}")]
    SizeMismatch { received: u64, expected: u64 },

    /// The file on the server changed (size, ETag or Last-Modified) since
    /// the download started, so earlier parts cannot be combined with new ones.
    #[error("The file on the server changed since the download started ({0})")]
    SourceChanged(String),

    /// 429, or a 5xx/408 that is worth waiting for. `retry_after` is the
    /// server's `Retry-After`, in seconds, when it sent one.
    #[error("The server asked to retry later (HTTP {status})")]
    RetryLater { status: u16, retry_after: Option<u64> },

    /// A file-sharing site (named first) refused, or its link cannot be used.
    /// Trying again at once is no use.
    #[error("{0}: {1}")]
    Share(&'static str, String),

    /// The file's temporary address stopped working; the task asks for another.
    #[error("The download address expired")]
    AddressExpired,

    /// The playlist needs something the stream downloader cannot do.
    #[error("This stream cannot be downloaded: {0}")]
    UnsupportedStream(&'static str),

    #[error("Unknown error: {0}")]
    Unknown(String),
}

impl FDownlyError {
    /// Check if this error is retryable
    pub fn is_retryable(&self) -> bool {
        match self {
            FDownlyError::Network(_)
            | FDownlyError::Timeout
            | FDownlyError::Incomplete { .. }
            | FDownlyError::RetryLater { .. } => true,
            FDownlyError::ServerError { status, .. } => *status >= 500,
            FDownlyError::AuthenticationRequired { .. } => true, // Retryable after user provides credentials
            _ => false,
        }
    }
}

/// `Retry-After` as seconds from now: delta-seconds or an HTTP date.
pub fn parse_retry_after(value: &str, now: chrono::DateTime<chrono::Utc>) -> Option<u64> {
    let value = value.trim();
    if let Ok(secs) = value.parse::<u64>() {
        return Some(secs);
    }
    let when = chrono::DateTime::parse_from_rfc2822(value).ok()?;
    Some((when.with_timezone(&chrono::Utc) - now).num_seconds().max(0) as u64)
}

// Allow converting to String for Tauri commands
impl From<FDownlyError> for String {
    fn from(error: FDownlyError) -> Self {
        error.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_after_seconds_and_dates() {
        let now = chrono::DateTime::parse_from_rfc2822("Wed, 21 Oct 2015 07:28:00 GMT").unwrap().with_timezone(&chrono::Utc);
        assert_eq!(parse_retry_after("120", now), Some(120));
        assert_eq!(parse_retry_after(" 0 ", now), Some(0));
        assert_eq!(parse_retry_after("Wed, 21 Oct 2015 07:29:30 GMT", now), Some(90));
        assert_eq!(parse_retry_after("Wed, 21 Oct 2015 07:00:00 GMT", now), Some(0));
        assert_eq!(parse_retry_after("soon", now), None);
        assert_eq!(parse_retry_after("-5", now), None);
    }
}
