//! Download Manager - manages all active downloads
//!
//! This is the top-level coordinator that:
//! - Starts/stops/pauses/resumes downloads
//! - Manages the global rate limiter
//! - Handles download queue logic

use crate::engine::download_task::{candidate_cache_dirs, resolve_segment_cache_dir};
use crate::engine::http_client::HttpClient;
use crate::recycle::{recycle, FileRemoval};
use crate::engine::{same_origin, DownloadDatabase, DownloadTask, RateLimiter};
use crate::error::FDownlyError;
use fdownly_types::{CoreEvent, Download, DownloadStatus, LinkInfo, TempStorageSettings};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};
use tracing::{info, warn, error};
use uuid::Uuid;

/// Download manager that coordinates all downloads
pub struct DownloadManager {
    /// Active download tasks
    active_tasks: Arc<RwLock<HashMap<Uuid, DownloadTaskHandle>>>,
    /// HTTP client, with the proxy and site rules from the settings
    client: HttpClient,
    /// Database
    db: DownloadDatabase,
    /// FDownly's per-user data directory (system disk). Used to resolve the
    /// scratch directory for the `auto`/`appdata` temp-storage policies.
    data_dir: PathBuf,
    /// Current temp-storage policy (where partial segment files are written).
    /// Shared so a settings change is picked up by subsequent downloads without
    /// recreating the manager.
    temp_storage: Arc<RwLock<TempStorageSettings>>,
    /// Global and per-server connection caps for all downloads (DL-008).
    connection_limiter: super::ConnectionLimiter,
    /// The global speed limit: one bucket shared by every download, on top of
    /// each download's own limiter.
    global_rate_limiter: RateLimiter,
    /// Event broadcaster
    event_tx: broadcast::Sender<CoreEvent>,
}

/// Handle to a running download task
struct DownloadTaskHandle {
    /// Join handle for the task
    _task_handle: tokio::task::JoinHandle<Result<(), FDownlyError>>,
    /// Shared references for control
    paused: Arc<std::sync::atomic::AtomicBool>,
    cancelled: Arc<std::sync::atomic::AtomicBool>,
    /// A resume is waiting for this task to finish pausing. Cleared by a later
    /// pause or cancel, so that the last thing asked for wins.
    resume_wanted: Arc<std::sync::atomic::AtomicBool>,
    /// Rate limiter for this specific download
    rate_limiter: RateLimiter,
}

impl DownloadManager {
    /// Create a new download manager. The proxy and site rules come from the saved settings.
    pub async fn new(
        data_dir: PathBuf,
        event_tx: broadcast::Sender<CoreEvent>,
    ) -> Result<Self, FDownlyError> {
        // Initialize database
        let db_path = data_dir.join("downloads.db");
        let db = DownloadDatabase::new(db_path).await?;
        
        let client = HttpClient::new(&db.load_settings().await?);

        Ok(Self {
            active_tasks: Arc::new(RwLock::new(HashMap::new())),
            client,
            db,
            data_dir,
            temp_storage: Arc::new(RwLock::new(TempStorageSettings::default())),
            connection_limiter: super::ConnectionLimiter::new(Default::default()),
            global_rate_limiter: RateLimiter::unlimited(),
            event_tx,
        })
    }

    /// Update the temp-storage policy used for new downloads. Called by the core
    /// when settings are loaded or changed. In-flight downloads keep the scratch
    /// directory they started with.
    /// The shared HTTP client (proxy, user agent and site rules applied). An
    /// error when the saved proxy cannot be used.
    pub fn client(&self) -> Result<super::SiteClient, FDownlyError> {
        self.client.get()
    }

    /// How connections leave this computer now.
    pub(crate) fn route(&self) -> crate::network::Route {
        self.client.route()
    }

    /// Use this client for everything that starts from now on.
    pub(crate) fn set_client(&self, route: crate::network::Route, client: Result<super::SiteClient, FDownlyError>) {
        self.client.replace(route, client);
    }

    /// Change the connection caps; running downloads follow on their next
    /// connection.
    pub fn set_connection_limits(&self, limits: fdownly_types::ConnectionLimits) {
        self.connection_limiter.set_limits(limits);
    }

    /// Change the global speed limit (bytes/s; None or 0 = unlimited). Running
    /// downloads follow at once.
    pub async fn set_global_speed_limit(&self, limit: Option<u64>) {
        self.global_rate_limiter.set_limit(limit.unwrap_or(0)).await;
    }

    pub(crate) fn global_rate_limiter(&self) -> RateLimiter {
        self.global_rate_limiter.clone()
    }

    pub async fn set_temp_storage(&self, policy: TempStorageSettings) {
        *self.temp_storage.write().await = policy;
    }

    /// The scratch directory for a download. One that was started before keeps
    /// the folder its parts are in, whatever the policy says now; otherwise the
    /// current policy decides.
    async fn resolve_temp_dir(&self, download: &Download) -> Result<PathBuf, FDownlyError> {
        let policy = self.temp_storage.read().await.clone();
        let mut dir = resolve_segment_cache_dir(&policy, &download.destination, &self.data_dir, download.size);
        if !download.segments.is_empty() {
            let saved = self.db.load_temp_dir(download.id).await?;
            // Older versions did not save the folder: look where it could be.
            let candidates = candidate_cache_dirs(&policy, &download.destination, &self.data_dir);
            let has_parts = |dir: &PathBuf| {
                download.segments.iter().any(|s| {
                    let part = dir.join(format!("{}_segment_{}.part", download.id, s.index));
                    std::fs::metadata(part).is_ok_and(|m| m.len() > 0)
                })
            };
            if let Some(found) = saved.into_iter().chain([dir.clone()]).chain(candidates).find(has_parts) {
                dir = found;
            }
        }
        self.db.set_temp_dir(download.id, &dir).await?;
        Ok(dir)
    }
    
    /// Get the database reference
    pub fn db(&self) -> &DownloadDatabase {
        &self.db
    }
    
    /// Probe a URL for metadata
    /// Uses HEAD request first, falls back to partial GET if HEAD doesn't return size
    /// (some servers like GitHub don't return Content-Length for HEAD on redirected downloads)
    ///
    /// `cookies` and `referrer` come from the browser; without them a site that
    /// needs a sign-in describes its sign-in page instead of the file.
    pub async fn probe_url(
        &self,
        url: &url::Url,
        cookies: Option<&str>,
        referrer: Option<&str>,
    ) -> Result<LinkInfo, FDownlyError> {
        // The part after # is not sent to the server, and can be a secret key.
        info!("Probing URL: {}", url.as_str().split('#').next().unwrap_or_default());
        
        let client = self.client()?.for_site(url.as_str());
        if let Some(link) = crate::share::ShareLink::parse(url.as_str()) {
            let link = link?;
            let file = link.fetch(&client.plain(url.as_str()), None).await?;
            return Ok(LinkInfo {
                url: url.to_string(),
                // The address changes every time: the link is what is kept.
                final_url: None,
                filename: file.name.unwrap_or_else(|| link.fallback_name().to_string()),
                size: file.size,
                content_type: file.content_type,
                resumable: file.resumable,
                error: None,
                requires_auth: false,
            });
        }
        let with_session = |mut request: super::site_client::SiteRequest, target: &str| {
            if let Some(cookies) = cookies.filter(|_| same_origin(url.as_str(), target)) {
                request = request.header(reqwest::header::COOKIE, cookies);
            }
            if let Some(referrer) = referrer {
                request = request.header(reqwest::header::REFERER, referrer);
            }
            request
        };
        // Try HEAD first
        let response = super::http_client::send_head(with_session(client.head(url.as_str()), url.as_str())).await?;
        
        // Some servers refuse HEAD (pre-signed links answer 403) but serve the
        // file: the headers of an error page are not the file's, so ask with GET.
        // Others answer HEAD with a web page.
        let head_ok = response
            .as_ref()
            .is_some_and(|r| r.status().is_success() && !super::http_client::is_web_page(r.headers()));
        let header = |name: reqwest::header::HeaderName| {
            let headers = response.as_ref().filter(|_| head_ok)?.headers();
            headers.get(name).and_then(|v| v.to_str().ok()).map(str::to_string)
        };
        let mut final_url = match &response {
            Some(r) if head_ok => r.url().to_string(),
            _ => url.to_string(),
        };
        let mut size = header(reqwest::header::CONTENT_LENGTH).and_then(|v| v.parse().ok());
        let mut content_type = header(reqwest::header::CONTENT_TYPE);
        let mut content_disposition = header(reqwest::header::CONTENT_DISPOSITION);
        let mut resumable = header(reqwest::header::ACCEPT_RANGES).is_some_and(|s| s == "bytes");
        
        // If HEAD didn't give us size, try a GET with Range header to get more info
        // This is needed for GitHub releases and similar CDNs
        if size.is_none() {
            info!("HEAD ({:?}) didn't return a size, trying partial GET...", response.as_ref().map(|r| r.status()));
            match with_session(client.get(&final_url), &final_url)
                .header(reqwest::header::RANGE, "bytes=0-0")
                .send()
                .await
            {
                Ok(range_response) => {
                    let status = range_response.status();
                    info!("Partial GET response status: {}", status);

                    if !head_ok {
                        final_url = range_response.url().to_string();
                        if status.as_u16() == 401 || status.as_u16() == 403 {
                            let filename = crate::filename::filename_from_url(url)
                                .unwrap_or_else(|| crate::filename::DEFAULT_FILENAME.to_string());
                            return Ok(LinkInfo {
                                url: url.to_string(),
                                final_url: Some(final_url),
                                filename,
                                size: None,
                                content_type: None,
                                resumable: false,
                                error: None,
                                requires_auth: true,
                            });
                        }
                    }

                    // Some CDNs only name the file on GET, not on HEAD, so take
                    // whatever the HEAD response didn't already tell us.
                    if content_disposition.is_none() && status.is_success() {
                        content_disposition = range_response
                            .headers()
                            .get(reqwest::header::CONTENT_DISPOSITION)
                            .and_then(|v| v.to_str().ok())
                            .map(|s| s.to_string());
                    }
                    if content_type.is_none() && status.is_success() {
                        content_type = range_response
                            .headers()
                            .get(reqwest::header::CONTENT_TYPE)
                            .and_then(|v| v.to_str().ok())
                            .map(|s| s.to_string());
                    }

                    // Check Content-Range header for total size: "bytes 0-0/12345"
                    if let Some(content_range) = range_response.headers().get(reqwest::header::CONTENT_RANGE) {
                        if let Ok(range_str) = content_range.to_str() {
                            info!("Content-Range header: {}", range_str);
                            if let Some(total) = range_str.split('/').last() {
                                if total != "*" { // "*" means unknown size
                                    if let Ok(total_size) = total.parse::<u64>() {
                                        size = Some(total_size);
                                        resumable = true;
                                        info!("Got size from Content-Range: {} bytes", total_size);
                                    }
                                }
                            }
                        }
                    }
                    
                    // Check if we got a 206 Partial Content - means range is supported
                    if status == reqwest::StatusCode::PARTIAL_CONTENT {
                        resumable = true;
                    } else if status == reqwest::StatusCode::OK {
                        // Server ignored Range header - likely streaming/dynamic content
                        // Try to get Content-Length from this response
                        if let Some(len) = range_response.headers()
                            .get(reqwest::header::CONTENT_LENGTH)
                            .and_then(|v| v.to_str().ok())
                            .and_then(|s| s.parse::<u64>().ok())
                        {
                            // Only use this if it's a reasonable size (> 1KB)
                            // Some streaming servers return chunked encoding with no real length
                            if len > 1024 {
                                size = Some(len);
                                info!("Got size from full GET Content-Length: {} bytes", len);
                            }
                        }
                        // No range support for this URL
                        resumable = false;
                        info!("Server doesn't support Range requests (likely streaming/dynamic content)");
                    }
                }
                // Nothing answered at all.
                Err(e) if response.is_none() => return Err(e.into()),
                Err(e) => {
                    info!("Partial GET failed (continuing without size): {}", e);
                }
            }
        }
        
        let filename = crate::filename::resolve_filename(
            url,
            content_disposition.as_deref(),
            content_type.as_deref(),
        );

        Ok(LinkInfo {
            url: url.to_string(),
            final_url: Some(final_url),
            filename,
            size,
            content_type,
            resumable,
            error: None,
            requires_auth: false,
        })
    }
    
    /// Start or resume a download
    pub async fn start(
        &self, 
        download: Download, 
        speed_limit: Option<u64>, 
        segment_count: u32,
        max_retries: u32,
        retry_delay_secs: u32,
        credentials: Option<(String, String)>,
    ) -> Result<(), FDownlyError> {
        let id = download.id;
        // An unusable proxy is a failed download, with the reason.
        let client = match self.client() {
            Ok(client) => client.for_site(&download.url),
            Err(e) => {
                let error = Some(e.to_string());
                self.db.update_download_status(id, DownloadStatus::Failed, error.clone()).await?;
                let _ = self.event_tx.send(CoreEvent::DownloadStatusChanged { id, status: DownloadStatus::Failed, error });
                return Err(e);
            }
        };
        
        // Use write lock from the start to prevent race conditions
        // This ensures atomicity: check-then-insert happens under a single lock
        let mut active_tasks = self.active_tasks.write().await;
        
        // Check if already running
        if active_tasks.contains_key(&id) {
            warn!("Download {} is already running", id);
            return Ok(());
        }
        
        info!("Starting download {}: {} (segments: {}, speed_limit: {:?}, max_retries: {})", 
              id, download.filename, segment_count, speed_limit, max_retries);
        
        // Create a per-download rate limiter with the effective speed limit
        // This ensures each download respects its own limit independently
        let download_rate_limiter = match speed_limit {
            Some(limit) if limit > 0 => {
                info!("Setting rate limiter to {} bytes/sec", limit);
                RateLimiter::new(limit)
            },
            _ => {
                info!("No speed limit - using unlimited rate limiter");
                RateLimiter::unlimited()
            }
        };
        
        // Clone the rate limiter so we can keep a reference for dynamic updates
        let rate_limiter_for_handle = download_rate_limiter.clone();
        
        // Create control flags that are shared with the task
        let paused = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancelled = Arc::new(std::sync::atomic::AtomicBool::new(false));
        
        // Clone for cleanup task (clone before we hold the write lock to avoid deadlock)
        let active_tasks_for_cleanup = self.active_tasks.clone();
        let task_id = id;
        
        // Resolve where this download's partial segment files will live, based
        // on the user's temp-storage policy (see resolve_segment_cache_dir).
        let temp_dir = self.resolve_temp_dir(&download).await?;
        info!("Scratch directory for {}: {:?}", id, temp_dir);

        // Create download task with its own rate limiter
        let task = DownloadTask::new_with_credentials(
            download,
            temp_dir,
            client,
            download_rate_limiter,
            self.db.clone(),
            self.event_tx.clone(),
            paused.clone(),
            cancelled.clone(),
            segment_count,
            max_retries,
            retry_delay_secs,
            credentials,
        )
        .with_connection_limiter(self.connection_limiter.clone())
        .with_global_rate_limiter(self.global_rate_limiter.clone());
        
        // Saved here, so whoever counts running downloads sees this one at once,
        // and under the lock, so a pause can only come after it.
        self.db.update_download_status(id, DownloadStatus::Downloading, None).await?;
        let _ = self.event_tx.send(CoreEvent::DownloadStatusChanged {
            id,
            status: DownloadStatus::Downloading,
            error: None,
        });

        // Spawn task with cleanup
        let task_handle = tokio::spawn(async move {
            let result = task.run().await;
            // Remove from active tasks when done
            active_tasks_for_cleanup.write().await.remove(&task_id);
            result
        });
        
        // Store handle with shared control flags and rate limiter
        // We still hold the write lock from the beginning of this function
        active_tasks.insert(
            id,
            DownloadTaskHandle {
                _task_handle: task_handle,
                paused,
                cancelled,
                resume_wanted: Default::default(),
                rate_limiter: rate_limiter_for_handle,
            },
        );
        
        Ok(())
    }
    
    /// Pause a download
    pub async fn pause(&self, id: Uuid) -> Result<(), FDownlyError> {
        // Held until the status is saved: a new task needs the write lock, so
        // its "Downloading" can only come after this "Paused".
        let active_tasks = self.active_tasks.read().await;
        // Set pause flag immediately - the task will save progress and exit
        if let Some(handle) = active_tasks.get(&id) {
            handle.resume_wanted.store(false, std::sync::atomic::Ordering::Release);
            handle.paused.store(true, std::sync::atomic::Ordering::Release);
            info!("Signaled pause for download {}", id);
        }
        
        // Emit status change event immediately for responsive UI
        let _ = self.event_tx.send(CoreEvent::DownloadStatusChanged {
            id,
            status: DownloadStatus::Paused,
            error: None,
        });
        
        if let Err(e) = self.db.update_download_status(id, DownloadStatus::Paused, None).await {
            tracing::warn!("Failed to update pause status in DB: {}", e);
        }
        
        Ok(())
    }

    /// Wait for a paused task to stop. Its workers may have seen the pause
    /// already, so it cannot be told to go on; a new task has to take over.
    ///
    /// False when nothing is left to start: the download was paused or
    /// cancelled again meanwhile, or it finished instead of stopping.
    pub(crate) async fn wait_until_stopped(&self, id: Uuid) -> Result<bool, FDownlyError> {
        use std::sync::atomic::Ordering;
        let (paused, resume_wanted) = match self.active_tasks.read().await.get(&id) {
            Some(task) if task.paused.load(Ordering::Acquire) => {
                task.resume_wanted.store(true, Ordering::Release);
                (task.paused.clone(), task.resume_wanted.clone())
            }
            _ => return Ok(true),
        };
        while self.active_tasks.read().await.get(&id).is_some_and(|t| Arc::ptr_eq(&t.paused, &paused)) {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        if !resume_wanted.load(Ordering::Acquire) {
            return Ok(false);
        }
        Ok(self.db.load_download(id).await?.is_some_and(|d| d.status != DownloadStatus::Completed))
    }
    
    /// Resume a download
    /// `effective_speed_limit` - the resolved speed limit (download override > queue limit > None for unlimited)
    /// `segment_count` - number of segments for new downloads (ignored if download already has segments)
    pub async fn resume(
        &self, 
        id: Uuid, 
        effective_speed_limit: Option<u64>, 
        segment_count: u32,
        max_retries: u32,
        retry_delay_secs: u32,
        credentials: Option<(String, String)>,
    ) -> Result<(), FDownlyError> {
        // Check if task is still running (it is for a moment after a pause)
        {
            let tasks = self.active_tasks.read().await;
            if let Some(handle) = tasks.get(&id) {
                // Show it at once; the new task says the same when it starts.
                let _ = self.event_tx.send(CoreEvent::DownloadStatusChanged {
                    id,
                    status: DownloadStatus::Downloading,
                    error: None,
                });
                if !handle.paused.load(std::sync::atomic::Ordering::Acquire) {
                    handle.rate_limiter.set_limit(effective_speed_limit.unwrap_or(0)).await;
                    return Ok(());
                }
            }
        }
        if !self.wait_until_stopped(id).await? {
            return Ok(());
        }
        
        // Task not running, need to start fresh
        info!("Resuming download {} from DB", id);
        
        // Load from DB
        let download = self.db.load_download(id).await?
            .ok_or(FDownlyError::NotFound(id))?;
        
        // Start the download with the effective speed limit
        self.start(download, effective_speed_limit, segment_count, max_retries, retry_delay_secs, credentials).await?;
        
        Ok(())
    }
    
    /// Cancel a download
    pub async fn cancel(&self, id: Uuid) -> Result<(), FDownlyError> {
        let mut tasks = self.active_tasks.write().await;
        
        if let Some(handle) = tasks.remove(&id) {
            handle.resume_wanted.store(false, std::sync::atomic::Ordering::Release);
            handle.cancelled.store(true, std::sync::atomic::Ordering::Release);
            info!("Cancelled download {}", id);
        }
        
        // Update status in DB
        self.db.update_download_status(id, DownloadStatus::Cancelled, None).await?;
        
        // Emit status change event
        let _ = self.event_tx.send(CoreEvent::DownloadStatusChanged {
            id,
            status: DownloadStatus::Cancelled,
            error: None,
        });
        
        Ok(())
    }
    
    /// Delete a download
    pub async fn delete(&self, id: Uuid, files: FileRemoval) -> Result<(), FDownlyError> {
        // Load download info BEFORE canceling (so we can check original status)
        let download = self.db.load_download(id).await?;

        // First, so that nothing is removed if the file cannot go to the bin.
        if let Some(d) = download.as_ref().filter(|d| files == FileRemoval::Recycle && d.status == DownloadStatus::Completed) {
            recycle(vec![d.destination.join(&d.filename)]).await?;
        }
        
        // Cancel if running
        self.cancel(id).await?;
        
        if let Some(download) = download {
            // Delete file if requested and was completed (check original status before cancel)
            if files == FileRemoval::Permanent && download.status == DownloadStatus::Completed {
                let file_path = download.destination.join(&download.filename);
                if file_path.exists() {
                    match tokio::fs::remove_file(&file_path).await {
                        Ok(_) => {
                            info!("Deleted file: {:?}", file_path);
                        }
                        Err(e) => {
                            // Log error but continue with deletion - removing from list should still work
                            error!("Failed to delete file {:?}: {}", file_path, e);
                        }
                    }
                } else {
                    info!("File not found for deletion: {:?}", file_path);
                }
            }
            
            let _ = tokio::fs::remove_file(super::download_task::merge_path(&download.destination, id)).await;

            // Delete partial segment files from every directory this download's
            // scratch could live in. We check all candidates (destination,
            // appdata, custom) rather than just the currently-resolved one, so
            // changing the temp-storage policy mid-flight never leaves orphans.
            let policy = self.temp_storage.read().await.clone();
            let mut cache_dirs = candidate_cache_dirs(&policy, &download.destination, &self.data_dir);
            cache_dirs.extend(self.db.load_temp_dir(id).await?);
            for cache_dir in &cache_dirs {
                for segment in &download.segments {
                    let temp_path = cache_dir.join(format!(
                        "{}_segment_{}.part",
                        id, segment.index
                    ));
                    if temp_path.exists() {
                        let _ = tokio::fs::remove_file(&temp_path).await;
                    }
                }
                // Best-effort: drop the scratch dir if no other downloads' parts
                // remain (remove_dir only succeeds when the directory is empty).
                let _ = tokio::fs::remove_dir(cache_dir).await;
            }
        }
        
        // Delete from DB (always happens, even if file deletion failed)
        self.db.delete_download(id).await?;
        
        // Emit event
        let _ = self.event_tx.send(CoreEvent::DownloadRemoved { id });
        
        Ok(())
    }
    
    /// Update speed limit for a download
    /// Stores `speed_limit` in DB and applies `effective_limit` to active downloads
    pub async fn update_speed_limit_with_effective(
        &self, 
        id: Uuid, 
        speed_limit: Option<u64>,
        effective_limit: Option<u64>,
    ) -> Result<(), FDownlyError> {
        // Update in DB (store the user's setting, not the resolved value)
        self.db.set_speed_limit(id, speed_limit).await?;
        
        // Update rate limiter if download is active
        let tasks = self.active_tasks.read().await;
        if let Some(handle) = tasks.get(&id) {
            let limit = effective_limit.unwrap_or(u64::MAX);
            handle.rate_limiter.set_limit(limit).await;
            info!("Updated speed limit for active download {} to {:?} (effective: {:?})", id, speed_limit, effective_limit);
        }
        
        Ok(())
    }
    
    /// Update speed limit for a download (simple version, effective = stored)
    pub async fn update_speed_limit(&self, id: Uuid, speed_limit: Option<u64>) -> Result<(), FDownlyError> {
        self.update_speed_limit_with_effective(id, speed_limit, speed_limit).await
    }
    
    /// Pause all downloads
    pub async fn pause_all(&self) -> Result<(), FDownlyError> {
        let tasks = self.active_tasks.read().await;
        let ids: Vec<Uuid> = tasks.keys().copied().collect();
        drop(tasks);
        
        for id in ids {
            self.pause(id).await?;
        }
        
        Ok(())
    }
    
    /// Resume all paused downloads
    /// Note: This uses default values. For proper queue/settings resolution,
    /// use the FDownlyCore API instead.
    pub async fn resume_all(&self) -> Result<(), FDownlyError> {
        // Load all paused downloads from DB
        let all_downloads = self.db.load_all_downloads().await?;
        let paused: Vec<Download> = all_downloads
            .into_iter()
            .filter(|d| d.status == DownloadStatus::Paused)
            .collect();
        
        for download in paused {
            // Use download's stored speed limit and default settings
            // Queue resolution should be done at API layer
            let segment_count = if download.segments.is_empty() { 4 } else { download.segments.len() as u32 };
            // Use default retry settings
            self.resume(download.id, download.speed_limit, segment_count, 5, 30, None).await?;
        }
        
        Ok(())
    }
    
    /// Get count of active downloads
    pub async fn active_count(&self) -> usize {
        self.active_tasks.read().await.len()
    }
    
    pub async fn active_ids(&self) -> Vec<Uuid> {
        self.active_tasks.read().await.keys().copied().collect()
    }

    /// Check if a download is active
    pub async fn is_active(&self, id: Uuid) -> bool {
        self.active_tasks.read().await.contains_key(&id)
    }
    
    /// Restore downloads on app startup
    pub async fn restore_downloads(&self) -> Result<Vec<Download>, FDownlyError> {
        let downloads = self.db.load_all_downloads().await?;
        
        info!("Loaded {} downloads from database", downloads.len());
        
        // Running in another process, not left behind by a crash.
        if crate::TransferLock::busy(&self.data_dir) {
            return Ok(downloads);
        }

        // Downloads that were running when the app closed come back paused
        let downloading: Vec<Download> = downloads
            .iter()
            .filter(|d| d.status == DownloadStatus::Downloading)
            .cloned()
            .collect();
        
        for download in &downloading {
            tracing::debug!("Resetting stale Downloading → Paused: {}", download.filename);
            // Set to paused first so resume logic works
            self.db.update_download_status(download.id, DownloadStatus::Paused, None).await?;
        }
        
        Ok(downloads)
    }
}
