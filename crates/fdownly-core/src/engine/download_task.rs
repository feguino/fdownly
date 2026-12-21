//! Download task - coordinates multiple segment workers
//!
//! This is the main orchestrator for a single download.
//! It spawns segment workers, monitors their progress, and merges temp files on completion.

use crate::engine::{DownloadDatabase, RateLimiter, SegmentWorker};
use crate::error::FDownlyError;
use crate::share::ShareLink;
use fdownly_types::{CoreEvent, Download, DownloadStatus, Segment, TempStorageSettings};
use super::SiteClient;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tokio::fs::{File, OpenOptions};
use tokio::io::{AsyncSeekExt, AsyncWriteExt, BufReader};
use tokio::sync::broadcast;
use tokio::task::JoinSet;
use tracing::{error, info, warn};

#[path = "mirror_pool.rs"]
mod mirror_pool;

/// The file a download's parts are joined in before it gets its real name.
pub(crate) fn merge_path(destination: &Path, id: uuid::Uuid) -> PathBuf {
    destination.join(format!(".fdownly-merge-{id}"))
}

/// Resolve the scratch directory for a download's partial segment files,
/// honoring the user's temp-storage policy.
///
/// This is the **single source of truth** for "where do in-progress parts
/// live" — both the active task and the delete/cleanup path go through here, so
/// changing the policy changes behavior everywhere at once. See
/// [`TempStorageSettings`] for the trade-offs behind each mode.
///
/// - `destination` is the download's target folder.
/// - `app_data_dir` is FDownly's per-user data directory (always on the system
///   disk).
/// - `size` is the total download size when known; the `auto` policy uses it to
///   decide whether the system disk can safely hold the scratch data.
///
/// Segment files inside the returned directory are namespaced by download id, so
/// a directory shared across downloads (appdata/custom) is safe for concurrent
/// use.
pub(crate) fn resolve_segment_cache_dir(
    policy: &TempStorageSettings,
    destination: &Path,
    app_data_dir: &Path,
    size: Option<u64>,
) -> PathBuf {
    let appdata_scratch = || app_data_dir.join("temp");
    let destination_scratch = || destination.join(".dlman-cache");

    match policy.mode.as_str() {
        // Keep partial data next to the final file, on the destination
        // filesystem. Best for huge files / external drives — it never fills the
        // system disk and keeps the merge on one volume. (Issue #7)
        "destination" => destination_scratch(),
        // Fast, fixed scratch on the system disk (the pre-1.11 behavior). Best
        // when the destination is a slow drive, e.g. an external HDD. (Issue #10)
        "appdata" => appdata_scratch(),
        // A user-picked folder (e.g. a fast SSD). Falls back to appdata if unset.
        "custom" => match &policy.custom_path {
            Some(p) if !p.as_os_str().is_empty() => p.clone(),
            _ => appdata_scratch(),
        },
        // "auto" (default): prefer the fast system-disk scratch, but fall back to
        // the destination when the system disk can't safely hold the download.
        // This fixes the slow-HDD regression (#10) for typical downloads without
        // reintroducing the system-disk-full failure on huge ones (#7).
        _ => {
            if appdata_has_room_for(app_data_dir, size) {
                appdata_scratch()
            } else {
                destination_scratch()
            }
        }
    }
}

/// Every directory a download's scratch files could plausibly live in under the
/// current policy. Used by the delete path to remove orphaned parts even if the
/// policy (or available free space, for `auto`) changed since the download
/// started. Order/dedup is best-effort; callers treat each as best-effort.
pub(crate) fn candidate_cache_dirs(
    policy: &TempStorageSettings,
    destination: &Path,
    app_data_dir: &Path,
) -> Vec<PathBuf> {
    let mut dirs = vec![
        destination.join(".dlman-cache"),
        app_data_dir.join("temp"),
    ];
    if let Some(p) = &policy.custom_path {
        if !p.as_os_str().is_empty() {
            dirs.push(p.clone());
        }
    }
    dirs.dedup();
    dirs
}

/// Whether the app-data (system disk) volume can comfortably hold `size` bytes
/// of scratch data. Unknown size is treated as "fits" (typical small/medium
/// files); if free space can't be determined we also err toward the system
/// disk, matching the long-standing pre-1.11 default. The `auto` destination
/// fallback exists for the genuinely-too-big case.
fn appdata_has_room_for(app_data_dir: &Path, size: Option<u64>) -> bool {
    let Some(size) = size else {
        return true;
    };
    // Keep ~1 GiB of headroom so a download never wedges the system disk.
    const HEADROOM: u64 = 1024 * 1024 * 1024;
    match fs2::available_space(app_data_dir) {
        Ok(available) => available >= size.saturating_add(HEADROOM),
        Err(_) => true,
    }
}

/// Handle to a running progress reporter.
struct ProgressReporter {
    stop: Arc<AtomicBool>,
    handle: tokio::task::JoinHandle<()>,
}

impl ProgressReporter {
    async fn stop(self) {
        self.stop.store(true, Ordering::Release);
        let _ = self.handle.await;
    }
}

/// A download task that manages multiple segment workers
pub struct DownloadTask {
    pub download: Download,
    temp_dir: PathBuf,
    client: SiteClient,
    rate_limiter: RateLimiter,
    db: DownloadDatabase,
    event_tx: broadcast::Sender<CoreEvent>,
    paused: Arc<AtomicBool>,
    cancelled: Arc<AtomicBool>,
    total_downloaded: Arc<AtomicU64>,
    /// Number of segments to use for multi-segment downloads
    segment_count: u32,
    /// Maximum number of retries for failed segments
    max_retries: u32,
    /// Delay between retries in seconds
    retry_delay_secs: u32,
    /// Optional credentials for authenticated downloads
    credentials: Option<(String, String)>,
    /// `If-Range` validator for the file (strong ETag, else Last-Modified),
    /// recorded when the download was first probed.
    if_range: Option<String>,
    /// Connection caps shared by all downloads (DL-008).
    connection_limiter: Option<super::ConnectionLimiter>,
    /// Speed limit shared by all downloads.
    global_rate_limiter: RateLimiter,
    /// Mirrors of this download (docs/multi-mirror.md).
    mirror_set: fdownly_types::MirrorSet,
    /// Unverified download that failed over: the mirror URL now in use.
    active_url: Option<String>,
    /// The download is a link to a file-sharing site.
    share: Option<ShareSource>,
    /// For tests: the server that plays the site.
    share_base: Option<String>,
}

struct ShareSource {
    link: ShareLink,
    /// Where the file is, for a while. Asked for on every start.
    url: Option<String>,
    sha256: Option<String>,
}

impl DownloadTask {
    /// Create a new download task.
    ///
    /// `temp_dir` is the resolved scratch directory for this download's partial
    /// segment files (see [`resolve_segment_cache_dir`]). The caller owns the
    /// policy decision so the task itself stays agnostic about *where* scratch
    /// lives.
    pub fn new(
        download: Download,
        temp_dir: PathBuf,
        client: impl Into<SiteClient>,
        rate_limiter: RateLimiter,
        db: DownloadDatabase,
        event_tx: broadcast::Sender<CoreEvent>,
        paused: Arc<AtomicBool>,
        cancelled: Arc<AtomicBool>,
        segment_count: u32,
        max_retries: u32,
        retry_delay_secs: u32,
    ) -> Self {
        Self::new_with_credentials(
            download, temp_dir, client, rate_limiter, db, event_tx,
            paused, cancelled, segment_count, max_retries, retry_delay_secs, None,
        )
    }

    /// Create a new download task with credentials. See [`Self::new`] for the
    /// meaning of `temp_dir`.
    pub fn new_with_credentials(
        download: Download,
        temp_dir: PathBuf,
        client: impl Into<SiteClient>,
        rate_limiter: RateLimiter,
        db: DownloadDatabase,
        event_tx: broadcast::Sender<CoreEvent>,
        paused: Arc<AtomicBool>,
        cancelled: Arc<AtomicBool>,
        segment_count: u32,
        max_retries: u32,
        retry_delay_secs: u32,
        credentials: Option<(String, String)>,
    ) -> Self {
        // Calculate total downloaded from segments if available, otherwise use download.downloaded
        let total_from_segments: u64 = download.segments.iter().map(|s| s.downloaded).sum();
        let initial_downloaded = if total_from_segments > 0 {
            total_from_segments
        } else {
            download.downloaded
        };
        let total_downloaded = Arc::new(AtomicU64::new(initial_downloaded));
        
        Self {
            download,
            temp_dir,
            client: client.into(),
            rate_limiter,
            db,
            event_tx,
            paused,
            cancelled,
            total_downloaded,
            segment_count,
            max_retries,
            retry_delay_secs,
            credentials,
            if_range: None,
            connection_limiter: None,
            global_rate_limiter: RateLimiter::unlimited(),
            mirror_set: Default::default(),
            active_url: None,
            share: None,
            share_base: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_share_base(mut self, base: Option<String>) -> Self {
        self.share_base = base;
        self
    }

    /// Count this download's connections against shared caps.
    pub fn with_connection_limiter(mut self, limiter: super::ConnectionLimiter) -> Self {
        self.connection_limiter = Some(limiter);
        self
    }

    /// Also obey the speed limit shared by all downloads.
    pub fn with_global_rate_limiter(mut self, limiter: RateLimiter) -> Self {
        self.global_rate_limiter = limiter;
        self
    }
    
    /// Get the effective URL for downloading segments
    /// Uses final_url (after redirects) if available, otherwise the original url
    fn effective_url(&self) -> &str {
        self.active_url
            .as_deref()
            .or(self.share.as_ref().and_then(|s| s.url.as_deref()))
            .or(self.download.final_url.as_deref())
            .unwrap_or(&self.download.url)
    }

    /// Browser cookies belong to the site they were read for. After a
    /// redirect to another host they are not sent (reqwest drops them on
    /// such redirects too; this covers requests made to `final_url` directly).
    fn cookies_for(&self, target: &str) -> Option<String> {
        let cookies = self.download.cookies.as_ref()?;
        same_origin(&self.download.url, target).then(|| cookies.clone())
    }
    
    /// Get the paused flag for external control
    pub fn paused(&self) -> Arc<AtomicBool> {
        self.paused.clone()
    }
    
    /// Get the cancelled flag for external control
    pub fn cancelled(&self) -> Arc<AtomicBool> {
        self.cancelled.clone()
    }
    
    /// Run the download task. Every way it can end is recorded and announced,
    /// so a download is never left `Downloading` with nothing running.
    pub async fn run(mut self) -> Result<(), FDownlyError> {
        match self.run_inner().await {
            Err(e) if self.download.status != DownloadStatus::Failed => {
                // Paused or cancelled meanwhile: that status is already set.
                if self.paused.load(Ordering::Acquire) || self.cancelled.load(Ordering::Acquire) {
                    return Ok(());
                }
                self.fail(e).await
            }
            result => result,
        }
    }

    async fn run_inner(&mut self) -> Result<(), FDownlyError> {
        info!("Starting download task for {}: {} with segment_count={}", 
              self.download.id, self.download.filename, self.segment_count);
        
        // Check for early pause/cancel
        if self.cancelled.load(Ordering::Acquire) {
            self.download.status = DownloadStatus::Cancelled;
            self.db.update_download_status(self.download.id, DownloadStatus::Cancelled, None).await?;
            self.emit_status_change(DownloadStatus::Cancelled, None).await;
            return Ok(());
        }
        if self.paused.load(Ordering::Acquire) {
            self.download.status = DownloadStatus::Paused;
            self.db.update_download_status(self.download.id, DownloadStatus::Paused, None).await?;
            self.emit_status_change(DownloadStatus::Paused, None).await;
            return Ok(());
        }
        
        // Already saved and announced by the manager. Doing it here could undo
        // a pause that came after the check above.
        self.download.status = DownloadStatus::Downloading;

        // Ensure the scratch directory exists before any segment worker writes
        // to it. Its location is chosen by the user's temp-storage policy (see
        // resolve_segment_cache_dir) and threaded in as self.temp_dir.
        if let Err(e) = tokio::fs::create_dir_all(&self.temp_dir).await {
            error!("Failed to create scratch directory {:?}: {}", self.temp_dir, e);
            return Err(FDownlyError::Io(e));
        }

        // Emit initial progress so UI shows current state immediately
        let initial_downloaded = self.total_downloaded.load(Ordering::Acquire);
        let _ = self.event_tx.send(CoreEvent::DownloadProgress {
            id: self.download.id,
            downloaded: initial_downloaded,
            total: self.download.size,
            speed: 0,
            eta: None,
        });
        
        self.load_mirrors().await?;
        if let Some(link) = ShareLink::parse(&self.download.url) {
            self.share = Some(ShareSource { link: link?, url: None, sha256: None });
        }
        // The primary URL may be down while a mirror works.
        let mut start_error: Option<FDownlyError> = None;

        // If no segments, probe URL and initialize them
        if self.download.segments.is_empty() {
            info!("No segments found, initializing...");
            let has_fallback = self.mirror_set.mirrors.iter().any(|m| m.enabled && m.validation.usable());
            let stop = super::segment_worker::stopped(self.paused.clone(), self.cancelled.clone());
            let probed = tokio::select! {
                probed = self.probe_url() => probed,
                reason = stop => Err(reason),
            };
            let supports_range = match probed {
                Ok(v) => v,
                Err(e) if has_fallback && !matches!(e, FDownlyError::Paused | FDownlyError::Cancelled) => {
                    warn!("{}: primary URL failed ({e}); trying mirrors", self.download.filename);
                    start_error = Some(e);
                    false
                }
                Err(e) => return Err(e),
            };
            
            // Check for pause/cancel after probe (which might have taken time)
            if self.cancelled.load(Ordering::Acquire) {
                self.download.status = DownloadStatus::Cancelled;
                self.db.update_download_status(self.download.id, DownloadStatus::Cancelled, None).await?;
                self.emit_status_change(DownloadStatus::Cancelled, None).await;
                return Ok(());
            }
            if self.paused.load(Ordering::Acquire) {
                self.download.status = DownloadStatus::Paused;
                self.db.update_download_status(self.download.id, DownloadStatus::Paused, None).await?;
                self.emit_status_change(DownloadStatus::Paused, None).await;
                return Ok(());
            }
            
            if start_error.is_none() {
                self.plan_segments(supports_range).await?;
            }
        } else {
            let (etag, last_modified) = self.db.load_validators(self.download.id).await?;
            self.if_range = pick_validator(etag.as_deref(), last_modified.as_deref());
        }
        
        // Check if all segments are already complete (resuming a finished-but-not-merged download)
        if !self.mirror_set.mirrors.is_empty() {
            self.test_mirrors().await;
        }
        let mut all_complete =
            !self.download.segments.is_empty() && self.download.segments.iter().all(|s| s.complete);
        if all_complete && self.merge_state().await.is_none() {
            // Parts were lost: keep the good ones and download the rest again.
            warn!("{}: parts are missing on disk; downloading them again", self.download.filename);
            let _ = tokio::fs::remove_file(self.merge_path()).await;
            self.sync_parts().await?;
            all_complete = false;
        }
        
        if all_complete {
            info!("All segments already complete, skipping to merge");
        } else {
            // A resumed download from such a site needs a new address.
            if self.active_url.is_none() && self.share.as_ref().is_some_and(|s| s.url.is_none()) && start_error.is_none() {
                start_error = self.fetch_share().await.err();
            }
            // Spawn segment workers for incomplete segments
            let pooled = start_error.is_none() && self.use_pool();
            let mut result = match start_error.take() {
                Some(e) => Err(e),
                None if pooled => self.download_pooled().await,
                None => self.download_parts().await,
            };
            // The address can expire during a long download: continue with a
            // new one, unless new ones do not work either.
            let mut useless = 0;
            while !pooled && useless < 3 && matches!(result, Err(FDownlyError::AddressExpired)) {
                info!("{}: the address expired; asking for a new one", self.download.filename);
                let before = self.total_downloaded.load(Ordering::Acquire);
                result = match self.fetch_share().await {
                    Ok(_) => self.download_parts().await,
                    Err(e) => Err(e),
                };
                let progress = self.total_downloaded.load(Ordering::Acquire) > before;
                useless = if progress { 0 } else { useless + 1 };
            }
            if let Err(FDownlyError::SourceChanged(ref why)) = result {
                warn!("{}: {}; starting over", self.download.filename, why);
                self.restart_changed_source().await?;
                result = self.download_parts().await;
            }
            if let Err(FDownlyError::RangeIgnored(ref why)) = result {
                // B6: the server does not really serve ranges. Start over on
                // one connection instead of stitching mismatched parts.
                warn!("{}: {}; restarting on one connection", self.download.filename, why);
                self.fallback_to_single_connection().await?;
                result = self.download_parts().await;
            }
            // Unverified (or not pooled): restart the whole file on a mirror.
            if let Err(e) = result {
                result = if !pooled && !self.mirror_set.mirrors.is_empty() {
                    self.failover_restart(e).await
                } else {
                    Err(e)
                };
            }
            
            // Handle download result (pause/cancel)
            if let Err(e) = result {
                if matches!(e, FDownlyError::Paused) {
                    info!("Download paused: {}", self.download.filename);
                    // Status already updated by pause command
                    return Ok(());
                } else if matches!(e, FDownlyError::Cancelled) {
                    info!("Download cancelled: {}", self.download.filename);
                    self.download.status = DownloadStatus::Cancelled;
                    self.db.update_download_status(self.download.id, DownloadStatus::Cancelled, None).await?;
                    self.emit_status_change(DownloadStatus::Cancelled, None).await;
                    return Ok(());
                } else {
                    return self.fail(e).await;
                }
            }
        }
        
        // The name or folder may have been changed while it ran.
        if let Some(saved) = self.db.load_download(self.download.id).await? {
            self.download.filename = saved.filename;
            self.download.destination = saved.destination;
        }

        // All segments complete. Check the parts add up before merging, so a
        // wrong total never becomes a "completed" file (B6).
        let (merged, merged_bytes) = self.merge_state().await.unwrap_or((0, 0));
        let received = merged_bytes + self.part_sizes().await[merged..].iter().sum::<u64>();
        if let Some(expected) = self.download.size {
            if received != expected {
                let e = FDownlyError::SizeMismatch { received, expected };
                return self.fail(e).await;
            }
        }

        info!("All segments complete, merging...");
        let segment_sizes = self.merge_segments(merged, merged_bytes).await?;
        
        // Update segments with actual file sizes and calculate total downloaded
        let mut total_downloaded: u64 = 0;
        for (i, segment) in self.download.segments.iter_mut().enumerate() {
            segment.complete = true;
            if let Some(&actual_size) = segment_sizes.get(i) {
                segment.downloaded = actual_size;
                if segment.is_unknown_size() && actual_size > 0 {
                    segment.end = segment.start.saturating_add(actual_size).saturating_sub(1);
                }
            }
            total_downloaded = total_downloaded.saturating_add(segment.downloaded);
        }
        
        // Joined or converted: the file on disk is not the bytes received.
        if self.download.social_audio.is_some() || self.download.audio_convert.is_some() {
            total_downloaded = tokio::fs::metadata(self.download.destination.join(&self.download.filename)).await?.len();
            self.download.size = Some(total_downloaded);
        }
        // Size was unknown: what arrived is the size.
        if self.download.size.is_none() {
            self.download.size = Some(total_downloaded);
            info!("Final download size determined: {} bytes", total_downloaded);
        }
        
        // Update status to completed
        self.download.status = DownloadStatus::Completed;
        // What is on disk, never max(expected, received).
        self.download.downloaded = total_downloaded;
        let _ = self.event_tx.send(CoreEvent::DownloadProgress {
            id: self.download.id,
            downloaded: total_downloaded,
            total: self.download.size,
            speed: 0,
            eta: Some(0),
        });
        
        // Save the updated download with correct size info
        self.db.save_transfer(&self.download).await?;
        self.db.update_download_status(self.download.id, DownloadStatus::Completed, None).await?;
        // The final update goes out before the status change: listeners on
        // Completed (checksum check) publish newer copies of the download, and
        // this one must not arrive after them. It is read fresh, as the user
        // may have changed something while the download ran.
        if let Ok(Some(saved)) = self.db.load_download(self.download.id).await {
            self.download = saved;
        }
        let _ = self.event_tx.send(CoreEvent::DownloadUpdated {
            download: self.download.clone(),
        });
        self.emit_status_change(DownloadStatus::Completed, None).await;
        
        info!("Download completed: {}", self.download.filename);
        Ok(())
    }
    
    /// Ask the file-sharing site for the file's size and a new address, unless
    /// paused meanwhile. Returns whether it accepts byte ranges.
    async fn fetch_share(&mut self) -> Result<bool, FDownlyError> {
        let Some(source) = &mut self.share else { return Ok(false) };
        let stop = super::segment_worker::stopped(self.paused.clone(), self.cancelled.clone());
        let client = self.client.plain(&self.download.url);
        let file = tokio::select! {
            file = source.link.fetch(&client, self.share_base.as_deref()) => file?,
            reason = stop => return Err(reason),
        };
        source.url = Some(file.url);
        source.sha256 = file.sha256;
        if file.size.is_some() {
            self.download.size = file.size;
        }
        Ok(file.resumable)
    }

    /// Split the file into segments after a probe, save and announce them.
    async fn plan_segments(&mut self, supports_range: bool) -> Result<(), FDownlyError> {
        if supports_range && self.download.size.unwrap_or(0) > 1024 * 1024 && self.segment_count > 1 {
            // Multi-segment download
            let num_segments = self.segment_count as usize;
            self.download.segments = self.calculate_segments(num_segments);
            info!("Initialized {} segments", num_segments);
        } else {
            // Single segment download (no range support, small file, or segment_count=1)
            let size = self.download.size.unwrap_or(u64::MAX);
            self.download.segments = vec![Segment {
                index: 0,
                start: 0,
                end: if size == u64::MAX || size == 0 { u64::MAX } else { size - 1 },
                downloaded: 0,
                complete: false,
            }];
            info!("Initialized single segment (no range support or small file)");
        }
        self.db.save_transfer(&self.download).await?;
        // Emit update event so UI gets size and final URL
        let _ = self.event_tx.send(CoreEvent::DownloadUpdated { download: self.download.clone() });
        Ok(())
    }

    /// The file changed on the server (or a resume came back whole): parts
    /// from the old file cannot be combined with the new one, so drop them,
    /// probe again and start over. If the validator did not change, the
    /// server simply does not honor `If-Range` ranges: use one connection.
    async fn restart_changed_source(&mut self) -> Result<(), FDownlyError> {
        let old_validator = self.if_range.take();
        for segment in &self.download.segments {
            let _ = tokio::fs::remove_file(self.part_path(segment)).await;
        }
        self.download.segments.clear();
        self.download.size = None;
        self.download.final_url = None;
        self.download.downloaded = 0;
        self.total_downloaded.store(0, Ordering::Release);
        let supports_range = self.probe_url().await?;
        if old_validator.is_some() && self.if_range == old_validator {
            self.fallback_to_single_connection().await
        } else {
            self.plan_segments(supports_range).await
        }
    }

    fn part_path(&self, segment: &Segment) -> PathBuf {
        self.temp_dir.join(format!("{}_segment_{}.part", self.download.id, segment.index))
    }

    /// Sizes of the part files, in segment order (0 for a missing file).
    async fn part_sizes(&self) -> Vec<u64> {
        let mut sizes = Vec::with_capacity(self.download.segments.len());
        for segment in &self.download.segments {
            let len = tokio::fs::metadata(self.part_path(segment)).await.map(|m| m.len()).unwrap_or(0);
            sizes.push(len);
        }
        sizes
    }

    /// Make segment state and the progress counter match the part files on
    /// disk: the files are what will be merged, so they are the truth. A part
    /// longer than its segment came from a response that ignored the range
    /// and is discarded. Called before every round of workers, so retries and
    /// resumes never count a byte twice.
    async fn sync_parts(&mut self) -> Result<(), FDownlyError> {
        let mut committed = 0u64;
        for i in 0..self.download.segments.len() {
            let path = self.part_path(&self.download.segments[i]);
            let segment = &mut self.download.segments[i];
            let mut len = tokio::fs::metadata(&path).await.map(|m| m.len()).unwrap_or(0);
            if !segment.is_unknown_size() && len > segment.size() {
                warn!("Segment {} part is larger than the segment; discarding it", segment.index);
                tokio::fs::OpenOptions::new().write(true).open(&path).await?.set_len(0).await?;
                len = 0;
            }
            segment.downloaded = len;
            segment.complete = !segment.is_unknown_size() && len == segment.size();
            committed += len;
        }
        self.total_downloaded.store(committed, Ordering::Release);
        Ok(())
    }

    /// Run workers for the incomplete segments.
    async fn download_parts(&mut self) -> Result<(), FDownlyError> {
        self.sync_parts().await?;
        if self.download.segments.len() == 1 {
            self.download_single_segment().await
        } else {
            self.download_multi_segment().await
        }
    }

    /// Drop all parts and continue as one connection from byte 0.
    async fn fallback_to_single_connection(&mut self) -> Result<(), FDownlyError> {
        for segment in &self.download.segments {
            let _ = tokio::fs::remove_file(self.part_path(segment)).await;
        }
        let end = match self.download.size {
            Some(size) if size > 0 => size - 1,
            _ => u64::MAX,
        };
        self.download.segments = vec![Segment::new(0, 0, end)];
        self.total_downloaded.store(0, Ordering::Release);
        self.db.save_transfer(&self.download).await?;
        let _ = self.event_tx.send(CoreEvent::DownloadUpdated { download: self.download.clone() });
        Ok(())
    }

    /// Record a failure (status, error text, events) and return it.
    async fn fail(&mut self, e: FDownlyError) -> Result<(), FDownlyError> {
        error!("Download failed: {} - {}", self.download.filename, e);
        if let FDownlyError::AuthenticationRequired { ref domain, ref url, status } = e {
            info!("Download requires authentication for domain: {}", domain);
            let _ = self.event_tx.send(CoreEvent::CredentialRequired {
                download_id: self.download.id,
                domain: domain.clone(),
                url: url.clone(),
                status_code: status,
            });
        }
        let message = e.to_string();
        self.download.status = DownloadStatus::Failed;
        self.download.error = Some(message.clone());
        self.db.update_download_status(self.download.id, DownloadStatus::Failed, Some(message.clone())).await?;
        self.emit_status_change(DownloadStatus::Failed, Some(message)).await;
        Err(e)
    }

    fn worker_for(&self, segment: Segment, url: &str) -> SegmentWorker {
        let mut worker = SegmentWorker::new_with_credentials(
            self.download.id,
            segment,
            url.to_string(),
            self.temp_dir.clone(),
            self.client.clone(),
            self.rate_limiter.clone(),
            self.db.clone(),
            self.event_tx.clone(),
            self.paused.clone(),
            self.cancelled.clone(),
            self.total_downloaded.clone(),
            self.credentials_for(url),
            self.cookies_for(url),
        )
        .with_source_check(self.if_range.clone(), self.download.size)
        .with_connection_limiter(self.connection_limiter.clone())
        .with_global_rate_limiter(self.global_rate_limiter.clone());
        worker.referrer = self.download.referrer.clone();
        match &self.share {
            // Not for mirrors.
            Some(s) if s.url.as_deref() == Some(url) => worker.with_temporary_address(s.link.cipher()),
            _ => worker,
        }
    }

    /// Errors worth another attempt: the network, a short body, 5xx.
    fn should_retry(e: &FDownlyError) -> bool {
        e.is_retryable() && !matches!(e, FDownlyError::AuthenticationRequired { .. })
    }

    /// How long to wait before attempt `attempt + 1` (attempt counts from 1).
    /// The server's `Retry-After` wins; otherwise exponential backoff from the
    /// configured delay (×2 each attempt, at most 5 minutes) with ±20% jitter so
    /// parallel segments and downloads do not retry in lockstep.
    fn retry_delay(&self, attempt: u32, e: &FDownlyError) -> std::time::Duration {
        backoff_delay(self.retry_delay_secs as u64, attempt, e, jitter_fraction())
    }

    /// Sleep before a retry, waking early for pause or cancel.
    async fn wait_before_retry(&self, delay: std::time::Duration) -> Result<(), FDownlyError> {
        let deadline = tokio::time::Instant::now() + delay;
        loop {
            if self.cancelled.load(Ordering::Acquire) {
                return Err(FDownlyError::Cancelled);
            }
            if self.paused.load(Ordering::Acquire) {
                return Err(FDownlyError::Paused);
            }
            let now = tokio::time::Instant::now();
            if now >= deadline {
                return Ok(());
            }
            tokio::time::sleep((deadline - now).min(std::time::Duration::from_millis(200))).await;
        }
    }

    /// Download with a single segment, retrying network failures.
    async fn download_single_segment(&mut self) -> Result<(), FDownlyError> {
        if self.download.segments[0].complete {
            return Ok(());
        }
        let url = self.effective_url().to_string();
        let reporter = self.spawn_progress_reporter();
        let mut attempt = 0u32;
        let result = loop {
            let worker = self.worker_for(self.download.segments[0].clone(), &url);
            match worker.run().await {
                Ok(done) => break Ok(done),
                Err(e) if Self::should_retry(&e) && attempt < self.max_retries => {
                    attempt += 1;
                    let delay = self.retry_delay(attempt, &e);
                    warn!("Download {} failed (attempt {}/{}): {}. Retrying in {:?}.", self.download.id, attempt, self.max_retries, e, delay);
                    if let Err(stop) = self.wait_before_retry(delay).await {
                        break Err(stop);
                    }
                    if let Err(e) = self.sync_parts().await {
                        break Err(e);
                    }
                }
                Err(e) => break Err(e),
            }
        };
        reporter.stop().await;

        let segment_result = result?;
        if let Some(size) = segment_result.discovered_size {
            self.download.size = Some(size);
            if self.download.segments[0].end == u64::MAX {
                self.download.segments[0].end = size.saturating_sub(1);
            }
            self.db.save_transfer(&self.download).await?;
            let _ = self.event_tx.send(CoreEvent::DownloadUpdated { download: self.download.clone() });
            info!("Updated download size to {} bytes (discovered during download)", size);
        }
        Ok(())
    }

    /// Download with multiple parallel segments
    async fn download_multi_segment(&mut self) -> Result<(), FDownlyError> {
        let mut retry_counts: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
        let reporter = self.spawn_progress_reporter();
        let url = self.effective_url().to_string();

        let result = loop {
            let pending: Vec<Segment> = self.download.segments.iter().filter(|s| !s.complete).cloned().collect();
            if pending.is_empty() {
                break Ok(());
            }

            let mut join_set = JoinSet::new();
            for segment in pending {
                let worker = self.worker_for(segment.clone(), &url);
                let index = segment.index;
                join_set.spawn(async move { (index, worker.run().await) });
            }

            let mut retry: Option<std::time::Duration> = None;
            let mut outcome: Option<FDownlyError> = None;
            while let Some(joined) = join_set.join_next().await {
                match joined {
                    Ok((_, Ok(_))) => {}
                    Ok((_, Err(FDownlyError::Paused))) => {
                        self.paused.store(true, Ordering::Release);
                        outcome.get_or_insert(FDownlyError::Paused);
                    }
                    Ok((_, Err(FDownlyError::Cancelled))) => {
                        outcome = Some(FDownlyError::Cancelled);
                    }
                    Ok((_, Err(e @ FDownlyError::AddressExpired))) => {
                        // Connections that are open keep working.
                        outcome.get_or_insert(e);
                    }
                    Ok((_, Err(e @ FDownlyError::RangeIgnored(_)))) => {
                        // Every part is suspect: stop the others and fall back.
                        join_set.abort_all();
                        outcome = Some(e);
                    }
                    Ok((index, Err(e))) => {
                        let count = retry_counts.entry(index).or_insert(0);
                        *count += 1;
                        if Self::should_retry(&e) && *count <= self.max_retries {
                            let delay = self.retry_delay(*count, &e);
                            warn!("Segment {} failed (attempt {}/{}): {}. Retrying in {:?}.", index, count, self.max_retries, e, delay);
                            retry = Some(retry.map_or(delay, |d| d.max(delay)));
                        } else {
                            error!("Segment {} failed after {} attempts: {}", index, count, e);
                            join_set.abort_all();
                            outcome.get_or_insert(e);
                        }
                    }
                    Err(e) if e.is_cancelled() => {}
                    Err(e) => {
                        join_set.abort_all();
                        outcome.get_or_insert(FDownlyError::Unknown(format!("Segment task panicked: {}", e)));
                    }
                }
            }
            if let Some(e) = outcome {
                break Err(e);
            }
            if let Some(delay) = retry {
                if let Err(stop) = self.wait_before_retry(delay).await {
                    break Err(stop);
                }
            }
            // Re-read the parts: retried segments continue where their file ends.
            if let Err(e) = self.sync_parts().await {
                break Err(e);
            }
        };

        reporter.stop().await;
        result
    }

    /// Spawn a background task to report progress periodically. It has its
    /// own stop flag; it used to be stopped by setting `cancelled`, which made
    /// any later attempt in the same task see a cancellation.
    fn spawn_progress_reporter(&self) -> ProgressReporter {
        let stop = Arc::new(AtomicBool::new(false));
        let cancelled = stop.clone();
        let download_id = self.download.id;
        let total_size = self.download.size;
        let total_downloaded = self.total_downloaded.clone();
        let paused = self.paused.clone();
        let event_tx = self.event_tx.clone();
        let db = self.db.clone();
        
        let handle = tokio::spawn(async move {
            // Rolling speed calculation with exponential moving average
            // Use a sliding window for more stable measurements
            let mut speed_samples: Vec<f64> = Vec::with_capacity(10);
            let mut last_downloaded = total_downloaded.load(Ordering::Acquire);
            let mut last_time = std::time::Instant::now();
            let mut smoothed_speed: f64 = 0.0;
            let alpha = 0.15; // Lower alpha = smoother speed display (was 0.3)
            let mut last_db_save = std::time::Instant::now();
            
            while !cancelled.load(Ordering::Acquire) {
                // Update every 500ms for smooth UI without flooding
                tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
                
                // Skip if paused
                if paused.load(Ordering::Acquire) {
                    last_time = std::time::Instant::now();
                    last_downloaded = total_downloaded.load(Ordering::Acquire);
                    speed_samples.clear();
                    smoothed_speed = 0.0;
                    continue;
                }
                
                let now = std::time::Instant::now();
                let downloaded = total_downloaded.load(Ordering::Acquire);
                let elapsed = now.duration_since(last_time).as_secs_f64();
                
                // Calculate instant speed
                let instant_speed = if elapsed > 0.0 {
                    (downloaded.saturating_sub(last_downloaded)) as f64 / elapsed
                } else {
                    0.0
                };
                
                // Store sample in sliding window (last 10 samples = 5 seconds)
                speed_samples.push(instant_speed);
                if speed_samples.len() > 10 {
                    speed_samples.remove(0);
                }
                
                // Use windowed average combined with EMA for stability
                let window_avg = if !speed_samples.is_empty() {
                    speed_samples.iter().sum::<f64>() / speed_samples.len() as f64
                } else {
                    instant_speed
                };
                
                // Apply exponential moving average to windowed average for smooth speed
                smoothed_speed = alpha * window_avg + (1.0 - alpha) * smoothed_speed;
                let speed = smoothed_speed as u64;
                
                // Calculate ETA
                let eta = if speed > 0 && total_size.is_some() {
                    let remaining = total_size.unwrap().saturating_sub(downloaded);
                    Some(remaining / speed)
                } else {
                    None
                };
                
                // Emit progress event
                let _ = event_tx.send(CoreEvent::DownloadProgress {
                    id: download_id,
                    downloaded,
                    total: total_size,
                    speed,
                    eta,
                });
                
                // Save to DB every 5 seconds
                if last_db_save.elapsed().as_secs() >= 5 {
                    let _ = db.update_download_progress(download_id, downloaded).await;
                    last_db_save = std::time::Instant::now();
                }
                
                last_downloaded = downloaded;
                last_time = now;
            }
        });
        ProgressReporter { stop, handle }
    }
    
    /// Probe URL to determine if range requests are supported
    /// Uses HEAD first, then falls back to partial GET for size/resumability detection
    async fn probe_url(&mut self) -> Result<bool, FDownlyError> {
        if self.share.is_some() {
            return self.fetch_share().await;
        }
        let mut request = self.client.head(&self.download.url);
        
        // Apply credentials if available
        if let Some((ref username, ref password)) = self.credentials {
            request = request.basic_auth(username, Some(password));
        }
        
        // Apply browser cookies if available (session-based auth)
        if let Some(ref cookies) = self.download.cookies {
            request = request.header(reqwest::header::COOKIE, cookies);
        }
        
        if let Some(value) = &self.download.referrer { request = request.header(reqwest::header::REFERER, value); }
        // Newly issued Google video links can take a few seconds to become usable.
        let google_video = url::Url::parse(&self.download.url).ok()
            .and_then(|u| u.host_str().map(|h| crate::social::host_on(h, &["googlevideo.com"])))
            .unwrap_or(false);
        let retry = google_video.then(|| request.try_clone()).flatten();
        let mut response = {
            let _permit = match &self.connection_limiter {
                Some(limiter) => Some(limiter.acquire_up_to(
                    self.client.connections(&self.download.url),
                    &self.download.url,
                    &self.paused,
                    &self.cancelled,
                ).await?),
                None => None,
            };
            super::http_client::send_head(request).await?
        };
        if let Some(retry) = retry {
            for delay in [3, 5, 8] {
                if !response.as_ref().is_some_and(|r| r.status().as_u16() == 403) { break; }
                let Some(next) = retry.try_clone() else { break; };
                tokio::select! {
                    _ = tokio::time::sleep(std::time::Duration::from_secs(delay)) => {},
                    reason = super::segment_worker::stopped(self.paused.clone(), self.cancelled.clone()) => return Err(reason),
                }
                response = {
                    let _permit = match &self.connection_limiter {
                        Some(limiter) => Some(limiter.acquire_up_to(
                            self.client.connections(&self.download.url),
                            &self.download.url,
                            &self.paused,
                            &self.cancelled,
                        ).await?),
                        None => None,
                    };
                    super::http_client::send_head(next).await?
                };
            }
        }
        
        // An error page's headers say nothing about the file: a 503 with
        // `Content-Length: 0` used to set the size to 0. Nor does a refused HEAD
        // mean the file is: pre-signed links answer it with 403. GET decides.
        // It also decides when HEAD is answered with a web page.
        let head = response
            .as_ref()
            .filter(|r| r.status().is_success() && !super::http_client::is_web_page(r.headers()));
        let ok = head.is_some();
        let mut supports_range = false;
        
        if let Some(response) = head {
            supports_range = response
                .headers()
                .get(reqwest::header::ACCEPT_RANGES)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|s| s == "bytes");
            self.keep_validators(response.headers()).await?;

            // Update size if we don't have it
            if self.download.size.is_none() {
                self.download.size = response
                    .headers()
                    .get(reqwest::header::CONTENT_LENGTH)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse().ok());
            }
            
            // Update final URL if redirected
            let final_url = response.url().to_string();
            if final_url != self.download.url {
                self.download.final_url = Some(final_url);
            }
        }
        
        // If HEAD failed or didn't give us size, try a partial GET request
        // This is critical for GitHub releases and similar CDNs
        if !ok || self.download.size.is_none() {
            // Where a refused HEAD was redirected to is not where GET goes.
            let probe_url = match &self.download.final_url {
                Some(url) if ok => url.clone(),
                _ => self.download.url.clone(),
            };
            info!("HEAD ({:?}) didn't return a size, trying partial GET on {}", response.as_ref().map(|r| r.status()), probe_url);
            
            let mut range_req = self.client
                .get(&probe_url)
                .header(reqwest::header::RANGE, "bytes=0-0");
            
            if let Some(value) = &self.download.referrer { range_req = range_req.header(reqwest::header::REFERER, value); }
            // Apply cookies to the fallback probe too (only on their own site)
            if let Some(cookies) = self.cookies_for(&probe_url) {
                range_req = range_req.header(reqwest::header::COOKIE, cookies);
            }
            if let Some((username, password)) = self.credentials.as_ref().filter(|_| same_origin(&self.download.url, &probe_url)) {
                range_req = range_req.basic_auth(username, Some(password));
            }
            
            // Held until the response is dropped: a server that ignores the
            // range is still sending the whole file until then.
            let _permit = match &self.connection_limiter {
                Some(limiter) => Some(limiter.acquire_up_to(
                    self.client.connections(&probe_url),
                    &probe_url,
                    &self.paused,
                    &self.cancelled,
                ).await?),
                None => None,
            };
            match range_req.send().await
            {
                Ok(range_response) => {
                    let status = range_response.status();
                    info!("Partial GET status: {}", status);

                    if !ok && matches!(status.as_u16(), 401 | 403) {
                        let domain = url::Url::parse(&self.download.url)
                            .ok()
                            .and_then(|u| u.host_str().map(|h| h.to_string()))
                            .unwrap_or_else(|| "unknown".to_string());
                        return Err(FDownlyError::AuthenticationRequired {
                            domain,
                            url: self.download.url.clone(),
                            status: status.as_u16(),
                        });
                    }
                    if !ok && status.is_success() {
                        let final_url = range_response.url().to_string();
                        if final_url != self.download.url {
                            self.download.final_url = Some(final_url);
                        }
                        self.keep_validators(range_response.headers()).await?;
                    }
                    
                    // Check for 206 Partial Content - means range is supported
                    if status == reqwest::StatusCode::PARTIAL_CONTENT {
                        supports_range = true;
                        
                        // Parse Content-Range header for total size: "bytes 0-0/12345"
                        if let Some(content_range) = range_response.headers().get(reqwest::header::CONTENT_RANGE) {
                            if let Ok(range_str) = content_range.to_str() {
                                info!("Content-Range: {}", range_str);
                                if let Some(total) = range_str.split('/').last() {
                                    if total != "*" { // "*" means unknown size
                                        if let Ok(total_size) = total.parse::<u64>() {
                                            self.download.size = Some(total_size);
                                            info!("Got size from Content-Range: {} bytes", total_size);
                                        }
                                    }
                                }
                            }
                        }
                    } else if status == reqwest::StatusCode::OK {
                        // Server ignored range and sent full content - get size from Content-Length
                        if let Some(size) = range_response.headers()
                            .get(reqwest::header::CONTENT_LENGTH)
                            .and_then(|v| v.to_str().ok())
                            .and_then(|s| s.parse().ok())
                        {
                            self.download.size = Some(size);
                            info!("Got size from full GET response: {} bytes", size);
                        }
                        // Range not supported, we'll do single-segment
                        supports_range = false;
                    }
                }
                // Nothing answered at all.
                Err(e) if response.is_none() => return Err(e.into()),
                Err(e) => {
                    warn!("Partial GET probe failed: {} - continuing without size info", e);
                }
            }
        }
        
        Ok(supports_range)
    }
    
    /// Remember which version of the file this is, to notice a change on resume.
    async fn keep_validators(&mut self, headers: &reqwest::header::HeaderMap) -> Result<(), FDownlyError> {
        let header = |name: reqwest::header::HeaderName| headers.get(name).and_then(|v| v.to_str().ok());
        let (etag, last_modified) = (header(reqwest::header::ETAG), header(reqwest::header::LAST_MODIFIED));
        self.if_range = pick_validator(etag, last_modified);
        self.db.set_validators(self.download.id, etag, last_modified).await
    }

    /// Calculate segments for multi-segment download
    fn calculate_segments(&self, num_segments: usize) -> Vec<Segment> {
        let total_size = self.download.size.unwrap_or(0);
        
        if num_segments <= 1 || total_size < 1024 * 1024 {
            return vec![Segment {
                index: 0,
                start: 0,
                end: total_size.saturating_sub(1),
                downloaded: 0,
                complete: false,
            }];
        }
        
        let segment_size = total_size / num_segments as u64;
        let mut segments = Vec::new();
        
        for i in 0..num_segments {
            let start = i as u64 * segment_size;
            let end = if i == num_segments - 1 {
                total_size.saturating_sub(1)
            } else {
                (i as u64 + 1) * segment_size - 1
            };
            
            segments.push(Segment {
                index: i as u32,
                start,
                end,
                downloaded: 0,
                complete: false,
            });
        }
        
        segments
    }
    
    /// Where the parts are joined: next to the final file, so that finishing is
    /// a rename and an unfinished file never carries the real name.
    fn merge_path(&self) -> PathBuf {
        merge_path(&self.download.destination, self.download.id)
    }

    /// How far an earlier, interrupted merge came: the number of leading parts
    /// already in the merge file, and their bytes. `None` when what is on disk
    /// does not add up to the whole file.
    ///
    /// Each part is deleted only once it is safely in the merge file, and the
    /// last one only after the rename, so a missing part is either merged or lost.
    async fn merge_state(&self) -> Option<(usize, u64)> {
        let len = |path: PathBuf| async move { tokio::fs::metadata(path).await.ok().map(|m| m.len()) };
        let segments = &self.download.segments;
        let (mut merged, mut bytes) = (0, 0u64);
        for segment in segments {
            if len(self.part_path(segment)).await.is_some() {
                break;
            }
            merged += 1;
            bytes = bytes.saturating_add(segment.size());
        }
        if merged == segments.len() || (merged > 0 && len(self.merge_path()).await < Some(bytes)) {
            return None;
        }
        for segment in &segments[merged..] {
            let part = len(self.part_path(segment)).await?;
            if !segment.is_unknown_size() && part != segment.size() {
                return None;
            }
        }
        Some((merged, bytes))
    }

    /// Join the part files into the final file, continuing after the first
    /// `merged` parts (`merged_bytes` long) of an interrupted merge.
    /// Returns the actual size of each segment (useful for unknown-size downloads).
    async fn merge_segments(&self, merged: usize, merged_bytes: u64) -> Result<Vec<u64>, FDownlyError> {
        let final_path = self.download.destination.join(&self.download.filename);
        let merge_path = self.merge_path();
        let segments = &self.download.segments;
        info!("Merging {} segments into {:?} ({} already merged)", segments.len(), final_path, merged);

        tokio::fs::create_dir_all(&self.download.destination).await?;
        let mut output = OpenOptions::new().create(true).write(true).truncate(false).open(&merge_path).await?;
        // Drop a part that was only copied halfway.
        output.set_len(merged_bytes).await?;
        output.seek(std::io::SeekFrom::End(0)).await?;

        let mut sizes: Vec<u64> = segments[..merged].iter().map(|s| s.size()).collect();
        for (i, segment) in segments.iter().enumerate().skip(merged) {
            let path = self.part_path(segment);
            let mut input = BufReader::with_capacity(1024 * 1024, File::open(&path).await?);
            sizes.push(tokio::io::copy_buf(&mut input, &mut output).await?);
            drop(input);
            output.flush().await?;
            output.sync_data().await?;
            // Deleting as we go keeps the extra disk space to one part.
            if i + 1 < segments.len() {
                if let Err(e) = tokio::fs::remove_file(&path).await {
                    warn!("Failed to remove temp file {:?}: {}", path, e);
                }
            }
        }
        output.sync_all().await?;
        drop(output);
        if let Some(source) = &self.share {
            if let Err(e) = source.link.verify(&merge_path, source.sha256.as_deref()).await {
                if matches!(e, FDownlyError::Share(..)) {
                    // Nothing says which part is wrong: a retry starts over.
                    for path in segments.iter().map(|s| self.part_path(s)).chain([merge_path]) {
                        let _ = tokio::fs::remove_file(path).await;
                    }
                }
                return Err(e);
            }
        }
        if let Some(audio) = &self.download.social_audio {
            let stop = super::segment_worker::stopped(self.paused.clone(), self.cancelled.clone());
            crate::social::join_tracks(audio, self.client.route(), self.download.referrer.as_deref(), &merge_path, &final_path, stop).await?;
        } else if let Some(kind) = &self.download.audio_convert {
            let stop = super::segment_worker::stopped(self.paused.clone(), self.cancelled.clone());
            crate::social::convert_audio(kind, &merge_path, &final_path, stop).await?;
        } else {
            tokio::fs::rename(&merge_path, &final_path).await?;
        }

        if let Some(last) = segments.last() {
            let _ = tokio::fs::remove_file(self.part_path(last)).await;
        }
        // Best-effort: remove the scratch dir now that this download's parts are
        // merged. remove_dir only succeeds if empty, so concurrent downloads
        // sharing the destination's cache are left untouched.
        let _ = tokio::fs::remove_dir(&self.temp_dir).await;

        info!("Merge complete: {:?}", final_path);
        Ok(sizes)
    }
    
    /// Pause the download
    pub fn pause(&self) {
        self.paused.store(true, Ordering::Release);
        info!("Download {} paused", self.download.id);
    }
    
    /// Resume the download
    pub fn resume(&self) {
        self.paused.store(false, Ordering::Release);
        info!("Download {} resumed", self.download.id);
    }
    
    /// Cancel the download
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        info!("Download {} cancelled", self.download.id);
    }
    
    /// Check if paused
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }
    
    /// Check if cancelled
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
    
    /// Emit status change event
    async fn emit_status_change(&self, status: DownloadStatus, error: Option<String>) {
        let _ = self.event_tx.send(CoreEvent::DownloadStatusChanged {
            id: self.download.id,
            status,
            error,
        });
    }
}

/// Same scheme, host and port: where browser cookies may be sent.
pub fn same_origin(a: &str, b: &str) -> bool {
    match (url::Url::parse(a), url::Url::parse(b)) {
        (Ok(a), Ok(b)) => {
            a.scheme() == b.scheme()
                && a.host_str().map(str::to_ascii_lowercase) == b.host_str().map(str::to_ascii_lowercase)
                && a.port_or_known_default() == b.port_or_known_default()
        }
        _ => false,
    }
}

/// The `If-Range` value for a file: a strong ETag, else Last-Modified. Weak
/// ETags (`W/"…"`) are not allowed in `If-Range` (RFC 9110 §13.1.5).
pub(crate) fn pick_validator(etag: Option<&str>, last_modified: Option<&str>) -> Option<String> {
    etag.filter(|e| !e.starts_with("W/") && !e.is_empty())
        .or(last_modified.filter(|l| !l.is_empty()))
        .map(str::to_string)
}

/// Longest wait between attempts, whatever the backoff or server says.
const MAX_RETRY_DELAY_SECS: u64 = 300;

/// Retry delay for attempt `attempt` (from 1). `jitter` is in [-1, 1] and
/// scales the backoff by ±20%; a server `Retry-After` is used as given.
pub(crate) fn backoff_delay(base_secs: u64, attempt: u32, e: &FDownlyError, jitter: f64) -> std::time::Duration {
    if let FDownlyError::RetryLater { retry_after: Some(secs), .. } = e {
        return std::time::Duration::from_secs((*secs).min(MAX_RETRY_DELAY_SECS));
    }
    let exp = attempt.saturating_sub(1).min(16);
    let secs = (base_secs.saturating_mul(1u64 << exp)).min(MAX_RETRY_DELAY_SECS.max(base_secs)) as f64;
    std::time::Duration::from_secs_f64((secs * (1.0 + 0.2 * jitter.clamp(-1.0, 1.0))).max(0.0))
}

/// A random number in [-1, 1] (no `rand` dependency: a v4 UUID is random).
fn jitter_fraction() -> f64 {
    let bits = (uuid::Uuid::new_v4().as_u128() & 0xFFFF_FFFF) as f64;
    bits / u32::MAX as f64 * 2.0 - 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_caps_and_honors_retry_after() {
        let net = FDownlyError::Timeout;
        let secs = |base, attempt, jitter| backoff_delay(base, attempt, &net, jitter).as_secs_f64();
        assert_eq!(secs(30, 1, 0.0), 30.0);
        assert_eq!(secs(30, 2, 0.0), 60.0);
        assert_eq!(secs(30, 4, 0.0), 240.0);
        assert_eq!(secs(30, 5, 0.0), 300.0);
        assert_eq!(secs(30, 40, 0.0), 300.0);
        assert_eq!(secs(0, 3, 1.0), 0.0);
        assert!((secs(10, 1, 1.0) - 12.0).abs() < 1e-9);
        assert!((secs(10, 1, -1.0) - 8.0).abs() < 1e-9);
        let later = FDownlyError::RetryLater { status: 503, retry_after: Some(7) };
        assert_eq!(backoff_delay(30, 3, &later, 1.0).as_secs(), 7);
        let far = FDownlyError::RetryLater { status: 429, retry_after: Some(86_400) };
        assert_eq!(backoff_delay(30, 1, &far, 0.0).as_secs(), MAX_RETRY_DELAY_SECS);
        let unsaid = FDownlyError::RetryLater { status: 429, retry_after: None };
        assert_eq!(backoff_delay(5, 2, &unsaid, 0.0).as_secs(), 10);
        for _ in 0..100 {
            let j = jitter_fraction();
            assert!((-1.0..=1.0).contains(&j));
        }
    }

    fn policy(mode: &str, custom: Option<&str>) -> TempStorageSettings {
        TempStorageSettings {
            mode: mode.to_string(),
            custom_path: custom.map(PathBuf::from),
        }
    }

    #[test]
    fn cookies_stay_on_their_origin() {
        assert!(same_origin("https://example.com/a", "https://EXAMPLE.com:443/b?x"));
        assert!(!same_origin("https://example.com/a", "https://cdn.example.com/a"));
        assert!(!same_origin("https://example.com/a", "http://example.com/a"));
        assert!(!same_origin("https://example.com/a", "https://example.com:8443/a"));
        assert!(!same_origin("https://example.com/a", "https://example.com.evil.net/a"));
        assert!(!same_origin("not a url", "not a url"));
    }

    #[test]
    fn destination_mode_uses_hidden_dir_beside_file() {
        let dir = resolve_segment_cache_dir(
            &policy("destination", None),
            Path::new("/mnt/usb/Movies"),
            Path::new("/home/u/.local/share/fdownly"),
            Some(10),
        );
        assert_eq!(dir, PathBuf::from("/mnt/usb/Movies/.dlman-cache"));
    }

    #[test]
    fn appdata_mode_uses_system_temp() {
        let dir = resolve_segment_cache_dir(
            &policy("appdata", None),
            Path::new("/mnt/usb/Movies"),
            Path::new("/home/u/.local/share/fdownly"),
            Some(10),
        );
        assert_eq!(dir, PathBuf::from("/home/u/.local/share/fdownly/temp"));
    }

    #[test]
    fn custom_mode_uses_chosen_dir_but_falls_back_when_empty() {
        let dir = resolve_segment_cache_dir(
            &policy("custom", Some("/fast/ssd/scratch")),
            Path::new("/mnt/usb/Movies"),
            Path::new("/home/u/.local/share/fdownly"),
            None,
        );
        assert_eq!(dir, PathBuf::from("/fast/ssd/scratch"));

        let fallback = resolve_segment_cache_dir(
            &policy("custom", None),
            Path::new("/mnt/usb/Movies"),
            Path::new("/home/u/.local/share/fdownly"),
            None,
        );
        assert_eq!(fallback, PathBuf::from("/home/u/.local/share/fdownly/temp"));
    }

    #[test]
    fn auto_uses_appdata_when_size_unknown() {
        // Unknown size is treated as "fits" → fast system-disk scratch.
        let dir = resolve_segment_cache_dir(
            &policy("auto", None),
            Path::new("/mnt/usb/Movies"),
            Path::new("/home/u/.local/share/fdownly"),
            None,
        );
        assert_eq!(dir, PathBuf::from("/home/u/.local/share/fdownly/temp"));
    }

    #[test]
    fn unknown_mode_is_treated_as_auto() {
        let dir = resolve_segment_cache_dir(
            &policy("something-else", None),
            Path::new("/mnt/usb/Movies"),
            Path::new("/home/u/.local/share/fdownly"),
            None,
        );
        assert_eq!(dir, PathBuf::from("/home/u/.local/share/fdownly/temp"));
    }

    #[test]
    fn candidate_dirs_cover_destination_appdata_and_custom() {
        let dirs = candidate_cache_dirs(
            &policy("custom", Some("/fast/ssd/scratch")),
            Path::new("/mnt/usb/Movies"),
            Path::new("/home/u/.local/share/fdownly"),
        );
        assert!(dirs.contains(&PathBuf::from("/mnt/usb/Movies/.dlman-cache")));
        assert!(dirs.contains(&PathBuf::from("/home/u/.local/share/fdownly/temp")));
        assert!(dirs.contains(&PathBuf::from("/fast/ssd/scratch")));
    }
}
