//! FDownly Core - Robust Download Engine
//!
//! This crate provides a production-ready download manager with:
//! - Multi-segment parallel downloads (IDM-style)
//! - SQLite-based atomic persistence
//! - Token bucket rate limiting
//! - Crash-safe resume
//! - Clean pause/cancel/resume
//!
//! Architecture:
//! - Database-first (all state in SQLite)
//! - Segment workers write to temp files
//! - Temp files merged on completion
//! - Rate limiter shared across all downloads

pub mod archive;
pub mod checksum;
mod credentials;
pub mod secrets;
mod share;
pub mod metalink;
pub mod mirrors;
pub mod dependencies;
pub mod disk;
mod engine;
pub use engine::http_client::referrer_for;
mod error;
mod export;
pub mod filename;
pub mod folders;
pub mod media;
pub mod social;
pub mod ordering;
pub mod packages;
pub mod torrent;
mod torrent_storage;
mod transfer_lock;
mod videos;
mod queue;
mod scheduler;
mod slots;
mod statistics;
pub mod network;
pub mod playback;
mod recording;
mod recycle;
pub mod relocate;
mod renewal;
mod storage;
mod stream;

pub use engine::*;
pub use error::*;
pub use export::{download_without_secrets, settings_without_secrets, ImportReport};
pub use queue::*;
pub use scheduler::*;
pub use storage::*;
pub use transfer_lock::TransferLock;

use fdownly_types::{CoreEvent, Download, DownloadStatus, LinkInfo, Queue, QueueOptions, Settings, TorrentPreview};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};
use stream::StreamRecord;
use tracing::{info, debug};
use uuid::Uuid;

/// User-Agent string used for all HTTP requests (shared constant).
const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";

/// Check if a URL points to an HLS/DASH streaming manifest.
pub fn is_streaming_url(url: &str) -> bool {
    let path = url.split('?').next().unwrap_or(url).to_lowercase();
    path.ends_with(".m3u8") || path.contains(".m3u8/")
        || path.ends_with(".mpd") || path.contains(".mpd/")
}

/// Where a new download goes: what the New Download dialog lets you pick.
#[derive(Debug, Clone)]
pub struct DownloadTarget {
    pub destination: PathBuf,
    pub queue_id: Uuid,
    pub category_id: Option<Uuid>,
}

/// The protocol of a [streaming URL](is_streaming_url).
fn streaming_protocol(url: &str) -> fdownly_types::MediaProtocol {
    let path = url.split('?').next().unwrap_or(url).to_lowercase();
    if path.ends_with(".mpd") || path.contains(".mpd/") {
        fdownly_types::MediaProtocol::Dash
    } else {
        fdownly_types::MediaProtocol::Hls
    }
}

/// The desktop supplies this hook only when its distribution permits managed tools.
type FfmpegInstaller = dyn Fn() -> futures::future::BoxFuture<'static, Result<(), String>> + Send + Sync;

/// The main FDownly core instance
#[derive(Clone)]
pub struct FDownlyCore {
    /// Download manager (handles all download logic) - public for advanced access
    pub download_manager: Arc<DownloadManager>,
    ffmpeg_installer: Arc<std::sync::OnceLock<Box<FfmpegInstaller>>>,
    /// Queue manager
    queue_manager: Arc<QueueManager>,
    /// Queue scheduler (runs background task for timed starts/stops)
    scheduler: Arc<QueueScheduler>,
    /// Legacy storage for queues (JSON files) - settings moved to SQLite
    storage: Arc<Storage>,
    /// Application settings (cached from SQLite)
    settings: Arc<RwLock<Settings>>,
    /// Marked each time the settings are saved, from wherever.
    settings_saved: Arc<tokio::sync::watch::Sender<()>>,
    /// Event broadcaster
    event_tx: broadcast::Sender<CoreEvent>,
    /// Active HLS/DASH download tasks (keyed by download UUID).
    /// Aborting one kills all its in-flight segment requests. Whoever takes a
    /// task out decides how it ends: the task itself when it is done, or a
    /// pause, cancel or delete.
    hls_tasks: Arc<RwLock<HashMap<Uuid, stream::StreamTask>>>,
    /// What is starting or waiting to start.
    slots: Arc<slots::Slots>,
    /// Archive extraction tasks, session passwords and policy.
    pub(crate) extraction: Arc<archive::ExtractionManager>,
    /// OS credential store for saved-login and archive passwords (issue #4).
    pub(crate) secrets: Arc<dyn secrets::SecretStore>,
    /// BitTorrent downloads (librqbit, started on first use).
    pub torrents: Arc<torrent::TorrentManager>,
    /// Held while the network adapter in use changes.
    adapter_change: Arc<tokio::sync::Mutex<()>>,
    playing: playback::Pages,
    /// To the task that keeps the statistics.
    statistics: tokio::sync::mpsc::UnboundedSender<statistics::Request>,
}

impl FDownlyCore {
    pub fn set_ffmpeg_installer<F>(&self, install: F)
    where
        F: Fn() -> futures::future::BoxFuture<'static, Result<(), String>> + Send + Sync + 'static,
    {
        let _ = self.ffmpeg_installer.set(Box::new(install));
    }

    /// Create a new FDownlyCore instance
    pub async fn new(data_dir: PathBuf) -> Result<Self, FDownlyError> {
        Self::with_secret_store(data_dir, secrets::default_store()).await
    }

    /// Like [`Self::new`], with a given secret store (tests use an in-memory one).
    pub async fn with_secret_store(data_dir: PathBuf, secrets: Arc<dyn secrets::SecretStore>) -> Result<Self, FDownlyError> {
        Self::with_options(data_dir, secrets, torrent::TorrentConfig::default()).await
    }

    /// Like [`Self::with_secret_store`], with torrent session options (tests
    /// turn DHT and trackers off and point at a local seeder).
    pub async fn with_options(
        data_dir: PathBuf,
        secrets: Arc<dyn secrets::SecretStore>,
        torrent_config: torrent::TorrentConfig,
    ) -> Result<Self, FDownlyError> {
        // Create event channel
        let (event_tx, _) = broadcast::channel(1000);
        
        // Initialize storage (for queues only - settings now in SQLite)
        let storage = Storage::new(data_dir.clone()).await?;
        
        // Initialize download manager (includes SQLite DB)
        let download_manager = Arc::new(DownloadManager::new(data_dir.clone(), event_tx.clone()).await?);
        
        // Load settings from SQLite database (single source of truth)
        let settings = download_manager.db().load_settings().await?;
        debug!("Loaded settings: default_segments={}", settings.default_segments);

        // Apply the temp-storage policy to the manager so downloads write their
        // scratch files to the user's chosen location (see TempStorageSettings).
        download_manager.set_temp_storage(settings.temp_storage.clone()).await;
        download_manager.set_connection_limits(settings.connection_limits);
        download_manager.set_global_speed_limit(settings.global_speed_limit).await;
        
        // Restore downloads from database (resets Downloading → Paused for crash recovery)
        let downloads = download_manager.restore_downloads().await?;
        info!("Restored {} downloads from database", downloads.len());
        
        // Initialize queue manager
        let queues = storage.load_queues().await?;
        let queue_manager = Arc::new(QueueManager::new(queues, event_tx.clone()));
        
        // Initialize scheduler
        let scheduler = Arc::new(QueueScheduler::new(queue_manager.clone()));

        // Extraction tasks (recovers tasks interrupted by an unclean shutdown)
        let (extraction, requeue_extractions) =
            archive::ExtractionManager::load(download_manager.db()).await?;
        
        let download_manager_db_clone = download_manager.db().clone();
        let event_tx_clone = event_tx.clone();
        let (statistics, statistics_requests) = tokio::sync::mpsc::unbounded_channel();
        let core = Self {
            ffmpeg_installer: Default::default(),
            download_manager,
            queue_manager,
            scheduler,
            storage: Arc::new(storage),
            settings: Arc::new(RwLock::new(settings)),
            settings_saved: Arc::new(tokio::sync::watch::channel(()).0),
            event_tx,
            hls_tasks: Arc::new(RwLock::new(HashMap::new())),
            slots: Default::default(),
            extraction: Arc::new(extraction),
            secrets,
            torrents: Arc::new(torrent::TorrentManager::new(
                &data_dir,
                torrent_config,
                download_manager_db_clone,
                event_tx_clone,
            )),
            adapter_change: Default::default(),
            playing: Default::default(),
            statistics,
        };
        core.start_statistics(statistics_requests);
        // Before anything can start: a missing adapter holds everything back.
        core.torrents.set_route(core.download_manager.route()).await;
        if core.missing_adapter().is_some() {
            core.set_blocked(slots::Block::Adapter, true).await?;
        }
        core.watch_adapter();

        // Move passwords saved by older versions out of the database.
        core.spawn_credential_migration();
        
        // Start the scheduler background task
        core.scheduler.start(core.clone()).await;
        
        core.torrents.apply_settings(&core.settings.read().await.torrent);
        tokio::spawn(core.torrents.clone().run_balancer());
        // Torrents that were uploading when the app closed carry on.
        core.resume_seeding_torrents();

        // Start the queue auto-advance listener
        // This watches for download completions/failures and starts the next queued downloads
        core.start_queue_advance_listener();

        // Resume queued extractions and listen for completed downloads (auto-extract)
        core.start_extraction_services(requeue_extractions);
        
        Ok(core)
    }
    
    /// Changes when settings are saved (Settings, an import, ...). Read them
    /// with `get_settings()`.
    pub fn settings_saved(&self) -> tokio::sync::watch::Receiver<()> {
        self.settings_saved.subscribe()
    }

    /// Subscribe to core events
    pub fn subscribe(&self) -> broadcast::Receiver<CoreEvent> {
        self.event_tx.subscribe()
    }
    
    /// Emit an event
    pub fn emit(&self, event: CoreEvent) {
        let _ = self.event_tx.send(event);
    }
    
    // ========================================================================
    // Download Operations
    // ========================================================================
    
    /// Get a unique filename in the destination directory
    /// If file exists or another download is using it, appends (1), (2), etc. until unique
    ///
    /// `exclude` is the download currently *being renamed*, so it is not treated
    /// as a collision with its own existing name.
    async fn get_unique_filename(
        destination: &PathBuf,
        filename: &str,
        db: &DownloadDatabase,
        exclude: Option<Uuid>,
    ) -> String {
        // Get all existing downloads in this destination
        let existing_downloads = db.load_all_downloads().await.unwrap_or_default();
        let existing_filenames: std::collections::HashSet<String> = existing_downloads
            .into_iter()
            .filter(|d| d.destination == *destination && Some(d.id) != exclude)
            .map(|d| d.filename)
            .collect();

        Self::free_name(filename, |name| destination.join(name).exists() || existing_filenames.contains(name))
    }

    /// `filename`, or the first "name (1).ext" that is not taken.
    fn free_name(filename: &str, taken: impl Fn(&str) -> bool) -> String {
        if !taken(filename) {
            return filename.to_string();
        }

        // Split filename into stem and extension. Uses our own splitter rather
        // than `Path::extension`, which reads the `.1` of `app-v1.11.1` as an
        // extension and so produced names like `app-v1.11 (1).1`.
        let (stem, extension) = crate::filename::split_stem_ext(filename);

        // Try incrementing numbers until we find a unique name
        for i in 1..1000 {
            let new_filename = match extension {
                Some(ext) => format!("{} ({}).{}", stem, i, ext),
                None => format!("{} ({})", stem, i),
            };
            if !taken(&new_filename) {
                return new_filename;
            }
        }
        
        // Fallback: add UUID suffix
        let uuid_suffix = Uuid::new_v4().to_string().split('-').next().unwrap_or("").to_string();
        match extension {
            Some(ext) => format!("{}_{}.{}", stem, uuid_suffix, ext),
            None => format!("{}_{}", stem, uuid_suffix),
        }
    }

    /// Resolve a collision-free filename inside `destination`.
    ///
    /// Callers that override a download's name after it has been created (for
    /// example with a filename probed by the UI) should route it through here,
    /// otherwise two downloads can be pointed at the same file. Pass the
    /// download's own id as `exclude` so it does not collide with itself.
    pub async fn unique_filename(
        &self,
        destination: &PathBuf,
        filename: &str,
        exclude: Option<Uuid>,
    ) -> String {
        Self::get_unique_filename(destination, filename, self.download_manager.db(), exclude).await
    }

    /// Add a new download.
    ///
    /// When `auto_start` is true the download begins immediately.
    /// When false, it stays in `Queued` status until the user manually starts it.
    /// Streaming URLs (m3u8/mpd) are transparently redirected to the HLS/DASH pipeline.
    pub async fn add_download(
        &self,
        url: &str,
        destination: PathBuf,
        queue_id: Uuid,
        category_id: Option<Uuid>,
        cookies: Option<String>,
        auto_start: bool,
    ) -> Result<Download, FDownlyError> {
        // Safety net: redirect streaming URLs to the HLS/DASH pipeline.
        if is_streaming_url(url) {
            info!("[add_download] Intercepted streaming URL → HLS pipeline");
            let target = DownloadTarget { destination, queue_id, category_id };
            return self.download_hls_stream(url, target, None, None, None, cookies, None, auto_start).await;
        }

        // Validate URL
        let parsed_url = url::Url::parse(url)
            .map_err(|_| FDownlyError::InvalidUrl(url.to_string()))?;

        // Start from the URL's own path segment.
        let mut filename = crate::filename::filename_from_url(&parsed_url)
            .unwrap_or_else(|| crate::filename::DEFAULT_FILENAME.to_string());

        // A segment with no extension means the URL is not naming the file —
        // `codeload.github.com/owner/repo/zip/refs/heads/main` is `main`, while
        // the server's Content-Disposition says `repo-main.zip`. Ask before
        // committing to a name; the probe also covers Content-Type. Callers that
        // already know the name (the New Download dialog) overwrite it anyway,
        // so this only costs a request on the path that would otherwise be wrong.
        if crate::filename::split_stem_ext(&filename).1.is_none() {
            match self.download_manager.probe_url(&parsed_url, cookies.as_deref(), None).await {
                Ok(probed) if !probed.filename.trim().is_empty() => {
                    if probed.filename != filename {
                        info!(
                            "[add_download] Resolved filename '{}' → '{}' from response headers",
                            filename, probed.filename
                        );
                    }
                    filename = probed.filename;
                }
                Ok(_) => {}
                Err(e) => {
                    // Not fatal: an unreachable or auth-walled URL still gets the
                    // URL-derived name, exactly as before.
                    debug!(
                        "[add_download] Could not probe '{}' for a better filename ({}), keeping '{}'",
                        url, e, filename
                    );
                }
            }
        }

        let unique_filename =
            Self::get_unique_filename(&destination, &filename, self.download_manager.db(), None).await;

        let mut download = Download::new(url.to_string(), destination, queue_id);
        download.category_id = category_id;
        download.filename = unique_filename;
        download.size = None;
        download.final_url = None;
        download.status = DownloadStatus::Queued;
        download.cookies = cookies;

        self.download_manager.db().upsert_download(&download).await?;
        self.emit(CoreEvent::DownloadAdded { download: download.clone() });

        if auto_start {
            let core = self.clone();
            let id = download.id;
            tokio::spawn(async move {
                if let Err(e) = core.resume_download(id).await {
                    tracing::warn!("Failed to auto-start download: {}", e);
                }
            });
        }

        Ok(download)
    }

    /// Use what the caller already found out about a download that has not
    /// started: the name (made safe and unique), size and final address.
    pub async fn apply_probed_info(
        &self,
        id: Uuid,
        filename: Option<&str>,
        size: Option<u64>,
        final_url: Option<&str>,
    ) -> Result<Download, FDownlyError> {
        let download = self.get_download(id).await?;
        let filename = match filename.and_then(filename::sanitize_filename) {
            Some(name) => Some(self.unique_filename(&download.destination, &name, Some(id)).await),
            None => None,
        };
        self.download_manager.db().set_probed(id, filename.as_deref(), size, final_url).await?;
        let download = self.get_download(id).await?;
        self.emit(CoreEvent::DownloadUpdated { download: download.clone() });
        Ok(download)
    }

    /// Send `referrer` with the requests of a download that has not started.
    pub async fn set_download_referrer(&self, id: Uuid, referrer: &str) -> Result<Download, FDownlyError> {
        self.download_manager.db().set_referrer(id, referrer).await?;
        self.get_download(id).await
    }

    /// Move a finished file to another folder. One with the same name there
    /// is kept: the moved file gets a free name.
    pub async fn move_file(&self, id: Uuid, destination: PathBuf) -> Result<Download, FDownlyError> {
        self.relocate(id, Some(destination), None).await
    }

    /// Rename a download's file (a multi-file torrent's folder).
    pub async fn rename_download(&self, id: Uuid, name: &str) -> Result<Download, FDownlyError> {
        self.relocate(id, None, Some(name)).await
    }

    /// Move a download to `destination` and/or give it a new `name`, keeping
    /// it in the list. Finished downloads, and torrents in any state: a torrent
    /// that is sharing or downloading leaves the session while its files move
    /// and starts again at the new place. A new name that is taken is refused;
    /// a move alone gives the file a free name, as [`Self::unique_filename`].
    pub async fn relocate(&self, id: Uuid, destination: Option<PathBuf>, name: Option<&str>) -> Result<Download, FDownlyError> {
        let download = self.get_download(id).await?;
        let is_torrent = download.torrent.is_some();
        if !is_torrent && download.status != DownloadStatus::Completed {
            return Err(FDownlyError::InvalidOperation("Only finished downloads can be renamed or moved".into()));
        }
        let single = relocate::single_file_torrent(&download).map(|(_, path)| path.to_string());
        let destination = destination.unwrap_or_else(|| download.destination.clone());
        // The file's (a multi-file torrent's folder's) name on disk, now and after.
        let current = relocate::name_on_disk(&download).to_string();
        let source = download.destination.join(&current);
        let same_folder = destination == download.destination;
        let disk_name = match name {
            Some(raw) => {
                let name = relocate::checked_name(raw)?;
                // Only the letter case changes: the "existing" file is this one.
                let case_only = same_folder && name.to_lowercase() == current.to_lowercase();
                if name != current && !case_only && self.unique_filename(&destination, &name, Some(id)).await != name {
                    return Err(FDownlyError::InvalidOperation(format!("\"{name}\" already exists in this folder")));
                }
                name
            }
            None if same_folder => current.clone(),
            None => self.unique_filename(&destination, &current, Some(id)).await,
        };
        if same_folder && disk_name == current && disk_name == download.filename {
            return Ok(download);
        }
        let target = destination.join(&disk_name);
        if target.exists() && !relocate::same_entry(&source, &target) {
            return Err(FDownlyError::InvalidOperation(format!("\"{disk_name}\" already exists in this folder")));
        }
        if !source.exists() && download.status == DownloadStatus::Completed {
            let error = format!("Source file not found: {}", source.display());
            return Err(std::io::Error::new(std::io::ErrorKind::NotFound, error).into());
        }

        // librqbit keeps its files open: take the torrent out while they move.
        let was_running = is_torrent && self.torrents.suspend(id).await?;
        if source.exists() {
            let (from, to) = (source.clone(), target.clone());
            let moved = tokio::task::spawn_blocking(move || relocate::move_path(&from, &to))
                .await
                .map_err(|e| FDownlyError::InvalidOperation(e.to_string()))
                .and_then(|r| r.map_err(FDownlyError::from));
            if let Err(e) = moved {
                if was_running {
                    if let Err(restart) = self.torrents.start(download.clone()).await {
                        tracing::warn!("Torrent {} did not start again after a failed move: {}", id, restart);
                    }
                }
                return Err(e);
            }
        }
        // else: an unfinished torrent with nothing written yet.

        let db = self.download_manager.db();
        db.set_destination(id, &destination).await?;
        db.set_filename(id, &disk_name).await?;
        if let Some(path) = &single {
            // Read again: the stopped torrent saved its counters.
            let mut torrent = self.get_download(id).await?.torrent;
            if let Some(t) = torrent.as_mut() {
                t.file_name = (disk_name != *path).then(|| disk_name.clone());
            }
            db.set_torrent(id, torrent.as_ref()).await?;
        }
        let download = self.get_download(id).await?;
        info!("Moved download {} to {:?}", id, target);
        self.emit(CoreEvent::DownloadUpdated { download: download.clone() });

        if was_running {
            if let Err(e) = self.torrents.start(download.clone()).await {
                // Back to a stopped state the user can resume.
                let _ = self.torrents.pause(id).await;
                return Err(FDownlyError::InvalidOperation(format!(
                    "The files were moved, but the torrent could not start again: {e}"
                )));
            }
        }
        self.get_download(id).await
    }

    /// One format of a video page, started now ([`Self::add_video`]).
    pub async fn add_social_download(
        &self,
        page: &str,
        format_id: &str,
        destination: PathBuf,
        queue_id: Uuid,
    ) -> Result<Vec<Download>, FDownlyError> {
        self.add_video(page, &[format_id.to_string()], destination, queue_id, true).await
    }

    /// Convenience alias — adds a download without starting it.
    pub async fn add_download_queued(
        &self,
        url: &str,
        destination: PathBuf,
        queue_id: Uuid,
        category_id: Option<Uuid>,
        cookies: Option<String>,
    ) -> Result<Download, FDownlyError> {
        self.add_download(url, destination, queue_id, category_id, cookies, false).await
    }
    
    /// Get a download by ID
    pub async fn get_download(&self, id: Uuid) -> Result<Download, FDownlyError> {
        self.download_manager.db().load_download(id).await?
            .ok_or(FDownlyError::NotFound(id))
    }
    
    /// Get all downloads
    pub async fn get_all_downloads(&self) -> Result<Vec<Download>, FDownlyError> {
        self.download_manager.db().load_all_downloads().await
    }
    
    /// Pause a download (works for both regular and HLS/DASH downloads)
    pub async fn pause_download(&self, id: Uuid) -> Result<(), FDownlyError> {
        self.stop_waiting(id).await;
        if let Ok(dl) = self.get_download(id).await {
            if dl.torrent.is_some() {
                return self.torrents.pause(id).await;
            }
        }
        // Check if this is an active HLS streaming download
        if self.stop_stream(id).await {
            info!("Paused HLS download {} — aborted all segment tasks", id);
            self.download_manager.db().update_download_status(id, DownloadStatus::Paused, None).await?;
            self.emit(CoreEvent::DownloadStatusChanged {
                id,
                status: DownloadStatus::Paused,
                error: None,
            });
            return Ok(());
        }
        // Not an active HLS task — might be a paused HLS download or regular download.
        if let Ok(dl) = self.get_download(id).await {
            if is_streaming_url(&dl.url) {
                // Already paused or no active task — just ensure DB is Paused
                self.download_manager.db().update_download_status(id, DownloadStatus::Paused, None).await?;
                self.emit(CoreEvent::DownloadStatusChanged {
                    id,
                    status: DownloadStatus::Paused,
                    error: None,
                });
                return Ok(());
            }
        }
        // Regular download — delegate to manager
        self.download_manager.pause(id).await?;
        Ok(())
    }
    
    /// Resume a download
    pub async fn resume_download(&self, id: Uuid) -> Result<(), FDownlyError> {
        self.start_download(id, None).await
    }

    /// Downloads this process is transferring now, finished torrents that are
    /// still sharing included.
    pub async fn transferring_ids(&self) -> Vec<Uuid> {
        let mut ids = self.download_manager.active_ids().await;
        ids.extend(self.hls_tasks.read().await.keys());
        ids.extend(self.torrents.running_ids().await);
        ids
    }

    /// Start or resume a download, whatever else is running. Use
    /// [`Self::start_download`], which keeps to the limits.
    async fn start_now(&self, id: Uuid, connections: Option<u32>) -> Result<(), FDownlyError> {
        let download = self.look_up_before_start(id).await?;

        if download.torrent.is_some() {
            return self.torrents.start(download).await;
        }

        // ── Streaming URL guard ─────────────────────────────────────────
        if is_streaming_url(&download.url) {
            if self.hls_tasks.read().await.contains_key(&id) {
                debug!("[resume] HLS {} already active, skipping", id);
                return Ok(());
            }

            info!("[resume] Routing streaming download to HLS pipeline");
            let resume = |d: Download| async move {
                self.download_hls_stream_with_id(
                    StreamRecord::Existing(id),
                    &d.url,
                    None,
                    Some(d.filename.clone()),
                    None, // page_title lost on resume, but filename is already set
                    d.cookies.clone(),
                    None,
                    true, // auto_start: resume always starts immediately
                )
                .await
            };
            return match resume(download.clone()).await {
                // A live stream is over, or only its address is.
                Err(e) if recording::is_gone(&e) && self.has_recording(&download) => {
                    if self.renew_live(id).await.is_some() {
                        resume(self.get_download(id).await?).await?;
                        return Ok(());
                    }
                    self.finish_recording_now(download).await
                }
                other => other.map(drop),
            };
        }
        // ── End streaming guard ─────────────────────────────────────────
        
        // Get queue for speed limit lookup
        let queue = self.queue_manager.get_queue(download.queue_id).await;
        let effective_speed_limit = download.speed_limit
            .or_else(|| queue.as_ref().and_then(|q| q.speed_limit));

        let settings = self.settings.read().await;
        let segment_count = if !download.segments.is_empty() {
            download.segments.len() as u32
        } else {
            let by_rule = self.download_manager.client().ok().and_then(|c| c.connections(&download.url));
            connections.or(by_rule).unwrap_or(settings.default_segments)
        };
        let max_retries = settings.max_retries;
        let retry_delay_secs = settings.retry_delay_seconds;
        drop(settings);

        debug!(
            "[resume] id={} speed={:?} segments={} retries={}",
            id, effective_speed_limit, segment_count, max_retries
        );
        
        // Look up saved credentials for this URL
        let credentials = self.find_credentials_for_download(&download.url).await;
        
        // Note: manager.resume() already emits DownloadStatusChanged event
        self.download_manager.resume(id, effective_speed_limit, segment_count, max_retries, retry_delay_secs, credentials).await?;
        
        Ok(())
    }
    
    /// Cancel a download (works for both regular and HLS/DASH downloads)
    pub async fn cancel_download(&self, id: Uuid) -> Result<(), FDownlyError> {
        self.stop_waiting(id).await;
        if let Ok(dl) = self.get_download(id).await {
            if dl.torrent.is_some() {
                self.torrents.remove(&dl, recycle::FileRemoval::Keep).await?;
                let status = if dl.status == DownloadStatus::Completed { DownloadStatus::Completed } else { DownloadStatus::Cancelled };
                self.download_manager.db().update_download_status(id, status, None).await?;
                self.emit(CoreEvent::DownloadStatusChanged { id, status, error: None });
                return Ok(());
            }
        }
        // Check if there's an active HLS task — abort it forcefully
        if self.stop_stream(id).await {
            info!("Cancelled HLS download {} — aborted all segment tasks", id);
            self.download_manager.db().update_download_status(id, DownloadStatus::Cancelled, None).await?;
            self.emit(CoreEvent::DownloadStatusChanged {
                id,
                status: DownloadStatus::Cancelled,
                error: None,
            });
            return Ok(());
        }

        // No active task — might be paused. Check if it's a streaming URL.
        if let Ok(dl) = self.get_download(id).await {
            if is_streaming_url(&dl.url) {
                self.download_manager.db().update_download_status(id, DownloadStatus::Cancelled, None).await?;
                self.emit(CoreEvent::DownloadStatusChanged {
                    id,
                    status: DownloadStatus::Cancelled,
                    error: None,
                });
                return Ok(());
            }
        }

        // Regular download — delegate to manager
        self.download_manager.cancel(id).await?;
        Ok(())
    }
    
    /// Retry a failed download
    /// This continues from existing progress when possible, rather than starting over
    pub async fn retry_download(&self, id: Uuid) -> Result<(), FDownlyError> {
        if !self.download_manager.wait_until_stopped(id).await? {
            return Ok(());
        }
        let mut download = self.get_download(id).await?;

        if download.torrent.is_some() {
            download.error = None;
            download.retry_count += 1;
            self.download_manager.db().upsert_download(&download).await?;
            return self.start_download(id, None).await;
        }
        Self::forget_media_links(&mut download);
        if is_streaming_url(&download.url) {
            info!("[retry] Routing streaming download to HLS pipeline");
            return self.start_download(id, None).await;
        }
        
        // Check if we can resume from existing segments
        let has_usable_segments = !download.segments.is_empty() 
            && download.segments.iter().any(|s| s.downloaded > 0);
        
        if has_usable_segments {
            // Continue from existing progress - just reset status and error
            info!("Retrying download {} with existing segments ({})", id, download.segments.len());
            download.status = DownloadStatus::Queued;
            download.error = None;
            download.retry_count += 1;
            // Keep segments and downloaded bytes intact!
        } else {
            // No usable segments, start fresh
            info!("Retrying download {} from scratch (no existing progress)", id);
            download.status = DownloadStatus::Queued;
            download.downloaded = 0;
            download.error = None;
            download.retry_count += 1;
            download.segments.clear();
        }
        
        // Save to DB
        self.download_manager.db().upsert_download(&download).await?;
        
        // Emit update event
        self.emit(CoreEvent::DownloadUpdated {
            download: download.clone(),
        });
        
        self.start_download(id, None).await
    }
    
    /// Remove a download from the list. With `delete_file`, its file goes to the
    /// Recycle Bin (or is deleted, as `delete_permanently` says); when it cannot,
    /// the download stays.
    pub async fn delete_download(&self, id: Uuid, delete_file: bool) -> Result<(), FDownlyError> {
        self.stop_waiting(id).await;
        let files = recycle::FileRemoval::new(delete_file, self.settings.read().await.delete_permanently);
        let result = self.delete_now(id, files).await;
        self.slots_changed();
        result
    }

    async fn delete_now(&self, id: Uuid, files: recycle::FileRemoval) -> Result<(), FDownlyError> {
        if let Ok(dl) = self.get_download(id).await {
            if dl.torrent.is_some() {
                self.torrents.remove(&dl, files).await?;
                self.download_manager.db().delete_download(id).await?;
                self.emit(CoreEvent::DownloadRemoved { id });
                return Ok(());
            }
            self.discard_stream(&dl).await;
        }
        self.download_manager.delete(id, files).await
    }

    // ========================================================================
    // Torrents
    // ========================================================================

    /// List what a magnet link or .torrent file contains, without downloading.
    pub async fn inspect_torrent(&self, source: torrent::TorrentSource) -> Result<TorrentPreview, FDownlyError> {
        self.torrents.inspect(source).await
    }

    /// Add a torrent read by [`Self::inspect_torrent`]. `selected` holds file
    /// indexes; empty means every file. `magnet` is the link when it came
    /// from one (a .torrent file gets a link built from its info hash).
    pub async fn add_torrent(
        &self,
        preview: &TorrentPreview,
        selected: &[usize],
        magnet: Option<String>,
        destination: PathBuf,
        queue_id: Uuid,
        category_id: Option<Uuid>,
        auto_start: bool,
    ) -> Result<Download, FDownlyError> {
        let all = self.get_all_downloads().await?;
        if let Some(existing) = all.iter().find(|d| {
            d.torrent.as_ref().map(|t| t.info_hash == preview.info_hash).unwrap_or(false)
        }) {
            return Err(FDownlyError::AlreadyExists(existing.id));
        }
        self.torrents.save_metadata(&preview.info_hash).await?;
        let magnet = magnet.unwrap_or_else(|| torrent::magnet_for(&preview.info_hash, &preview.name));
        let mut download = torrent::new_torrent_download(preview, selected, destination, queue_id, magnet);
        download.category_id = category_id;
        // Same folder name as an existing download: pick a free one.
        download.filename =
            Self::get_unique_filename(&download.destination, &download.filename, self.download_manager.db(), None).await;
        self.download_manager.db().upsert_download(&download).await?;
        self.download_manager.db().set_torrent(download.id, download.torrent.as_ref()).await?;
        self.emit(CoreEvent::DownloadAdded { download: download.clone() });
        if auto_start {
            let core = self.clone();
            let id = download.id;
            tokio::spawn(async move {
                if let Err(e) = core.resume_download(id).await {
                    tracing::warn!("Failed to start torrent: {}", e);
                }
            });
        }
        Ok(download)
    }

    /// Trackers and connected peers of a torrent download.
    pub async fn torrent_details(&self, id: Uuid) -> Result<torrent::TorrentDetails, FDownlyError> {
        let download = self.get_download(id).await?;
        if download.torrent.is_none() {
            return Err(FDownlyError::InvalidOperation("Not a torrent".into()));
        }
        Ok(self.torrents.details(&download).await)
    }

    fn resume_seeding_torrents(&self) {
        let core = self.clone();
        tokio::spawn(async move {
            let Ok(all) = core.get_all_downloads().await else { return };
            for d in all {
                if d.status == DownloadStatus::Completed && d.torrent.as_ref().map(|t| t.seeding).unwrap_or(false) {
                    let id = d.id;
                    if let Err(e) = core.torrents.start(d).await {
                        tracing::warn!("Could not resume seeding torrent {}: {}", id, e);
                    }
                }
            }
            // Torrents left waiting for a sharing slot take any that are free.
            core.torrents.balance_sharing().await;
        });
    }
    
    /// Update download speed limit
    /// `speed_limit` - None means use queue limit, Some(0) is treated as unlimited, Some(x) is x bytes/sec
    pub async fn update_download_speed_limit(
        &self,
        id: Uuid,
        speed_limit: Option<u64>,
    ) -> Result<(), FDownlyError> {
        // Get download to find its queue
        let download = self.get_download(id).await?;
        
        // Calculate effective limit for active downloads:
        // - If speed_limit is Some(value), use that value
        // - If speed_limit is None, use queue's speed limit (or unlimited if queue has none)
        let effective_limit = if speed_limit.is_some() {
            speed_limit
        } else {
            self.queue_manager.get_queue(download.queue_id).await
                .and_then(|q| q.speed_limit)
        };
        
        // The manager stores the raw speed_limit but uses effective_limit for active downloads
        self.download_manager.update_speed_limit_with_effective(id, speed_limit, effective_limit).await
    }
    
    /// Update download status (internal)
    pub async fn update_download_status(
        &self,
        id: Uuid,
        status: DownloadStatus,
        error: Option<String>,
    ) -> Result<(), FDownlyError> {
        self.download_manager.db().update_download_status(id, status, error.clone()).await?;
        self.emit(CoreEvent::DownloadStatusChanged { id, status, error });
        Ok(())
    }
    
    // ========================================================================
    // Queue Operations
    // ========================================================================
    
    /// Get all queues
    pub async fn get_queues(&self) -> Vec<Queue> {
        self.queue_manager.get_all_queues().await
    }
    
    /// Create a new queue
    pub async fn create_queue(&self, name: &str, options: QueueOptions) -> Result<Queue, FDownlyError> {
        let queue = self.queue_manager.create_queue(name, options).await?;
        self.storage.save_queue(&queue).await?;
        Ok(queue)
    }
    
    /// Update a queue
    pub async fn update_queue(&self, id: Uuid, options: QueueOptions) -> Result<Queue, FDownlyError> {
        let queue = self.queue_manager.update_queue(id, options).await?;
        self.storage.save_queue(&queue).await?;
        
        // Update speed limits for all active downloads in this queue that use queue limit
        let downloads = self.download_manager.db().get_downloads_by_queue(id).await?;
        for download in &downloads {
            // Only update if download has no override (uses queue limit)
            if download.speed_limit.is_none() && self.download_manager.is_active(download.id).await {
                // Update the effective limit for this active download
                let effective_limit = queue.speed_limit;
                self.download_manager.update_speed_limit_with_effective(
                    download.id, 
                    None,  // Keep the download's stored value as None
                    effective_limit,
                ).await?;
            }
        }
        
        // A higher limit makes room for more.
        self.slots_changed();
        
        Ok(queue)
    }
    
    /// Delete a queue
    pub async fn delete_queue(&self, id: Uuid) -> Result<(), FDownlyError> {
        // Don't allow deleting default queue
        if id == Uuid::nil() {
            return Err(FDownlyError::InvalidOperation(
                "Cannot delete default queue".to_string(),
            ));
        }
        
        // Move downloads to default queue
        let ids: Vec<Uuid> = self
            .download_manager
            .db()
            .get_downloads_by_queue(id)
            .await?
            .into_iter()
            .map(|d| d.id)
            .collect();
        self.download_manager.db().set_download_queue(&ids, Uuid::nil()).await?;
        
        // Delete queue
        self.queue_manager.delete_queue(id).await?;
        self.storage.delete_queue(id).await?;
        
        Ok(())
    }
    
    /// Stop a queue
    pub async fn stop_queue(&self, id: Uuid) -> Result<(), FDownlyError> {
        self.queue_manager.stop_queue(id).await?;
        self.forget_network_queue(id).await;
        
        // Pause all downloads in this queue
        let downloads = self.download_manager.db().get_downloads_by_queue(id).await?;
        for download in downloads {
            if download.status == DownloadStatus::Downloading {
                self.pause_download(download.id).await?;
            }
        }
        
        Ok(())
    }
    
    /// Get time until next scheduled start for a queue (in seconds)
    pub fn get_time_until_next_start(&self, queue: &Queue) -> Option<u64> {
        time_until_next_start(queue).map(|d| d.as_secs())
    }
    
    // ========================================================================
    // Bulk Operations
    // ========================================================================
    
    /// Probe multiple URLs
    pub async fn probe_links(&self, urls: Vec<String>) -> Vec<LinkInfo> {
        let mut results = Vec::new();
        for url in urls {
            results.push(self.probe_link(&url, None, None).await);
        }
        results
    }

    /// Probe one URL, with the cookies and referrer its browser has for it.
    pub async fn probe_link(&self, url: &str, cookies: Option<&str>, referrer: Option<&str>) -> LinkInfo {
        let probed = match url::Url::parse(url) {
            Ok(parsed) => {
                self.download_manager.probe_url(&parsed, cookies, referrer).await.map_err(|e| e.to_string())
            }
            Err(_) => Err("Invalid URL".to_string()),
        };
        probed.unwrap_or_else(|error| LinkInfo {
            url: url.to_string(),
            final_url: None,
            filename: "unknown".to_string(),
            size: None,
            content_type: None,
            resumable: false,
            requires_auth: false,
            error: Some(error),
        })
    }

    /// Whether FDownly gets the file for a link the browser is downloading.
    ///
    /// Asked before the browser's download is given up. Some links work only
    /// in the browser: the request was a POST, the link worked once, or the
    /// site accepts only the browser's own session. Those answer with a web
    /// page or a refusal. `true` when the answer says nothing about the link
    /// (busy server, no connection): the download retries those.
    pub async fn can_fetch(&self, url: &str, cookies: Option<&str>, referrer: Option<&str>) -> bool {
        const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(8);
        if !url.starts_with("http") {
            return true;
        }
        if let Some(link) = share::ShareLink::parse(url) {
            return link.is_ok();
        }
        let Ok(client) = self.download_manager.client().map(|c| c.for_site(url)) else { return true };
        let mut request = client.get(url).header(reqwest::header::RANGE, "bytes=0-0").timeout(TIMEOUT);
        if let Some(cookies) = cookies {
            request = request.header(reqwest::header::COOKIE, cookies);
        }
        if let Some(referrer) = referrer {
            request = request.header(reqwest::header::REFERER, referrer);
        }
        if let Some((username, password)) = self.find_credentials_for_download(url).await {
            request = request.basic_auth(&username, Some(&password));
        }
        match request.send().await {
            Ok(response) => {
                let status = response.status();
                let refused = status.is_client_error() && !matches!(status.as_u16(), 408 | 416 | 429);
                !(refused || status.is_success() && engine::http_client::is_web_page(response.headers()))
            }
            Err(_) => true,
        }
    }
    
    /// Move downloads to a different queue
    pub async fn move_downloads(&self, ids: Vec<Uuid>, queue_id: Uuid) -> Result<(), FDownlyError> {
        // Verify queue exists
        if self.queue_manager.get_queue(queue_id).await.is_none() {
            return Err(FDownlyError::NotFound(queue_id));
        }
        
        // Get new queue speed limit
        let new_queue_limit = self.queue_manager.get_queue(queue_id).await
            .and_then(|q| q.speed_limit);
        
        // Update downloads
        // Queue membership is written separately: upserts never change queue_id.
        self.download_manager.db().set_download_queue(&ids, queue_id).await?;
        for id in ids {
            // Clear the download's speed limit override so it uses the new queue's limit
            self.download_manager.update_speed_limit_with_effective(id, None, new_queue_limit).await?;
        }
        
        Ok(())
    }
    
    /// Pause all downloads. Running queues stop, or they would start the next.
    pub async fn pause_all_downloads(&self) -> Result<(), FDownlyError> {
        for queue in self.queue_manager.running_queues().await {
            self.queue_manager.stop_queue(queue).await?;
        }
        for id in self.stop_all_waiting().await {
            self.update_download_status(id, DownloadStatus::Paused, None).await?;
        }
        let streams: Vec<Uuid> = self.hls_tasks.read().await.keys().copied().collect();
        for id in streams {
            self.pause_download(id).await?;
        }
        for id in self.torrents.running_ids().await {
            if let Ok(dl) = self.get_download(id).await {
                if dl.status == DownloadStatus::Downloading {
                    let _ = self.torrents.pause(id).await;
                }
            }
        }
        self.download_manager.pause_all().await
    }
    
    // ========================================================================
    // Settings
    // ========================================================================
    
    /// Get settings
    pub async fn get_settings(&self) -> Settings {
        self.settings.read().await.clone()
    }
    
    /// Update settings (saves to SQLite)
    pub async fn update_settings(&self, mut settings: Settings) -> Result<(), FDownlyError> {
        debug!("Updating settings: default_segments={}", settings.default_segments);
        // Checked before saving, so an unusable proxy or site rule is refused.
        engine::normalize_rules(&mut settings.site_rules)?;
        let client_changed = {
            let current = self.settings.read().await;
            settings.proxy != current.proxy || settings.site_rules != current.site_rules
        };
        settings.network_adapter = settings.network_adapter.take().filter(|name| !name.is_empty());
        if client_changed {
            // Whatever the adapter is doing: settings can be saved without it.
            engine::SiteClient::new(&settings, &network::Route::Any)?;
        }
        // Save to SQLite database (single source of truth)
        self.download_manager.db().save_settings(&settings).await?;
        if client_changed {
            let _one = self.adapter_change.lock().await;
            let route = self.download_manager.route();
            let client = engine::SiteClient::new(&settings, &route);
            self.download_manager.set_client(route, client);
        }
        // Propagate the temp-storage policy so subsequent downloads honor it.
        self.download_manager.set_temp_storage(settings.temp_storage.clone()).await;
        self.download_manager.set_connection_limits(settings.connection_limits);
        let limit_changed = self.settings.read().await.global_speed_limit != settings.global_speed_limit;
        self.torrents.apply_settings(&settings.torrent);
        // A changed "max torrents sharing at once" starts or parks sharing.
        self.torrents.request_balance();
        // Update in-memory cache
        *self.settings.write().await = settings;
        self.check_adapter().await?;
        self.settings_saved.send_replace(());
        self.apply_saved_limit(limit_changed).await;
        self.slots_changed();
        Ok(())
    }
    
    // ========================================================================
    // HLS / DASH Streaming Download
    // ========================================================================

    /// Download an HLS stream by fetching all segments and concatenating them.
    ///
    /// When `auto_start` is true, downloading begins immediately.
    /// When false, the record is created in `Queued` status and no segment work starts.
    pub async fn download_hls_stream(
        &self,
        master_url: &str,
        target: DownloadTarget,
        variant_index: Option<usize>,
        filename: Option<String>,
        page_title: Option<String>,
        cookies: Option<String>,
        referrer: Option<String>,
        auto_start: bool,
    ) -> Result<Download, FDownlyError> {
        self.add_stream_in_slot(auto_start, |start| {
            self.download_hls_stream_with_id(
                StreamRecord::New(target),
                master_url,
                variant_index,
                filename,
                page_title,
                cookies,
                referrer,
                start,
            )
        })
        .await
    }

    /// Core HLS/DASH download implementation.
    ///
    /// Resume and retry reuse the existing download record.
    /// When `auto_start` is false, returns after creating the record with
    /// `Queued` status — no segments are downloaded.
    async fn download_hls_stream_with_id(
        &self,
        record: StreamRecord,
        master_url: &str,
        variant_index: Option<usize>,
        filename: Option<String>,
        page_title: Option<String>,
        cookies: Option<String>,
        referrer: Option<String>,
        auto_start: bool,
    ) -> Result<Download, FDownlyError> {
        use crate::media::MediaResolver;

        // Resume and retry continue with the quality and referrer of the start.
        let saved = match record {
            StreamRecord::Existing(id) => self.download_manager.db().load_stream_choice(id).await?,
            StreamRecord::New(_) => None,
        };
        let is_new = matches!(record, StreamRecord::New(_));
        let referrer = referrer.or_else(|| saved.as_ref().and_then(|s| s.referrer.clone()));

        // Filter out manifest-like filenames — they're not meaningful names.
        // The extension often sends the manifest filename ("master.m3u8") which is useless.
        // Also filter old bad filenames like "master.ts" from DB records.
        let filename = filename.and_then(|f| {
            let lower = f.to_lowercase();
            let stem = lower
                .trim_end_matches(".ts")
                .trim_end_matches(".mp4")
                .trim_end_matches(".m3u8")
                .trim_end_matches(".mpd");
            if lower.ends_with(".m3u8") || lower.ends_with(".mpd")
                || stem == "master" || stem == "index" || stem == "playlist"
                || stem == "video" || stem.is_empty()
            {
                None
            } else {
                Some(f)
            }
        });

        // 1. Build a DetectedMedia struct so the resolver can work
        let detected = fdownly_types::DetectedMedia {
            id: Uuid::new_v4().to_string(),
            page_url: referrer.clone().unwrap_or_default(),
            page_title: page_title.clone(),
            master_url: master_url.to_string(),
            protocol: streaming_protocol(master_url),
            variants: vec![],
            mime_type: None,
            filename: filename.clone(),
            duration: None,
            thumbnail: None,
            cookies: cookies.clone(),
            referrer: referrer.clone(),
        };

        // 2. Resolve variants from the m3u8
        let http_client = self.download_manager.client()?.for_site(master_url);
        let resolver = MediaResolver::new(http_client.clone());
        let variants = resolver.resolve(&detected).await?;

        if variants.is_empty() {
            return Err(FDownlyError::InvalidOperation(
                "No variants found in the stream".to_string(),
            ));
        }

        // Pick the quality already started, the requested one, or the best (index 0)
        let chosen = match (&saved, variant_index) {
            (Some(saved), _) => saved.find(&variants).ok_or_else(|| {
                FDownlyError::InvalidOperation(format!(
                    "This video is no longer offered in {}. Add it again to download another quality.",
                    saved.variant.label
                ))
            })?,
            (None, Some(idx)) => variants.get(idx).unwrap_or(&variants[0]),
            (None, None) => &variants[0],
        };
        let choice = StreamChoice { variant: chosen.clone(), referrer: referrer.clone() };

        info!(
            "[HLS] {} variants, chose: {}",
            variants.len(),
            chosen.label,
        );

        // 3. Get segment URLs for the chosen variant
        let source = resolver.get_source(&detected, chosen).await?;

        if !source.live && source.tracks.iter().any(|t| t.is_empty()) {
            return Err(FDownlyError::InvalidOperation(
                "No segments found in the stream".to_string(),
            ));
        }
        if source.tracks.len() > 1 && self.get_settings().await.auto_install_tools
            && dependencies::find_tool("ffmpeg").is_none()
        {
            if let Some(install) = self.ffmpeg_installer.get() {
                install().await.map_err(FDownlyError::Unknown)?;
            }
        }
        stream::check_tools(&source).await?;

        // 4. Determine output filename — prefer provided filename > page_title > URL-derived
        // Build a quality suffix from the chosen variant label (e.g. " [720p]")
        let quality_suffix = if !chosen.label.is_empty()
            && chosen.label.to_lowercase() != "default"
            && chosen.label.to_lowercase() != "unknown"
        {
            format!(" [{}]", chosen.label)
        } else {
            String::new()
        };

        let out_filename = filename.unwrap_or_else(|| {
            if let Some(ref title) = page_title {
                // Sanitize page title: remove illegal filename characters
                let sanitized: String = title
                    .chars()
                    .map(|c| if "/\\:*?\"<>|".contains(c) { '_' } else { c })
                    .collect();
                let sanitized = sanitized.trim().to_string();
                if !sanitized.is_empty() && sanitized.len() <= 200 {
                    return format!("{}{}.ts", sanitized, quality_suffix);
                }
            }
            // Fallback: derive a meaningful name from the URL path
            // e.g. https://cdn.example.com/hls/.../720P_4000K_12345.mp4/master.m3u8
            //   → walk backwards through path segments to find something meaningful
            if let Ok(u) = url::Url::parse(master_url) {
                if let Some(segments) = u.path_segments() {
                    let parts: Vec<&str> = segments.collect();
                    // Walk backwards: skip manifest names like "master.m3u8", "index.m3u8"
                    for &seg in parts.iter().rev() {
                        let lower = seg.to_lowercase();
                        if lower.ends_with(".m3u8") || lower.ends_with(".mpd")
                            || lower == "hls" || lower == "dash" || seg.is_empty()
                        {
                            continue;
                        }
                        // Found a non-manifest segment — use it
                        let name = seg.to_string();
                        if name.ends_with(".mp4") || name.ends_with(".ts") {
                            return name;
                        }
                        return format!("{}.ts", name);
                    }
                }
            }
            "video.ts".to_string()
        });

        // Ensure .ts extension for concatenated HLS segments
        let out_filename = if !out_filename.ends_with(".ts") && !out_filename.ends_with(".mp4") {
            format!("{}.ts", out_filename.trim_end_matches(".m3u8"))
        } else {
            out_filename
        };

        // DASH is never a transport stream.
        let out_filename = if source.extension == "ts" {
            out_filename
        } else {
            format!("{}.{}", out_filename.trim_end_matches(".ts").trim_end_matches(".mp4"), source.extension)
        };

        // 5. Reuse existing download record, or create a new one
        let initial_status = if auto_start { DownloadStatus::Downloading } else { DownloadStatus::Queued };

        let mut recording = source.live;
        let download = match record {
            StreamRecord::Existing(id) => {
                let mut dl = self.get_download(id).await?;
                tokio::fs::create_dir_all(&dl.destination).await?;
                // If the existing filename is a bad manifest-derived name,
                // upgrade it to the newly computed good filename.
                let fname_lower = dl.filename.to_lowercase();
                let fname_stem = fname_lower.trim_end_matches(".ts").trim_end_matches(".mp4");
                if matches!(fname_stem, "master" | "index" | "playlist" | "video") {
                    info!("[HLS] Upgrading bad filename '{}' → '{}'", dl.filename, out_filename);
                    dl.filename = out_filename;
                }
                dl.status = initial_status;
                dl.error = None;
                // One that ended meanwhile is still completed as a recording.
                recording |= self.has_recording(&dl);
                dl.live = recording;
                if !recording {
                    dl.downloaded = 0;
                }
                self.download_manager.db().upsert_download(&dl).await?;
                dl
            }
            StreamRecord::New(target) => {
                tokio::fs::create_dir_all(&target.destination).await?;
                let filename = self.unique_filename(&target.destination, &out_filename, None).await;
                let mut download = Download::new(master_url.to_string(), target.destination, target.queue_id);
                download.category_id = target.category_id;
                download.filename = filename;
                download.status = initial_status;
                download.cookies = cookies.clone();
                download.live = recording;
                self.download_manager.db().upsert_download(&download).await?;
                self.emit(CoreEvent::DownloadAdded { download: download.clone() });
                download
            }
        };
        self.emit(CoreEvent::DownloadStatusChanged { id: download.id, status: initial_status, error: None });

        // Older versions did not save the quality, so segments they left could
        // be of another one: start those over.
        if !is_new && saved.is_none() && variants.len() > 1 {
            let _ = tokio::fs::remove_dir_all(stream::temp_dir(&download.destination, download.id)).await;
        }
        self.download_manager.db().set_stream_choice(download.id, &choice).await?;

        // If user chose "Download Later", record is saved. Don't start segment work.
        if !auto_start {
            return Ok(download);
        }

        let download_id = download.id;
        let dir = stream::temp_dir(&download.destination, download_id);
        let fetch = stream::StreamFetch::new(
            self.clone(),
            download_id,
            http_client,
            cookies.map(|c| (c, master_url.to_string())),
            referrer,
            recording,
        );

        // 7. Fetch it in a task of its own.
        let stop = tokio_util::sync::CancellationToken::new();
        let (work_dir, stopped) = (dir.clone(), stop.clone());
        let headers = resolver.build_headers(&detected);
        self.run_stream(download.clone(), dir, stop, async move {
            if recording {
                fetch.record(&source, &headers, &work_dir, &stopped).await
            } else {
                fetch.run(&source, &work_dir).await
            }
        })
        .await;
        Ok(download)
    }
}

// Re-export for backwards compatibility
pub use engine::DownloadManager;
pub use engine::DownloadDatabase;

impl std::fmt::Debug for FDownlyCore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FDownlyCore")
            .field("download_manager", &"DownloadManager")
            .field("queue_manager", &"QueueManager")
            .finish()
    }
}
