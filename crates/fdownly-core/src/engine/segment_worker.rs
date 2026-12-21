//! Segment worker - downloads a single segment to a temporary file
//!
//! Each segment worker is independent and writes to its own temp file.
//! On completion, all segment files are merged into the final file.

use crate::engine::rate_limiter::RateLimiter;
use crate::engine::persistence::DownloadDatabase;
use crate::error::FDownlyError;
use fdownly_types::{CoreEvent, Segment};
use futures::StreamExt;
use super::SiteClient;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tokio::fs::OpenOptions;
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio::sync::broadcast;
use tracing::{debug, info};
use uuid::Uuid;

/// Result of a segment download
pub struct SegmentResult {
    /// Path to the downloaded segment file
    pub path: PathBuf,
    /// Total size discovered during download (if previously unknown)
    pub discovered_size: Option<u64>,
}

/// A segment worker that downloads a byte range to a temporary file
pub struct SegmentWorker {
    download_id: Uuid,
    segment: Segment,
    url: String,
    temp_file_path: PathBuf,
    client: SiteClient,
    rate_limiter: RateLimiter,
    /// Speed limit shared by all downloads.
    global_rate_limiter: RateLimiter,
    db: DownloadDatabase,
    event_tx: broadcast::Sender<CoreEvent>,
    paused: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
    downloaded_bytes: Arc<AtomicU64>,
    /// Optional credentials for authenticated downloads
    credentials: Option<(String, String)>, // (username, password)
    /// Optional browser cookies for session-based authentication
    cookies: Option<String>,
    pub(super) referrer: Option<String>,
    /// Validator (strong ETag or Last-Modified) sent as `If-Range`, so a
    /// changed file comes back whole instead of as a range of the new file.
    if_range: Option<String>,
    /// The file's size as the download knows it; a 206 whose
    /// `Content-Range` total differs means the file changed.
    expected_total: Option<u64>,
    /// Global and per-server connection caps (DL-008).
    limiter: Option<super::ConnectionLimiter>,
    /// Bytes written by this source (mirror statistics).
    source_bytes: Option<Arc<AtomicU64>>,
    /// The address works for a while only (`share`).
    temporary: bool,
    /// The server sends the file encrypted; it is saved decrypted.
    cipher: Option<crate::share::Cipher>,
}

impl SegmentWorker {
    /// Create a new segment worker
    pub fn new(
        download_id: Uuid,
        segment: Segment,
        url: String,
        temp_dir: PathBuf,
        client: impl Into<SiteClient>,
        rate_limiter: RateLimiter,
        db: DownloadDatabase,
        event_tx: broadcast::Sender<CoreEvent>,
        paused: Arc<AtomicBool>,
        cancelled: Arc<AtomicBool>,
        downloaded_bytes: Arc<AtomicU64>,
    ) -> Self {
        let temp_file_path = temp_dir.join(format!(
            "{}_segment_{}.part",
            download_id, segment.index
        ));
        
        Self {
            download_id,
            segment,
            url,
            temp_file_path,
            client: client.into(),
            rate_limiter,
            global_rate_limiter: RateLimiter::unlimited(),
            db,
            event_tx,
            paused,
            cancelled,
            downloaded_bytes,
            credentials: None,
            cookies: None,
            referrer: None,
            if_range: None,
            expected_total: None,
            limiter: None,
            source_bytes: None,
            temporary: false,
            cipher: None,
        }
    }
    
    /// Create a new segment worker with credentials and cookies
    pub fn new_with_credentials(
        download_id: Uuid,
        segment: Segment,
        url: String,
        temp_dir: PathBuf,
        client: impl Into<SiteClient>,
        rate_limiter: RateLimiter,
        db: DownloadDatabase,
        event_tx: broadcast::Sender<CoreEvent>,
        paused: Arc<AtomicBool>,
        cancelled: Arc<AtomicBool>,
        downloaded_bytes: Arc<AtomicU64>,
        credentials: Option<(String, String)>,
        cookies: Option<String>,
    ) -> Self {
        let temp_file_path = temp_dir.join(format!(
            "{}_segment_{}.part",
            download_id, segment.index
        ));
        
        Self {
            download_id,
            segment,
            url,
            temp_file_path,
            client: client.into(),
            rate_limiter,
            global_rate_limiter: RateLimiter::unlimited(),
            db,
            event_tx,
            paused,
            cancelled,
            downloaded_bytes,
            credentials,
            cookies,
            referrer: None,
            if_range: None,
            expected_total: None,
            limiter: None,
            source_bytes: None,
            temporary: false,
            cipher: None,
        }
    }

    /// Also count written bytes here (per-source statistics).
    pub fn with_source_counter(mut self, counter: Arc<AtomicU64>) -> Self {
        self.source_bytes = Some(counter);
        self
    }

    /// The address was given by a file-sharing site for this start. With a
    /// cipher, decrypt what arrives.
    pub fn with_temporary_address(mut self, cipher: Option<crate::share::Cipher>) -> Self {
        self.temporary = true;
        self.cipher = cipher;
        self
    }

    /// Hold a connection slot while the request is open.
    pub fn with_connection_limiter(mut self, limiter: Option<super::ConnectionLimiter>) -> Self {
        self.limiter = limiter;
        self
    }

    /// Also obey the speed limit shared by all downloads.
    pub fn with_global_rate_limiter(mut self, limiter: RateLimiter) -> Self {
        self.global_rate_limiter = limiter;
        self
    }

    /// Check that the file has not changed: send `If-Range` with this
    /// validator and compare `Content-Range` totals with `expected_total`.
    pub fn with_source_check(mut self, if_range: Option<String>, expected_total: Option<u64>) -> Self {
        self.if_range = if_range;
        self.expected_total = expected_total;
        self
    }
    
    /// Run the segment download
    pub async fn run(mut self) -> Result<SegmentResult, FDownlyError> {
        info!(
            "Starting segment {} for download {} (bytes {}-{})",
            self.segment.index, self.download_id, self.segment.start, self.segment.end
        );
        
        // Track if we discover the total size during download
        let mut discovered_size: Option<u64> = None;
        
        // Check if segment is already complete
        if self.segment.complete {
            info!("Segment {} already complete", self.segment.index);
            return Ok(SegmentResult {
                path: self.temp_file_path,
                discovered_size: None,
            });
        }
        
        // Open or create temp file
        let mut file = open_part(&self.temp_file_path).await?;
        
        // Check existing file size for resume
        // For unknown size segments, we always resume from whatever we have
        let existing_size = file.metadata().await?.len();
        // The part file is the truth for what this segment holds. A file
        // larger than the segment cannot be trusted (it came from a response
        // that ignored the range), so it starts over. The task sanitizes part
        // files and the shared counter before workers start, so the counter
        // already reflects this.
        if !self.segment.is_unknown_size() && existing_size > self.segment.size() {
            file.set_len(0).await?;
            self.segment.downloaded = 0;
        } else {
            self.segment.downloaded = existing_size;
        }
        file.seek(std::io::SeekFrom::Start(self.segment.downloaded)).await?;
        if self.segment.downloaded > 0 {
            info!("Resuming segment {} from byte {}", self.segment.index, self.segment.downloaded);
        }
        
        // Calculate actual byte range to download
        let start_byte = self.segment.start + self.segment.downloaded;
        let end_byte = self.segment.end;
        let unknown_size = end_byte == u64::MAX;
        
        // For unknown size, we don't know if we're done until the stream ends.
        // `end` is inclusive: at start == end one byte is still missing.
        if !unknown_size && start_byte > end_byte {
            // Already complete
            self.segment.complete = true;
            self.db
                .update_segment_progress(
                    self.download_id,
                    self.segment.index,
                    self.segment.downloaded,
                    true,
                )
                .await?;
            return Ok(SegmentResult {
                path: self.temp_file_path,
                discovered_size: None,
            });
        }
        
        // Build HTTP request
        // For unknown size (end = MAX), use open-ended range "bytes=N-"
        // For known size, use "bytes=N-M"
        let range_sent = !unknown_size || start_byte > 0;
        let mut request = if unknown_size {
            if start_byte == 0 {
                // No resume, just download from the beginning
                self.client.get(&self.url)
            } else {
                // Resume from start_byte with open-ended range
                self.client
                    .get(&self.url)
                    .header("Range", format!("bytes={}-", start_byte))
            }
        } else {
            // Known size, use specific range
            let range_header = format!("bytes={}-{}", start_byte, end_byte);
            debug!("Segment {} requesting range: {}", self.segment.index, range_header);
            self.client.get(&self.url).header("Range", range_header)
        };
        
        let if_range_sent = range_sent && self.if_range.is_some();
        if let (true, Some(validator)) = (range_sent, &self.if_range) {
            request = request.header(reqwest::header::IF_RANGE, validator);
        }

        // Apply credentials if available (HTTP Basic Auth)
        if let Some((ref username, ref password)) = self.credentials {
            request = request.basic_auth(username, Some(password));
        }
        
        if let Some(value) = &self.referrer { request = request.header(reqwest::header::REFERER, value); }
        // Apply browser cookies if available (session-based auth)
        if let Some(ref cookies) = self.cookies {
            request = request.header(reqwest::header::COOKIE, cookies);
        }
        
        // Wait for a connection slot; held until this worker returns.
        let _permit = match &self.limiter {
            Some(limiter) => Some(limiter.acquire_up_to(self.client.connections(&self.url), &self.url, &self.paused, &self.cancelled).await?),
            None => None,
        };
        let stop = stopped(self.paused.clone(), self.cancelled.clone());
        tokio::pin!(stop);
        let response = tokio::select! {
            response = request.send() => response?,
            reason = &mut stop => return Err(reason),
        };
        
        // Check response status
        let status = response.status();
        if self.temporary {
            if self.cipher.is_some() && status.as_u16() == crate::share::QUOTA_STATUS {
                let left = response.headers().get("x-mega-time-left").and_then(|v| v.to_str().ok());
                return Err(crate::share::quota_error(left.and_then(|v| v.trim().parse().ok())));
            }
            // A login does not help here. Some send a web page instead.
            let header = |name| response.headers().get(name).and_then(|v: &reqwest::header::HeaderValue| v.to_str().ok());
            let is_page = status.as_u16() == 200
                && header(reqwest::header::CONTENT_TYPE).is_some_and(|t| t.starts_with("text/html"))
                && header(reqwest::header::CONTENT_DISPOSITION).is_none();
            if is_page || matches!(status.as_u16(), 401 | 403 | 404 | 410) {
                return Err(FDownlyError::AddressExpired);
            }
        }
        if status.as_u16() == 401 || status.as_u16() == 403 {
            // Authentication required - extract domain for credential lookup
            let domain = url::Url::parse(&self.url)
                .ok()
                .and_then(|u| u.host_str().map(|h| h.to_string()))
                .unwrap_or_else(|| "unknown".to_string());
            
            return Err(FDownlyError::AuthenticationRequired {
                domain,
                url: self.url.clone(),
                status: status.as_u16(),
            });
        }
        let retry_after = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| crate::error::parse_retry_after(v, chrono::Utc::now()));
        let code = status.as_u16();
        if code == 429 || code == 408 || (status.is_server_error() && (retry_after.is_some() || code == 503)) {
            return Err(FDownlyError::RetryLater { status: code, retry_after });
        }
        if !status.is_success() && status.as_u16() != 206 {
            return Err(FDownlyError::ServerError {
                status: status.as_u16(),
                message: format!("Failed to download segment {}", self.segment.index),
            });
        }
        
        // A ranged request must come back as exactly that range (B6: servers
        // that advertise ranges but send the whole file filled every segment
        // with the full body, and resumes appended a second copy).
        let content_length = response
            .headers()
            .get(reqwest::header::CONTENT_LENGTH)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok());
        if range_sent {
            if status.as_u16() == 206 {
                let header = response
                    .headers()
                    .get(reqwest::header::CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("");
                match parse_content_range(header) {
                    Some((_, _, Some(total))) if self.expected_total.is_some_and(|t| t != total) => {
                        return Err(FDownlyError::SourceChanged(format!(
                            "size was {} bytes, now {total}",
                            self.expected_total.unwrap_or(0)
                        )));
                    }
                    Some((first, _, _)) if first == start_byte => {}
                    _ => {
                        return Err(FDownlyError::RangeIgnored(format!(
                            "asked for bytes {start_byte}-, got Content-Range {header:?}"
                        )))
                    }
                }
            } else {
                // 200 with the whole file is only usable when this segment is
                // the whole file and nothing was written yet.
                let whole_file = start_byte == 0
                    && self.segment.start == 0
                    && (unknown_size || content_length == Some(end_byte.saturating_add(1)));
                if !whole_file && if_range_sent {
                    // If-Range did not match: the server sends the new file.
                    return Err(FDownlyError::SourceChanged(format!(
                        "the server answered a resume with HTTP {}",
                        status.as_u16()
                    )));
                }
                if !whole_file {
                    return Err(FDownlyError::RangeIgnored(format!(
                        "asked for bytes {start_byte}-, got HTTP {}",
                        status.as_u16()
                    )));
                }
            }
        }

        // If we have unknown size, try to detect it from response headers
        if unknown_size {
            // Try Content-Range first (for 206 responses): "bytes 0-X/12345"
            if let Some(content_range) = response.headers().get(reqwest::header::CONTENT_RANGE) {
                if let Ok(range_str) = content_range.to_str() {
                    if let Some(total) = range_str.split('/').last() {
                        if total != "*" {
                            if let Ok(total_size) = total.parse::<u64>() {
                                info!("Got total size from Content-Range: {} bytes", total_size);
                                self.segment.end = total_size.saturating_sub(1);
                                discovered_size = Some(total_size);
                            }
                        }
                    }
                }
            }
            
            // Try Content-Length for 200 OK responses (full content)
            if self.segment.end == u64::MAX {
                if let Some(content_length) = response.headers().get(reqwest::header::CONTENT_LENGTH) {
                    if let Ok(len_str) = content_length.to_str() {
                        if let Ok(len) = len_str.parse::<u64>() {
                            // If resuming, add existing downloaded to get total
                            let total = if start_byte > 0 { start_byte + len } else { len };
                            info!("Got total size from Content-Length: {} bytes", total);
                            self.segment.end = total.saturating_sub(1);
                            discovered_size = Some(total);
                        }
                    }
                }
            }
        }
        
        // Stream and write chunks
        let mut stream = response.bytes_stream();
        let mut last_db_update = tokio::time::Instant::now();
        let mut last_event_emit = tokio::time::Instant::now();
        
        loop {
            // Pause or cancel: save progress and close the connection. The
            // flush matters: a resume reads the length of this file at once.
            let next = tokio::select! {
                biased;
                reason = &mut stop => {
                    info!("Segment {} stopped: {}", self.segment.index, reason);
                    file.flush().await?;
                    self.save_progress().await?;
                    return Err(reason);
                }
                next = stream.next() => next,
            };
            let Some(chunk_result) = next else { break };
            let chunk = chunk_result?;
            // Never write past the end of a known-size segment, whatever the
            // server sends.
            let take = if self.segment.end == u64::MAX {
                chunk.len()
            } else {
                let remaining = self.segment.size().saturating_sub(self.segment.downloaded);
                (chunk.len() as u64).min(remaining) as usize
            };
            let mut chunk = chunk.slice(..take);
            let chunk_len = chunk.len() as u64;
            if let Some(cipher) = &self.cipher {
                let mut data = chunk.to_vec();
                cipher.apply(self.segment.start + self.segment.downloaded, &mut data);
                chunk = data.into();
            }
            
            // Apply rate limiting
            let paid = async {
                self.rate_limiter.acquire(chunk_len).await;
                self.global_rate_limiter.acquire(chunk_len).await;
            };
            tokio::select! {
                _ = paid => {}
                reason = &mut stop => {
                    file.flush().await?;
                    self.save_progress().await?;
                    return Err(reason);
                }
            }
            
            // Write to temp file
            file.write_all(&chunk).await?;
            
            // Update progress atomically
            self.segment.downloaded += chunk_len;
            self.downloaded_bytes.fetch_add(chunk_len, Ordering::AcqRel);
            if let Some(counter) = &self.source_bytes {
                counter.fetch_add(chunk_len, Ordering::Relaxed);
            }
            
            // Emit segment progress event every 300ms (throttled, not per-chunk)
            if last_event_emit.elapsed().as_millis() >= 300 {
                let _ = self.event_tx.send(CoreEvent::SegmentProgress {
                    download_id: self.download_id,
                    segment_index: self.segment.index,
                    downloaded: self.segment.downloaded,
                });
                last_event_emit = tokio::time::Instant::now();
            }
            
            // Periodically save to database (every 2 seconds)
            if last_db_update.elapsed().as_secs() >= 2 {
                self.save_progress().await?;
                last_db_update = tokio::time::Instant::now();
            }

            if self.segment.end != u64::MAX && self.segment.downloaded >= self.segment.size() {
                break; // got the whole range; ignore anything extra
            }
        }
        
        // Flush and sync to disk
        file.flush().await?;
        file.sync_all().await?;

        // The stream ended: make sure it ended because the range was complete.
        let expected = if self.segment.end != u64::MAX {
            Some(self.segment.size())
        } else {
            discovered_size
        };
        if let Some(expected) = expected {
            if self.segment.downloaded < expected {
                self.save_progress().await?;
                return Err(FDownlyError::Incomplete { received: self.segment.downloaded, expected });
            }
        }
        
        // Mark segment as complete
        self.segment.complete = true;
        self.save_progress().await?;
        
        info!(
            "Segment {} complete ({} bytes)",
            self.segment.index, self.segment.downloaded
        );
        
        Ok(SegmentResult {
            path: self.temp_file_path,
            discovered_size,
        })
    }
    
    /// Save progress to database
    async fn save_progress(&self) -> Result<(), FDownlyError> {
        self.db
            .update_segment_progress(
                self.download_id,
                self.segment.index,
                self.segment.downloaded,
                self.segment.complete,
            )
            .await?;
        
        Ok(())
    }
}

/// Open a part file, or create it. The folder is shared, and another download
/// that finishes removes it when it is empty, which it can be until this one
/// has its first file in there.
async fn open_part(path: &std::path::Path) -> std::io::Result<tokio::fs::File> {
    let mut attempt = 0;
    loop {
        match OpenOptions::new().create(true).write(true).read(true).open(path).await {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && attempt < 5 => {
                attempt += 1;
                if let Some(dir) = path.parent() {
                    tokio::fs::create_dir_all(dir).await?;
                }
            }
            result => return result,
        }
    }
}

/// Resolves to `Paused` or `Cancelled` once that flag is set, so that a pause
/// also ends a wait for a server that sends nothing.
pub(crate) async fn stopped(paused: Arc<AtomicBool>, cancelled: Arc<AtomicBool>) -> FDownlyError {
    loop {
        if cancelled.load(Ordering::Acquire) {
            return FDownlyError::Cancelled;
        }
        if paused.load(Ordering::Acquire) {
            return FDownlyError::Paused;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
}

/// `bytes first-last/total` → (first, last, total). `total` is `None` for `*`.
pub(crate) fn parse_content_range(header: &str) -> Option<(u64, u64, Option<u64>)> {
    let spec = header.trim().strip_prefix("bytes")?.trim_start();
    let (range, total) = spec.split_once('/')?;
    let (first, last) = range.split_once('-')?;
    let total = match total.trim() {
        "*" => None,
        t => Some(t.parse().ok()?),
    };
    Some((first.trim().parse().ok()?, last.trim().parse().ok()?, total))
}

#[cfg(test)]
mod tests {
    use super::parse_content_range;

    #[test]
    fn content_range() {
        assert_eq!(parse_content_range("bytes 0-99/1000"), Some((0, 99, Some(1000))));
        assert_eq!(parse_content_range("bytes 5-9/*"), Some((5, 9, None)));
        assert_eq!(parse_content_range("bytes */1000"), None);
        assert_eq!(parse_content_range(""), None);
    }
}
