//! BitTorrent downloads (magnet links and .torrent files) on librqbit.
//!
//! A torrent is one `Download` row with `torrent: Some(TorrentInfo)`. The
//! librqbit session is created on first use, so the app opens no port and
//! joins no DHT until someone adds a torrent. Each running torrent has a
//! monitor task that turns librqbit's stats into FDownly's progress events and
//! saves them. After the selected files are done the torrent keeps uploading
//! ("seeding") until it has uploaded the `seed_ratio` in Settings ▸ Torrents ([`TorrentSettings`]) times its
//! size, then it leaves the session; its files stay where they are.
//! With a "max torrents sharing at once" limit, a torrent that finishes while
//! every slot is taken waits (`share_queued`) and starts sharing, oldest
//! first, when a slot frees up.
//!
//! The .torrent metadata is kept in `<data>/torrents/<info hash>.torrent`, so
//! a torrent can be resumed after a restart without asking peers for it again.

use crate::engine::DownloadDatabase;
use crate::error::FDownlyError;
use crate::network::{Relay, Route};
use crate::recycle::{recycle, FileRemoval};
use fdownly_types::{CoreEvent, Download, DownloadStatus, TorrentFile, TorrentInfo, TorrentPreview, TorrentSettings};
use librqbit::{
    api::TorrentIdOrHash, dht::DhtPersistenceConfig, AddTorrent, AddTorrentOptions, AddTorrentResponse,
    ConnectionOptions, DhtSessionConfig, ListenerOptions, ManagedTorrent, Session, SessionOptions,
};
use std::collections::{HashMap, HashSet};
use std::net::{Ipv4Addr, SocketAddr};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, Mutex};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};
use uuid::Uuid;

type ManagedTorrentHandle = Arc<ManagedTorrent>;

/// Upload this many times the downloaded size before stopping (ratio 1.0).
pub const DEFAULT_SEED_RATIO: f64 = 1.0;
/// How long to wait for a magnet link's metadata from peers.
const METADATA_TIMEOUT: Duration = Duration::from_secs(90);
const TICK: Duration = Duration::from_secs(1);
/// Save progress to the database every this many ticks.
const SAVE_EVERY: u32 = 5;

/// A magnet link or the contents of a .torrent file.
#[derive(Debug, Clone)]
pub enum TorrentSource {
    Magnet(String),
    File(Vec<u8>),
}

impl TorrentSource {
    /// Accepts `magnet:` links only; .torrent files come as bytes.
    pub fn magnet(link: &str) -> Result<Self, FDownlyError> {
        let link = link.trim();
        if link.len() > 8 && link[..7].eq_ignore_ascii_case("magnet:") {
            Ok(Self::Magnet(link.to_string()))
        } else {
            Err(FDownlyError::InvalidUrl(link.chars().take(80).collect()))
        }
    }
}

/// Live details for the inspector.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct TorrentDetails {
    pub trackers: Vec<String>,
    /// Connected peers; empty when the torrent is not running.
    pub peers: Vec<TorrentPeer>,
    pub running: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct TorrentPeer {
    pub address: String,
    pub client: Option<String>,
    /// Bytes we received from this peer / sent to it, this session.
    pub downloaded: u64,
    pub uploaded: u64,
    /// "tcp", "utp" or "socks".
    pub connection: Option<String>,
}

/// Tracker URLs named in a magnet link (`tr=`).
pub fn magnet_trackers(magnet: &str) -> Vec<String> {
    magnet
        .split_once('?')
        .map(|(_, q)| q)
        .unwrap_or("")
        .split('&')
        .filter_map(|p| p.strip_prefix("tr="))
        .filter_map(|v| urlencoding::decode(v).ok().map(|s| s.into_owned()))
        .collect()
}

/// Fixed session options. The defaults are for the app; tests turn the
/// network off. What users change lives in [`TorrentSettings`].
#[derive(Debug, Clone)]
pub struct TorrentConfig {
    /// `false` turns DHT off whatever the settings say.
    pub dht: bool,
    pub trackers: bool,
    pub local_discovery: bool,
    /// Address to listen on; its port is used only when the settings' port is 0.
    pub listen_addr: SocketAddr,
    /// Peers to try first (tests point this at a local seeder).
    pub initial_peers: Vec<SocketAddr>,
}

impl Default for TorrentConfig {
    fn default() -> Self {
        Self {
            dht: true,
            trackers: true,
            local_discovery: true,
            // Port 0: the system picks a free one.
            listen_addr: (Ipv4Addr::UNSPECIFIED, 0).into(),
            initial_peers: Vec::new(),
        }
    }
}

/// Bytes per second for librqbit's limiter; `None` or 0 = no limit.
fn upload_bps(limit: Option<u64>) -> Option<NonZeroU32> {
    limit.and_then(|b| NonZeroU32::new(b.min(u32::MAX as u64) as u32))
}

/// Sharing slots for a "max torrents sharing at once" value; `0` = no limit.
fn slot_limit(max: u32) -> usize {
    if max == 0 {
        usize::MAX
    } else {
        max as usize
    }
}

struct Running {
    handle: ManagedTorrentHandle,
    stop: CancellationToken,
    monitor: tokio::task::JoinHandle<()>,
}

struct RunningSession {
    session: Arc<Session>,
    /// Kept for as long as the session connects through it.
    _relay: Option<Relay>,
}

pub struct TorrentManager {
    dir: PathBuf,
    config: TorrentConfig,
    settings: std::sync::RwLock<TorrentSettings>,
    /// The settings the session was started with (port, DHT and UPnP need
    /// a restart to change).
    started_with: std::sync::Mutex<Option<TorrentSettings>>,
    /// Started on first use; a change of network adapter ends it.
    session: std::sync::Mutex<Option<RunningSession>>,
    session_change: Mutex<()>,
    route: std::sync::RwLock<Route>,
    running: Mutex<HashMap<Uuid, Running>>,
    /// Finished torrents holding a sharing slot (running and uploading).
    sharing: std::sync::Mutex<HashSet<Uuid>>,
    /// Wakes [`TorrentManager::run_balancer`]. Monitors signal it rather than
    /// balancing themselves, since balancing can start new monitors.
    rebalance: tokio::sync::Notify,
    /// Metadata fetched by `inspect`, by info hash, until the torrent is added.
    fetched: Mutex<HashMap<String, Vec<u8>>>,
    db: DownloadDatabase,
    events: broadcast::Sender<CoreEvent>,
}

fn err(e: impl std::fmt::Display) -> FDownlyError {
    FDownlyError::InvalidOperation(format!("Torrent: {e}"))
}

/// Files of a torrent, padding files left out, all selected.
fn files_of(info: &librqbit::ValidatedTorrentMetaV1Info<librqbit::ByteBufOwned>) -> Vec<TorrentFile> {
    info.iter_file_details()
        .enumerate()
        .filter(|(_, d)| !d.attrs().padding)
        .map(|(index, d)| TorrentFile {
            index,
            path: d.filename.to_vec().join("/"),
            size: d.len,
            selected: true,
            downloaded: 0,
        })
        .collect()
}

/// A safe single-component name for the torrent's folder or file.
pub fn safe_torrent_name(name: &str, info_hash: &str) -> String {
    crate::filename::sanitize_filename(name).unwrap_or_else(|| info_hash.to_string())
}

/// Where librqbit writes: the download's folder for a multi-file torrent
/// (librqbit leaves the torrent's name out of the paths), else its destination.
pub fn output_folder(download: &Download) -> PathBuf {
    let multi = download.torrent.as_ref().map(|t| t.files.len() > 1 || t.files.iter().any(|f| f.path.contains('/'))).unwrap_or(false);
    if multi {
        download.destination.join(&download.filename)
    } else {
        download.destination.clone()
    }
}

impl TorrentManager {
    pub fn new(data_dir: &Path, config: TorrentConfig, db: DownloadDatabase, events: broadcast::Sender<CoreEvent>) -> Self {
        Self {
            dir: data_dir.join("torrents"),
            config,
            settings: std::sync::RwLock::new(TorrentSettings::default()),
            started_with: std::sync::Mutex::new(None),
            session: Default::default(),
            session_change: Mutex::new(()),
            route: Default::default(),
            running: Mutex::new(HashMap::new()),
            sharing: std::sync::Mutex::new(HashSet::new()),
            rebalance: tokio::sync::Notify::new(),
            fetched: Mutex::new(HashMap::new()),
            db,
            events,
        }
    }

    fn started_session(&self) -> Option<Arc<Session>> {
        self.session.lock().unwrap().as_ref().map(|s| s.session.clone())
    }

    async fn session(&self) -> Result<Arc<Session>, FDownlyError> {
        let _one = self.session_change.lock().await;
        if let Some(session) = self.started_session() {
            return Ok(session);
        }
        tokio::fs::create_dir_all(&self.dir).await?;
        let settings = self.settings();
        let route = self.route.read().unwrap().clone();
        let adapter = route.adapter()?;
        let mut listen_addr = self.config.listen_addr;
        if let Some(adapter) = adapter {
            // Not on the others: a peer there would be answered.
            listen_addr.set_ip(adapter.ip);
        }
        if settings.listen_port != 0 {
            listen_addr.set_port(settings.listen_port);
        }
        let relay = match adapter {
            Some(adapter) if cfg!(windows) => Some(Relay::start(adapter.ip).await?),
            _ => None,
        };
        let opts = SessionOptions {
            dht: (self.config.dht && settings.dht).then(|| DhtSessionConfig {
                persistence: Some(DhtPersistenceConfig {
                    dump_interval: None,
                    config_filename: Some(self.dir.join("dht.json")),
                }),
                ..Default::default()
            }),
            bind_device_name: adapter.map(|a| a.name.clone()),
            ipv4_only: adapter.is_some_and(|a| a.ip.is_ipv4()),
            connect: relay
                .as_ref()
                .map(|r| ConnectionOptions { proxy_url: Some(r.url.clone()), ..Default::default() }),
            disable_trackers: !self.config.trackers,
            disable_local_service_discovery: !self.config.local_discovery,
            listen: Some(ListenerOptions {
                listen_addr,
                enable_upnp_port_forwarding: settings.upnp,
                ..Default::default()
            }),
            ratelimits: librqbit::limits::LimitsConfig {
                upload_bps: upload_bps(settings.upload_limit),
                download_bps: None,
            },
            ..Default::default()
        };
        // With the cause: "error creating bind device" alone says nothing.
        let session = Session::new_with_opts(self.dir.join("incoming"), opts).await.map_err(|e| err(format!("{e:#}")))?;
        *self.started_with.lock().unwrap() = Some(settings);
        info!("Torrent session started, listening on {:?}", session.listen_addr());
        *self.session.lock().unwrap() = Some(RunningSession { session: session.clone(), _relay: relay });
        Ok(session)
    }

    /// Use this network adapter. A session on another one ends, with every
    /// torrent in it; those that share are started again by the caller.
    pub(crate) async fn set_route(&self, route: Route) {
        // Torrents saved as sharing stay so.
        self.shutdown().await;
        let _one = self.session_change.lock().await;
        *self.route.write().unwrap() = route;
        let old = self.session.lock().unwrap().take();
        if let Some(old) = old {
            old.session.stop().await;
            // One that got in after the others were stopped.
            for (_, running) in self.running.lock().await.drain() {
                running.stop.cancel();
            }
            *self.started_with.lock().unwrap() = None;
        }
    }

    pub fn settings(&self) -> TorrentSettings {
        self.settings.read().unwrap().clone()
    }

    /// Use new settings. The seed ratio and upload limit apply at once;
    /// returns true when a started session still runs with an older port,
    /// DHT or UPnP choice (they apply after the app restarts).
    pub fn apply_settings(&self, new: &TorrentSettings) -> bool {
        *self.settings.write().unwrap() = new.clone();
        if let Some(session) = self.started_session() {
            session.ratelimits.set_upload_bps(upload_bps(new.upload_limit));
        }
        self.restart_needed()
    }

    /// Whether port, DHT or UPnP changes are waiting for a restart.
    pub fn restart_needed(&self) -> bool {
        let new = self.settings();
        match &*self.started_with.lock().unwrap() {
            Some(old) => old.listen_port != new.listen_port || old.dht != new.dht || old.upnp != new.upnp,
            None => false,
        }
    }

    fn torrent_file(&self, info_hash: &str) -> PathBuf {
        self.dir.join(format!("{info_hash}.torrent"))
    }

    fn initial_peers(&self) -> Option<Vec<SocketAddr>> {
        (!self.config.initial_peers.is_empty()).then(|| self.config.initial_peers.clone())
    }

    /// Read a magnet link (asking peers for the metadata) or a .torrent file
    /// and list its files. Nothing is downloaded.
    pub async fn inspect(&self, source: TorrentSource) -> Result<TorrentPreview, FDownlyError> {
        let session = self.session().await?;
        let add = match source {
            TorrentSource::Magnet(link) => AddTorrent::from_url(link),
            TorrentSource::File(bytes) => AddTorrent::from_bytes(bytes),
        };
        let opts = AddTorrentOptions { list_only: true, initial_peers: self.initial_peers(), ..Default::default() };
        let response = tokio::time::timeout(METADATA_TIMEOUT, session.add_torrent(add, Some(opts)))
            .await
            .map_err(|_| err("no peer sent the torrent's details in time. Check the link and your connection."))?
            .map_err(err)?;
        let listed = match response {
            AddTorrentResponse::ListOnly(listed) => listed,
            AddTorrentResponse::Added(..) | AddTorrentResponse::AlreadyManaged(..) => {
                return Err(err("this torrent is already in the download list"))
            }
        };
        let info_hash = listed.info_hash.as_string();
        let files = files_of(&listed.info);
        let name = listed.info.name().map(|n| n.into_owned()).unwrap_or_else(|| info_hash.clone());
        self.fetched.lock().await.insert(info_hash.clone(), listed.torrent_bytes.to_vec());
        Ok(TorrentPreview { total_size: files.iter().map(|f| f.size).sum(), info_hash, name, files })
    }

    /// Keep the metadata from `inspect` next to the database, for resuming.
    pub async fn save_metadata(&self, info_hash: &str) -> Result<(), FDownlyError> {
        let bytes = self.fetched.lock().await.remove(info_hash).ok_or_else(|| err("read the torrent again before adding it"))?;
        tokio::fs::create_dir_all(&self.dir).await?;
        tokio::fs::write(self.torrent_file(info_hash), bytes).await?;
        Ok(())
    }

    /// Trackers (from the saved .torrent, else the magnet link) and, while
    /// the torrent runs, its connected peers.
    pub async fn details(&self, download: &Download) -> TorrentDetails {
        let mut trackers = Vec::new();
        if let Some(t) = &download.torrent {
            if let Ok(bytes) = tokio::fs::read(self.torrent_file(&t.info_hash)).await {
                if let Ok(meta) = librqbit::torrent_from_bytes(&bytes) {
                    trackers.extend(meta.iter_announce().map(|b| String::from_utf8_lossy(b.as_ref()).into_owned()));
                }
            }
        }
        trackers.extend(magnet_trackers(&download.url));
        let mut seen = std::collections::HashSet::new();
        trackers.retain(|t| seen.insert(t.clone()));

        let handle = self.running.lock().await.get(&download.id).map(|r| r.handle.clone());
        let mut peers = Vec::new();
        if let Some(live) = handle.as_ref().and_then(|h| h.live()) {
            // librqbit keeps these types private; read them through JSON.
            let snapshot = serde_json::to_value(live.per_peer_stats_snapshot(Default::default())).unwrap_or_default();
            if let Some(map) = snapshot.get("peers").and_then(|p| p.as_object()) {
                for (address, stats) in map {
                    let counters = stats.get("counters");
                    let num = |k: &str| counters.and_then(|c| c.get(k)).and_then(|v| v.as_u64()).unwrap_or(0);
                    peers.push(TorrentPeer {
                        address: address.clone(),
                        client: stats.get("client_name").and_then(|v| v.as_str()).map(str::to_string),
                        downloaded: num("fetched_bytes"),
                        uploaded: num("uploaded_bytes"),
                        connection: stats.get("conn_kind").and_then(|v| v.as_str()).map(|s| s.to_ascii_lowercase()),
                    });
                }
            }
            peers.sort_by(|a, b| (b.downloaded + b.uploaded).cmp(&(a.downloaded + a.uploaded)));
        }
        TorrentDetails { trackers, peers, running: handle.is_some() }
    }

    /// Read a file of a running torrent. The pieces read next come first.
    pub(crate) async fn read_file(&self, id: Uuid, index: usize) -> Result<impl tokio::io::AsyncRead + tokio::io::AsyncSeek + Send + Unpin + 'static, FDownlyError> {
        let handle = self.running.lock().await.get(&id).map(|r| r.handle.clone());
        let handle = handle.ok_or_else(|| FDownlyError::InvalidOperation("Resume the torrent to play it".into()))?;
        handle.stream(index).await.map_err(|e| FDownlyError::InvalidOperation(e.to_string()))
    }

    pub async fn is_running(&self, id: Uuid) -> bool {
        self.running.lock().await.contains_key(&id)
    }

    /// The address the session accepts peers on, once it has started.
    pub fn listen_addr(&self) -> Option<SocketAddr> {
        self.started_session().and_then(|s| s.listen_addr())
    }

    pub async fn running_ids(&self) -> Vec<Uuid> {
        self.running.lock().await.keys().copied().collect()
    }

    /// Take a sharing slot for `id`; false when every slot is in use.
    fn take_slot(&self, id: Uuid) -> bool {
        let limit = slot_limit(self.settings().max_sharing);
        let mut sharing = self.sharing.lock().unwrap();
        if sharing.contains(&id) {
            return true;
        }
        if sharing.len() >= limit {
            return false;
        }
        sharing.insert(id);
        true
    }

    fn free_slot(&self, id: Uuid) {
        self.sharing.lock().unwrap().remove(&id);
    }

    /// How many finished torrents are sharing now.
    pub fn sharing_count(&self) -> usize {
        self.sharing.lock().unwrap().len()
    }

    /// Mark a finished torrent as waiting for a sharing slot.
    async fn queue_sharing(&self, download: &mut Download) {
        if let Some(t) = download.torrent.as_mut() {
            t.seeding = false;
            t.share_queued = true;
            t.peers = 0;
            t.upload_speed = 0;
        }
        self.save(download).await;
        let _ = self.events.send(CoreEvent::DownloadUpdated { download: download.clone() });
    }

    /// Keep sharing within the limit: when it was lowered, the torrents
    /// closest to their ratio wait; free slots go to waiting torrents,
    /// those that finished first.
    pub async fn balance_sharing(self: &Arc<Self>) {
        let limit = slot_limit(self.settings().max_sharing);
        let active: Vec<Uuid> = self.sharing.lock().unwrap().iter().copied().collect();
        if active.len() > limit {
            let mut loaded = Vec::new();
            for id in &active {
                if let Ok(Some(d)) = self.db.load_download(*id).await {
                    loaded.push(d);
                }
            }
            let ratio = |d: &Download| d.torrent.as_ref().map(|t| t.ratio()).unwrap_or(0.0);
            loaded.sort_by(|a, b| ratio(b).partial_cmp(&ratio(a)).unwrap_or(std::cmp::Ordering::Equal));
            for d in loaded.into_iter().take(active.len() - limit) {
                let _ = self.stop(d.id, false).await;
                // Reload: the monitor saved its last counters while stopping.
                if let Ok(Some(mut fresh)) = self.db.load_download(d.id).await {
                    info!("Torrent {} waits for a sharing slot", d.id);
                    self.queue_sharing(&mut fresh).await;
                }
            }
            return;
        }
        let free = limit - active.len();
        if free == 0 {
            return;
        }
        let Ok(all) = self.db.load_all_downloads().await else { return };
        let mut waiting: Vec<Download> = all
            .into_iter()
            .filter(|d| d.status == DownloadStatus::Completed && d.torrent.as_ref().is_some_and(|t| t.share_queued))
            .collect();
        waiting.sort_by_key(|d| d.completed_at);
        for d in waiting.into_iter().take(free) {
            let id = d.id;
            if let Err(e) = self.start(d).await {
                warn!("Could not start sharing torrent {}: {}", id, e);
            }
        }
    }

    /// Ask the balancer task to run [`Self::balance_sharing`].
    pub fn request_balance(&self) {
        self.rebalance.notify_one();
    }

    /// Runs for the app's lifetime, balancing sharing whenever asked.
    pub async fn run_balancer(self: Arc<Self>) {
        loop {
            self.rebalance.notified().await;
            self.balance_sharing().await;
        }
    }

    /// Start (or continue) a torrent download, or its seeding once complete.
    /// A finished torrent waits instead when every sharing slot is taken.
    pub async fn start(self: &Arc<Self>, download: Download) -> Result<(), FDownlyError> {
        let id = download.id;
        let finished = download.status == DownloadStatus::Completed;
        if finished && !self.take_slot(id) {
            let mut download = download;
            self.queue_sharing(&mut download).await;
            return Ok(());
        }
        let result = self.start_inner(download).await;
        if result.is_err() && finished {
            self.free_slot(id);
        }
        result
    }

    async fn start_inner(self: &Arc<Self>, download: Download) -> Result<(), FDownlyError> {
        let torrent = download.torrent.clone().ok_or_else(|| err("not a torrent"))?;
        let id = download.id;
        if let Some(running) = self.running.lock().await.get(&id) {
            if running.handle.is_paused() {
                self.session().await?.unpause(&running.handle).await.map_err(err)?;
            }
            return Ok(());
        }
        let session = self.session().await?;
        let add = match tokio::fs::read(self.torrent_file(&torrent.info_hash)).await {
            Ok(bytes) => AddTorrent::from_bytes(bytes),
            Err(_) => AddTorrent::from_url(download.url.clone()),
        };
        let output = output_folder(&download);
        tokio::fs::create_dir_all(&output).await?;
        // A renamed single file is opened under its new name.
        let storage_factory = crate::relocate::renamed_single_file(&download)
            .map(|(index, name)| crate::torrent_storage::RenamedFilesFactory::boxed(output.clone(), [(index, PathBuf::from(name))].into()));
        let opts = AddTorrentOptions {
            storage_factory,
            only_files: Some(torrent.files.iter().filter(|f| f.selected).map(|f| f.index).collect()),
            // Needed to continue into files from an earlier session; the
            // pieces already there are checked, not downloaded again.
            overwrite: true,
            output_folder: Some(output.to_string_lossy().into_owned()),
            initial_peers: self.initial_peers(),
            ..Default::default()
        };
        let handle = match session.add_torrent(add, Some(opts)).await.map_err(err)? {
            AddTorrentResponse::Added(_, h) => h,
            AddTorrentResponse::AlreadyManaged(_, h) => {
                if h.is_paused() {
                    session.unpause(&h).await.map_err(err)?;
                }
                h
            }
            AddTorrentResponse::ListOnly(_) => return Err(err("unexpected list-only answer")),
        };

        let mut download = download;
        if let Some(t) = download.torrent.as_mut().filter(|_| download.status == DownloadStatus::Completed) {
            if !t.seeding || t.share_queued {
                t.seeding = true;
                t.share_queued = false;
                self.db.set_torrent(id, Some(t)).await?;
                let _ = self.events.send(CoreEvent::DownloadUpdated { download: download.clone() });
            }
        }
        if download.status != DownloadStatus::Completed {
            download.status = DownloadStatus::Downloading;
            download.error = None;
            self.db.update_download_status(id, DownloadStatus::Downloading, None).await?;
            let _ = self.events.send(CoreEvent::DownloadStatusChanged { id, status: DownloadStatus::Downloading, error: None });
        }
        let stop = CancellationToken::new();
        let monitor = tokio::spawn(Arc::clone(self).monitor(download, handle.clone(), stop.clone()));
        self.running.lock().await.insert(id, Running { handle, stop, monitor });
        Ok(())
    }

    /// Turn librqbit's stats into progress, completion and the seeding stop.
    async fn monitor(self: Arc<Self>, mut download: Download, handle: ManagedTorrentHandle, stop: CancellationToken) {
        let id = download.id;
        let mut last_uploaded = 0u64;
        let mut ticks = 0u32;
        let mut error_ticks = 0u32;
        loop {
            tokio::select! {
                _ = stop.cancelled() => break,
                _ = tokio::time::sleep(TICK) => {}
            }
            ticks += 1;
            let stats = handle.stats();
            // A torrent can show a passing error state while it starts up.
            error_ticks = if stats.error.is_some() { error_ticks + 1 } else { 0 };
            if error_ticks < 2 {
                // fall through
            } else if let Some(error) = stats.error.clone() {
                warn!("Torrent {} failed: {}", id, error);
                download.status = DownloadStatus::Failed;
                download.error = Some(error.clone());
                self.save(&download).await;
                let _ = self.db.update_download_status(id, DownloadStatus::Failed, Some(error.clone())).await;
                let _ = self.events.send(CoreEvent::DownloadStatusChanged { id, status: DownloadStatus::Failed, error: Some(error) });
                self.leave_session(id, &handle).await;
                return;
            }
            // While existing pieces are checked, librqbit reports the whole
            // torrent's size; wait for the selected-files figures.
            let settled = matches!(stats.state, librqbit::TorrentStatsState::Live | librqbit::TorrentStatsState::Paused);
            if !settled {
                continue;
            }
            let Some(torrent) = download.torrent.as_mut() else { return };
            // librqbit counts uploads from zero for each session; add the new part.
            let uploaded_now = stats.uploaded_bytes;
            torrent.uploaded += if uploaded_now >= last_uploaded { uploaded_now - last_uploaded } else { uploaded_now };
            last_uploaded = uploaded_now;
            for file in torrent.files.iter_mut() {
                if let Some(done) = stats.file_progress.get(file.index) {
                    file.downloaded = *done;
                }
            }
            let (speed, upload_speed, peers, eta) = match &stats.live {
                Some(live) => (
                    live.download_speed.as_bytes(),
                    live.upload_speed.as_bytes(),
                    live.snapshot.peer_stats.live,
                    {
                        let left = stats.total_bytes.saturating_sub(stats.progress_bytes);
                        let speed = live.download_speed.as_bytes();
                        (speed > 0).then(|| left / speed)
                    },
                ),
                None => (0, 0, 0, None),
            };
            torrent.upload_speed = upload_speed;
            torrent.peers = peers;
            download.downloaded = stats.progress_bytes;
            download.size = Some(stats.total_bytes);
            let _ = self.events.send(CoreEvent::DownloadProgress {
                id,
                downloaded: stats.progress_bytes,
                total: Some(stats.total_bytes),
                speed: if stats.finished { 0 } else { speed },
                eta: if stats.finished { None } else { eta },
            });

            if stats.finished && download.status != DownloadStatus::Completed {
                info!("Torrent {} finished; seeding to ratio {}", id, self.settings().seed_ratio);
                download.status = DownloadStatus::Completed;
                download.completed_at = Some(chrono::Utc::now());
                if let Some(t) = download.torrent.as_mut() {
                    t.seeding = true;
                }
                self.save(&download).await;
                let _ = self.db.update_download_status(id, DownloadStatus::Completed, None).await;
                let _ = self.events.send(CoreEvent::DownloadStatusChanged { id, status: DownloadStatus::Completed, error: None });
                if !self.take_slot(id) {
                    info!("Torrent {} finished; every sharing slot is taken, so it waits", id);
                    self.queue_sharing(&mut download).await;
                    self.leave_session(id, &handle).await;
                    return;
                }
            }

            let seed_ratio = self.settings().seed_ratio;
            let ratio_reached = download.torrent.as_ref().map(|t| t.ratio() >= seed_ratio).unwrap_or(true);
            if download.status == DownloadStatus::Completed && ratio_reached {
                info!("Torrent {} reached the seed ratio; stopping", id);
                if let Some(t) = download.torrent.as_mut() {
                    t.seeding = false;
                    t.peers = 0;
                    t.upload_speed = 0;
                }
                self.save(&download).await;
                let _ = self.events.send(CoreEvent::DownloadUpdated { download: download.clone() });
                self.leave_session(id, &handle).await;
                // Its slot is free: the next waiting torrent shares.
                self.request_balance();
                return;
            }

            if ticks % 2 == 0 {
                let _ = self.events.send(CoreEvent::DownloadUpdated { download: download.clone() });
            }
            if ticks % SAVE_EVERY == 0 {
                self.save(&download).await;
            }
        }
        // Stopped by pause, cancel or delete: keep what was counted.
        if let Some(t) = download.torrent.as_mut() {
            t.peers = 0;
            t.upload_speed = 0;
        }
        self.save(&download).await;
    }

    async fn save(&self, download: &Download) {
        if let Err(e) = self.db.save_transfer(download).await {
            warn!("Could not save torrent {}: {}", download.id, e);
        }
        if let Err(e) = self.db.set_torrent(download.id, download.torrent.as_ref()).await {
            warn!("Could not save torrent details {}: {}", download.id, e);
        }
    }

    /// Remove from the librqbit session, keeping the files.
    async fn leave_session(&self, id: Uuid, handle: &ManagedTorrentHandle) {
        self.running.lock().await.remove(&id);
        self.free_slot(id);
        if let Ok(session) = self.session().await {
            if let Err(e) = session.delete(TorrentIdOrHash::Id(handle.id()), false).await {
                debug!("Torrent {} was already gone from the session: {}", id, e);
            }
        }
    }

    /// Stop the monitor (it saves what it counted) and take the torrent out.
    async fn stop(&self, id: Uuid, delete_files: bool) -> Result<bool, FDownlyError> {
        self.free_slot(id);
        let Some(running) = self.running.lock().await.remove(&id) else { return Ok(false) };
        running.stop.cancel();
        let _ = running.monitor.await;
        let session = self.session().await?;
        session.delete(TorrentIdOrHash::Id(running.handle.id()), delete_files).await.map_err(err)?;
        Ok(true)
    }

    /// Take a torrent out of the session so its files can move, keeping its
    /// state (seeding, progress). True when it was in the session; start it
    /// again with [`Self::start`].
    pub(crate) async fn suspend(&self, id: Uuid) -> Result<bool, FDownlyError> {
        self.stop(id, false).await
    }

    /// Pause a download, or stop seeding a finished one (or its wait to share).
    pub async fn pause(self: &Arc<Self>, id: Uuid) -> Result<(), FDownlyError> {
        let was_sharing = self.stop(id, false).await?;
        let mut download = self.db.load_download(id).await?.ok_or(FDownlyError::NotFound(id))?;
        if download.status == DownloadStatus::Completed {
            if let Some(t) = download.torrent.as_mut() {
                t.seeding = false;
                t.share_queued = false;
            }
            self.db.set_torrent(id, download.torrent.as_ref()).await?;
            let _ = self.events.send(CoreEvent::DownloadUpdated { download });
            if was_sharing {
                self.balance_sharing().await;
            }
        } else {
            self.db.update_download_status(id, DownloadStatus::Paused, None).await?;
            let _ = self.events.send(CoreEvent::DownloadStatusChanged { id, status: DownloadStatus::Paused, error: None });
        }
        Ok(())
    }

    /// Take the torrent out of the session, and its files as `files` says (with
    /// the folder of a multi-file torrent, if nothing else is in it).
    pub(crate) async fn remove(self: &Arc<Self>, download: &Download, files: FileRemoval) -> Result<(), FDownlyError> {
        let delete_files = files == FileRemoval::Permanent;
        let removed_by_session = self.stop(download.id, delete_files).await?;
        if removed_by_session && download.status == DownloadStatus::Completed {
            self.balance_sharing().await;
        }
        if files == FileRemoval::Recycle {
            if let Err(e) = recycle(to_recycle(download)).await {
                // It stays in the list, no longer in the session.
                let _ = self.pause(download.id).await;
                return Err(e);
            }
        }
        if delete_files && !removed_by_session {
            for path in torrent_paths(download) {
                let _ = tokio::fs::remove_file(&path).await;
            }
        }
        if files != FileRemoval::Keep && base_is_own_folder(download) {
            remove_empty_dirs(&output_folder(download)).await;
        }
        if let Some(t) = &download.torrent {
            let _ = tokio::fs::remove_file(self.torrent_file(&t.info_hash)).await;
        }
        Ok(())
    }

    /// Stop every torrent (app exit), saving their counters.
    pub async fn shutdown(&self) {
        let ids: Vec<Uuid> = self.running.lock().await.keys().copied().collect();
        for id in ids {
            let _ = self.stop(id, false).await;
        }
    }
}

fn base_is_own_folder(download: &Download) -> bool {
    output_folder(download) != download.destination
}

/// Where the torrent's files are. Unselected ones can exist too, as
/// placeholders librqbit made.
fn torrent_paths(download: &Download) -> Vec<PathBuf> {
    let base = output_folder(download);
    if let Some((_, name)) = crate::relocate::renamed_single_file(download) {
        return vec![base.join(name)];
    }
    let files = download.torrent.iter().flat_map(|t| &t.files);
    files
        .filter(|f| !f.path.split('/').any(|c| c == ".." || c.is_empty()))
        .map(|f| f.path.split('/').fold(base.clone(), |p, c| p.join(c)))
        .filter(|p| p.starts_with(&base))
        .collect()
}

/// The torrent's own folder in one piece, or its files when the folder holds
/// something else too.
fn to_recycle(download: &Download) -> Vec<PathBuf> {
    fn only_these(dir: &Path, files: &[PathBuf]) -> bool {
        std::fs::read_dir(dir).is_ok_and(|entries| {
            entries.flatten().all(|e| match e.file_type() {
                Ok(t) if t.is_dir() => only_these(&e.path(), files),
                Ok(_) => files.contains(&e.path()),
                Err(_) => false,
            })
        })
    }
    let files = torrent_paths(download);
    let folder = output_folder(download);
    if base_is_own_folder(download) && !files.is_empty() && only_these(&folder, &files) {
        return vec![folder];
    }
    files
}

/// Remove a folder tree bottom-up, keeping anything that still has files.
async fn remove_empty_dirs(dir: &Path) {
    let mut stack = vec![dir.to_path_buf()];
    let mut all = Vec::new();
    while let Some(d) = stack.pop() {
        if let Ok(mut entries) = tokio::fs::read_dir(&d).await {
            while let Ok(Some(e)) = entries.next_entry().await {
                if e.file_type().await.map(|t| t.is_dir()).unwrap_or(false) {
                    stack.push(e.path());
                }
            }
        }
        all.push(d);
    }
    for d in all.into_iter().rev() {
        let _ = tokio::fs::remove_dir(&d).await;
    }
}

/// A torrent row for a preview and the user's choices.
pub fn new_torrent_download(
    preview: &TorrentPreview,
    selected: &[usize],
    destination: PathBuf,
    queue_id: Uuid,
    magnet: String,
) -> Download {
    let files: Vec<TorrentFile> = preview
        .files
        .iter()
        .map(|f| TorrentFile { selected: selected.is_empty() || selected.contains(&f.index), ..f.clone() })
        .collect();
    let mut download = Download::new(magnet, destination, queue_id);
    download.filename = safe_torrent_name(&preview.name, &preview.info_hash);
    download.size = Some(files.iter().filter(|f| f.selected).map(|f| f.size).sum());
    download.status = DownloadStatus::Queued;
    download.torrent = Some(TorrentInfo {
        info_hash: preview.info_hash.clone(),
        name: preview.name.clone(),
        files,
        uploaded: 0,
        seeding: false,
        share_queued: false,
        peers: 0,
        upload_speed: 0,
        file_name: None,
    });
    download
}

/// A magnet link for an info hash (used when the torrent came as a file).
pub fn magnet_for(info_hash: &str, name: &str) -> String {
    format!("magnet:?xt=urn:btih:{}&dn={}", info_hash, urlencoding::encode(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preview() -> TorrentPreview {
        TorrentPreview {
            info_hash: "a".repeat(40),
            name: "Album".into(),
            total_size: 30,
            files: vec![
                TorrentFile { index: 0, path: "Album/a.flac".into(), size: 10, selected: true, downloaded: 0 },
                TorrentFile { index: 2, path: "Album/b.flac".into(), size: 20, selected: true, downloaded: 0 },
            ],
        }
    }

    #[test]
    fn selection_sets_size_and_files() {
        let d = new_torrent_download(&preview(), &[2], PathBuf::from("/dl"), Uuid::nil(), magnet_for(&"a".repeat(40), "Album"));
        assert_eq!(d.size, Some(20));
        let t = d.torrent.as_ref().unwrap();
        assert_eq!(t.files.iter().filter(|f| f.selected).map(|f| f.index).collect::<Vec<_>>(), vec![2]);
        assert_eq!(output_folder(&d), PathBuf::from("/dl").join("Album"));
        assert!(d.url.starts_with("magnet:?xt=urn:btih:aaaa"));
    }

    #[test]
    fn single_file_torrents_write_to_the_destination() {
        let mut p = preview();
        p.files.truncate(1);
        p.files[0].path = "a.flac".into();
        let d = new_torrent_download(&p, &[], PathBuf::from("/dl"), Uuid::nil(), String::new());
        assert_eq!(output_folder(&d), PathBuf::from("/dl"));
    }

    #[test]
    fn unsafe_names_are_cleaned() {
        assert!(!safe_torrent_name("../../etc", "h").contains(".."));
        assert_eq!(safe_torrent_name("", "hash"), "hash");
    }

    #[test]
    fn ratio_uses_selected_files() {
        let mut d = new_torrent_download(&preview(), &[2], PathBuf::from("/dl"), Uuid::nil(), String::new());
        let t = d.torrent.as_mut().unwrap();
        t.uploaded = 20;
        assert!((t.ratio() - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn reads_trackers_from_magnet_links() {
        let m = "magnet:?xt=urn:btih:abc&dn=x&tr=http%3A%2F%2Ft.example%3A6969%2Fannounce&tr=udp%3A%2F%2Fu.example%3A80";
        assert_eq!(magnet_trackers(m), vec!["http://t.example:6969/announce", "udp://u.example:80"]);
        assert!(magnet_trackers("magnet:?xt=urn:btih:abc").is_empty());
    }

    #[test]
    fn only_magnet_links_are_accepted() {
        assert!(TorrentSource::magnet("magnet:?xt=urn:btih:abc").is_ok());
        assert!(TorrentSource::magnet("https://example.com/a.torrent").is_err());
    }

    /// A real transfer over localhost: a librqbit session seeds two files,
    /// FDownly reads the .torrent, picks one file, downloads and checks it.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn downloads_a_selected_file_from_a_local_seeder() {
        transfer(None).await;
    }

    /// A player asks for the middle of a file that has just started.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn plays_a_part_that_is_not_there_yet() {
        use crate::playback::MediaPart;
        use futures::TryStreamExt;
        const SIZE: usize = 16 << 20;
        let root = std::env::temp_dir().join(format!("fdownly-torrent-{}", Uuid::new_v4()));
        let content = root.join("seed").join("film.mp4");
        std::fs::create_dir_all(root.join("seed")).unwrap();
        let film: Vec<u8> = (0..SIZE as u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&content, &film).unwrap();
        let options = SessionOptions {
            dht: None,
            disable_trackers: true,
            disable_local_service_discovery: true,
            listen: Some(ListenerOptions { listen_addr: (Ipv4Addr::LOCALHOST, 0).into(), ..Default::default() }),
            ratelimits: librqbit::limits::LimitsConfig { upload_bps: upload_bps(Some(1 << 20)), download_bps: None },
            ..Default::default()
        };
        let seeder = Session::new_with_opts(root.join("seed"), options).await.unwrap();
        let options = librqbit::CreateTorrentOptions { name: None, trackers: vec![], piece_length: Some(1 << 17) };
        let (created, _handle) = seeder.create_and_serve_torrent(&content, options).await.unwrap();
        let config = TorrentConfig {
            dht: false,
            trackers: false,
            local_discovery: false,
            listen_addr: (Ipv4Addr::LOCALHOST, 0).into(),
            initial_peers: vec![seeder.listen_addr().unwrap()],
        };
        let store = Arc::new(crate::secrets::MemoryStore::new());
        let core = crate::FDownlyCore::with_options(root.join("data"), store, config).await.unwrap();
        let preview = core.inspect_torrent(TorrentSource::File(created.as_bytes().unwrap().to_vec())).await.unwrap();
        let added = core.add_torrent(&preview, &[], None, root.join("dl"), Uuid::nil(), None, true).await.unwrap();
        assert!(wait_for(20, || core.torrents.is_running(added.id)).await);
        tokio::time::sleep(Duration::from_secs(1)).await;

        // Not the end: that is fetched early anyway.
        let from = SIZE / 2;
        let part = core.read_media(added.id, MediaPart::File, from as u64, from as u64 + 99_999).await.unwrap();
        let read = tokio::time::timeout(Duration::from_secs(30), part.try_collect::<Vec<_>>()).await;
        let read = read.expect("the part comes").unwrap().concat();
        assert!(read == film[from..from + 100_000], "the right part");
        assert!(core.get_download(added.id).await.unwrap().status != DownloadStatus::Completed, "it came first");
        core.torrents.shutdown().await;
        seeder.stop().await;
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The same with every connection bound, on Windows through the relay.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn transfers_through_one_adapter_and_stops_without_it() {
        if cfg!(any(windows, target_os = "macos")) {
            transfer(Some(crate::network::loopback())).await;
        } // Linux may ask for more rights to bind to an adapter.
    }

    async fn transfer(adapter: Option<String>) {
        let root = std::env::temp_dir().join(format!("fdownly-torrent-{}", Uuid::new_v4()));
        let content = root.join("seed").join("Pack");
        std::fs::create_dir_all(&content).unwrap();
        let a: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let b: Vec<u8> = (0..200_000u32).map(|i| (i % 241) as u8).collect();
        std::fs::write(content.join("a.bin"), &a).unwrap();
        std::fs::write(content.join("b.bin"), &b).unwrap();

        let offline = |listen: SocketAddr| SessionOptions {
            dht: None,
            disable_trackers: true,
            disable_local_service_discovery: true,
            listen: Some(ListenerOptions { listen_addr: listen, ..Default::default() }),
            ..Default::default()
        };
        let seeder = Session::new_with_opts(root.join("seed"), offline((Ipv4Addr::LOCALHOST, 0).into())).await.unwrap();
        let (created, _handle) = seeder
            .create_and_serve_torrent(&content, librqbit::CreateTorrentOptions { name: None, trackers: vec![], piece_length: Some(16384) })
            .await
            .unwrap();
        let torrent_bytes = created.as_bytes().unwrap().to_vec();
        let seeder_addr = seeder.listen_addr().expect("seeder listens");

        let config = TorrentConfig {
            dht: false,
            trackers: false,
            local_discovery: false,
            listen_addr: (Ipv4Addr::LOCALHOST, 0).into(),
            initial_peers: vec![seeder_addr],
        };
        let core = crate::FDownlyCore::with_options(
            root.join("data"),
            Arc::new(crate::secrets::MemoryStore::new()),
            config,
        )
        .await
        .unwrap();
        if adapter.is_some() {
            let settings = fdownly_types::Settings { network_adapter: adapter.clone(), ..core.get_settings().await };
            core.update_settings(settings).await.unwrap();
        }
        let mut events = core.subscribe();

        let preview = core.inspect_torrent(TorrentSource::File(torrent_bytes)).await.unwrap();
        assert_eq!(preview.name, "Pack");
        assert_eq!(preview.files.len(), 2);
        let b_index = preview.files.iter().find(|f| f.path.ends_with("b.bin")).unwrap().index;

        let dest = root.join("downloads");
        let added = core
            .add_torrent(&preview, &[b_index], None, dest.clone(), Uuid::nil(), None, true)
            .await
            .unwrap();
        assert_eq!(added.size, Some(200_000));
        assert!(core.add_torrent(&preview, &[], None, dest.clone(), Uuid::nil(), None, false).await.is_err(), "duplicate refused");

        let done = tokio::time::timeout(Duration::from_secs(60), async {
            loop {
                match events.recv().await {
                    Ok(CoreEvent::DownloadStatusChanged { id, status: DownloadStatus::Completed, .. }) if id == added.id => break,
                    Ok(CoreEvent::DownloadStatusChanged { id, status: DownloadStatus::Failed, error }) if id == added.id => {
                        panic!("failed: {error:?}")
                    }
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(e) => panic!("{e}"),
                }
            }
        })
        .await;
        assert!(done.is_ok(), "download did not finish in time");

        let got = std::fs::read(dest.join("Pack").join("b.bin")).unwrap();
        assert_eq!(got, b);
        // The unselected file is only a placeholder (librqbit may size it and
        // fill the piece it shares with b.bin), never the real content.
        let a_path = dest.join("Pack").join("a.bin");
        assert!(!a_path.exists() || std::fs::read(&a_path).unwrap() != a);

        // Nobody downloads from us, so ratio 1.0 is not reached: still seeding.
        tokio::time::sleep(Duration::from_millis(1500)).await;
        let saved = core.get_download(added.id).await.unwrap();
        assert_eq!(saved.status, DownloadStatus::Completed);
        assert!(saved.torrent.as_ref().unwrap().seeding);
        assert!(core.torrents.is_running(added.id).await);
        let details = core.torrent_details(added.id).await.unwrap();
        assert!(details.running);
        assert!(details.trackers.is_empty(), "made without trackers");

        if adapter.is_some() {
            // Unplugged: nothing shares or listens, and nothing is forgotten.
            let choose = |name: Option<String>| {
                let core = core.clone();
                async move {
                    let settings = fdownly_types::Settings { network_adapter: name, ..core.get_settings().await };
                    core.update_settings(settings).await.unwrap();
                }
            };
            choose(Some("Unplugged".into())).await;
            assert!(!core.torrents.is_running(added.id).await);
            assert!(core.torrents.listen_addr().is_none());
            assert!(core.get_download(added.id).await.unwrap().torrent.unwrap().seeding);
            assert!(core.torrents.session().await.is_err());
            choose(adapter).await;
            assert!(wait_for(20, || core.torrents.is_running(added.id)).await, "sharing goes on");
            tokio::time::sleep(Duration::from_millis(1500)).await;
        }

        // A second peer that only knows FDownly takes b.bin from it: FDownly
        // uploads 200 kB of 200 kB, reaches ratio 1.0 and stops seeding.
        let fdownly_addr = core.torrents.listen_addr().expect("FDownly listens");
        let leecher = Session::new_with_opts(root.join("leech"), offline((Ipv4Addr::LOCALHOST, 0).into())).await.unwrap();
        leecher
            .add_torrent(
                AddTorrent::from_bytes(created.as_bytes().unwrap()),
                Some(AddTorrentOptions {
                    only_files: Some(vec![b_index]),
                    initial_peers: Some(vec![fdownly_addr]),
                    ..Default::default()
                }),
            )
            .await
            .unwrap();
        let stopped = tokio::time::timeout(Duration::from_secs(60), async {
            loop {
                if !core.torrents.is_running(added.id).await {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        })
        .await;
        assert!(stopped.is_ok(), "seeding did not stop at ratio 1.0");
        let saved = core.get_download(added.id).await.unwrap();
        let t = saved.torrent.as_ref().unwrap();
        assert!(!t.seeding);
        assert!(t.ratio() >= 1.0, "ratio {}", t.ratio());
        assert_eq!(saved.status, DownloadStatus::Completed);
        leecher.stop().await;

        // Resuming a torrent that already reached its ratio stops right away.
        core.resume_download(added.id).await.unwrap();
        tokio::time::sleep(Duration::from_millis(2500)).await;
        assert!(!core.torrents.is_running(added.id).await);

        // Seeding again is a resume; pausing stops seeding and keeps the file.
        core.torrents.start(core.get_download(added.id).await.unwrap()).await.unwrap();
        core.pause_download(added.id).await.unwrap();
        let saved = core.get_download(added.id).await.unwrap();
        assert_eq!(saved.status, DownloadStatus::Completed);
        assert!(!saved.torrent.as_ref().unwrap().seeding);
        assert!(dest.join("Pack").join("b.bin").exists());

        // Deleting with files removes them and the empty folder.
        core.delete_download(added.id, true).await.unwrap();
        assert!(!dest.join("Pack").exists());
        assert!(core.get_download(added.id).await.is_err());

        core.torrents.shutdown().await;
        seeder.stop().await;
        let _ = std::fs::remove_dir_all(&root);
    }

    async fn wait_for<F, Fut>(secs: u64, mut check: F) -> bool
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = bool>,
    {
        tokio::time::timeout(Duration::from_secs(secs), async {
            while !check().await {
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        })
        .await
        .is_ok()
    }

    /// Renaming and moving a finished torrent keeps it sharing: its files are
    /// at the new place and another peer can download them from there.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn keeps_sharing_after_rename_and_move() {
        let root = std::env::temp_dir().join(format!("fdownly-relocate-{}", Uuid::new_v4()));
        let offline = |listen: SocketAddr| SessionOptions {
            dht: None,
            disable_trackers: true,
            disable_local_service_discovery: true,
            listen: Some(ListenerOptions { listen_addr: listen, ..Default::default() }),
            ..Default::default()
        };
        let seeder = Session::new_with_opts(root.join("seed"), offline((Ipv4Addr::LOCALHOST, 0).into())).await.unwrap();
        let options = || librqbit::CreateTorrentOptions { name: None, trackers: vec![], piece_length: Some(16384) };
        let album = root.join("seed").join("Album");
        std::fs::create_dir_all(album.join("sub")).unwrap();
        let bytes = |seed: u32| -> Vec<u8> { (0..50_000u32).map(|i| ((i + seed) % 251) as u8).collect() };
        std::fs::write(album.join("a.bin"), bytes(1)).unwrap();
        std::fs::write(album.join("sub").join("b.bin"), bytes(2)).unwrap();
        let song = root.join("seed").join("song.bin");
        std::fs::write(&song, bytes(3)).unwrap();
        let (multi, _h1) = seeder.create_and_serve_torrent(&album, options()).await.unwrap();
        let (single, _h2) = seeder.create_and_serve_torrent(&song, options()).await.unwrap();
        let multi_bytes = multi.as_bytes().unwrap().to_vec();
        let single_bytes = single.as_bytes().unwrap().to_vec();

        let config = TorrentConfig {
            dht: false,
            trackers: false,
            local_discovery: false,
            listen_addr: (Ipv4Addr::LOCALHOST, 0).into(),
            initial_peers: vec![seeder.listen_addr().expect("seeder listens")],
        };
        let core = crate::FDownlyCore::with_options(root.join("data"), Arc::new(crate::secrets::MemoryStore::new()), config)
            .await
            .unwrap();
        let mut settings = core.get_settings().await;
        settings.torrent.max_sharing = 10;
        core.update_settings(settings).await.unwrap();

        let mut ids = Vec::new();
        for source in [multi_bytes.clone(), single_bytes.clone()] {
            let preview = core.inspect_torrent(TorrentSource::File(source)).await.unwrap();
            let added = core.add_torrent(&preview, &[], None, root.join("downloads"), Uuid::nil(), None, true).await.unwrap();
            ids.push(added.id);
        }
        let (multi_id, single_id) = (ids[0], ids[1]);
        let sharing = |id: Uuid| {
            let core = core.clone();
            async move {
                let d = core.get_download(id).await.unwrap();
                d.status == DownloadStatus::Completed && d.torrent.unwrap().seeding && core.torrents.is_running(id).await
            }
        };
        assert!(wait_for(60, || async { sharing(multi_id).await && sharing(single_id).await }).await, "both finish and share");

        // The multi-file torrent's folder gets a new name.
        let renamed = core.rename_download(multi_id, "Album renamed").await.unwrap();
        assert_eq!(renamed.filename, "Album renamed");
        let folder = root.join("downloads").join("Album renamed");
        assert_eq!(std::fs::read(folder.join("sub").join("b.bin")).unwrap(), bytes(2));
        assert!(!root.join("downloads").join("Album").exists());
        assert!(wait_for(30, || sharing(multi_id)).await, "shares after the rename");

        // Then moves to another folder.
        let elsewhere = root.join("elsewhere");
        let moved = core.move_file(multi_id, elsewhere.clone()).await.unwrap();
        assert_eq!(moved.destination, elsewhere);
        assert_eq!(std::fs::read(elsewhere.join("Album renamed").join("a.bin")).unwrap(), bytes(1));
        assert!(wait_for(30, || sharing(multi_id)).await, "shares after the move");

        // A single-file torrent's file is renamed, then moved.
        let renamed = core.rename_download(single_id, "My song.bin").await.unwrap();
        assert_eq!(renamed.filename, "My song.bin");
        assert_eq!(renamed.torrent.as_ref().unwrap().file_name.as_deref(), Some("My song.bin"));
        let downloads = root.join("downloads");
        assert_eq!(std::fs::read(downloads.join("My song.bin")).unwrap(), bytes(3));
        assert!(!downloads.join("song.bin").exists(), "librqbit made no new file under the old name");
        assert!(wait_for(30, || sharing(single_id)).await, "single file shares after the rename");
        core.move_file(single_id, elsewhere.clone()).await.unwrap();
        assert_eq!(std::fs::read(elsewhere.join("My song.bin")).unwrap(), bytes(3));
        assert!(wait_for(30, || sharing(single_id)).await, "single file shares after the move");
        assert!(!elsewhere.join("song.bin").exists());
        // Its old name again: back to librqbit's own storage.
        let back = core.rename_download(single_id, "song.bin").await.unwrap();
        assert_eq!(back.torrent.as_ref().unwrap().file_name, None);
        assert!(wait_for(30, || sharing(single_id)).await, "shares under the torrent's name");
        core.rename_download(single_id, "My song.bin").await.unwrap();
        assert!(wait_for(30, || sharing(single_id)).await, "shares renamed again");

        // With the original seeder gone, a new peer gets the files from us.
        seeder.stop().await;
        let ours = core.torrents.listen_addr().expect("core listens");
        let leecher = Session::new_with_opts(root.join("leech"), offline((Ipv4Addr::LOCALHOST, 0).into())).await.unwrap();
        let opts = AddTorrentOptions { initial_peers: Some(vec![ours]), ..Default::default() };
        let handle = leecher.add_torrent(AddTorrent::from_bytes(multi_bytes), Some(opts)).await.unwrap().into_handle().unwrap();
        tokio::time::timeout(Duration::from_secs(60), handle.wait_until_completed()).await.expect("leecher finishes").unwrap();
        assert_eq!(std::fs::read(root.join("leech").join("Album").join("sub").join("b.bin")).unwrap(), bytes(2));
        // And the renamed single file, read from "My song.bin".
        let opts = AddTorrentOptions { initial_peers: Some(vec![ours]), ..Default::default() };
        let handle = leecher.add_torrent(AddTorrent::from_bytes(single_bytes), Some(opts)).await.unwrap().into_handle().unwrap();
        tokio::time::timeout(Duration::from_secs(60), handle.wait_until_completed()).await.expect("leecher gets the song").unwrap();
        assert_eq!(std::fs::read(root.join("leech").join("song.bin")).unwrap(), bytes(3));

        // Removing it for good deletes the renamed file.
        let d = core.get_download(single_id).await.unwrap();
        core.torrents.remove(&d, FileRemoval::Permanent).await.unwrap();
        assert!(!elsewhere.join("My song.bin").exists());

        leecher.stop().await;
        core.torrents.shutdown().await;
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A single-file torrent renamed before it starts downloads straight into
    /// the new name, and nothing appears under the torrent's.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn downloads_into_a_renamed_single_file() {
        let root = std::env::temp_dir().join(format!("fdownly-renamed-{}", Uuid::new_v4()));
        let options = SessionOptions {
            dht: None,
            disable_trackers: true,
            disable_local_service_discovery: true,
            listen: Some(ListenerOptions { listen_addr: (Ipv4Addr::LOCALHOST, 0).into(), ..Default::default() }),
            ..Default::default()
        };
        let seeder = Session::new_with_opts(root.join("seed"), options).await.unwrap();
        let song = root.join("seed").join("song.bin");
        std::fs::create_dir_all(song.parent().unwrap()).unwrap();
        let content: Vec<u8> = (0..200_000u32).map(|i| (i % 249) as u8).collect();
        std::fs::write(&song, &content).unwrap();
        let (created, _h) = seeder
            .create_and_serve_torrent(&song, librqbit::CreateTorrentOptions { name: None, trackers: vec![], piece_length: Some(16384) })
            .await
            .unwrap();

        let config = TorrentConfig {
            dht: false,
            trackers: false,
            local_discovery: false,
            listen_addr: (Ipv4Addr::LOCALHOST, 0).into(),
            initial_peers: vec![seeder.listen_addr().expect("seeder listens")],
        };
        let core = crate::FDownlyCore::with_options(root.join("data"), Arc::new(crate::secrets::MemoryStore::new()), config)
            .await
            .unwrap();
        let preview = core.inspect_torrent(TorrentSource::File(created.as_bytes().unwrap().to_vec())).await.unwrap();
        let downloads = root.join("downloads");
        let added = core.add_torrent(&preview, &[], None, downloads.clone(), Uuid::nil(), None, false).await.unwrap();
        core.rename_download(added.id, "Renamed.bin").await.unwrap();
        core.resume_download(added.id).await.unwrap();

        let done = || async { core.get_download(added.id).await.unwrap().status == DownloadStatus::Completed };
        assert!(wait_for(60, done).await, "the download finishes");
        assert_eq!(std::fs::read(downloads.join("Renamed.bin")).unwrap(), content);
        assert!(!downloads.join("song.bin").exists());

        core.torrents.shutdown().await;
        seeder.stop().await;
        let _ = std::fs::remove_dir_all(&root);
    }

    /// With "max torrents sharing at once" = 1 the second torrent to finish
    /// waits its turn; raising the limit lets it share, lowering it parks one.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn limits_how_many_torrents_share_at_once() {
        let root = std::env::temp_dir().join(format!("fdownly-sharing-{}", Uuid::new_v4()));
        let offline = |listen: SocketAddr| SessionOptions {
            dht: None,
            disable_trackers: true,
            disable_local_service_discovery: true,
            listen: Some(ListenerOptions { listen_addr: listen, ..Default::default() }),
            ..Default::default()
        };
        let seeder = Session::new_with_opts(root.join("seed"), offline((Ipv4Addr::LOCALHOST, 0).into())).await.unwrap();
        let mut sources = Vec::new();
        for (n, name) in ["One", "Two"].into_iter().enumerate() {
            let dir = root.join("seed").join(name);
            std::fs::create_dir_all(&dir).unwrap();
            let bytes: Vec<u8> = (0..60_000u32).map(|i| ((i + n as u32 * 7) % 253) as u8).collect();
            std::fs::write(dir.join("x.bin"), bytes).unwrap();
            let (created, _handle) = seeder
                .create_and_serve_torrent(&dir, librqbit::CreateTorrentOptions { name: None, trackers: vec![], piece_length: Some(16384) })
                .await
                .unwrap();
            sources.push(created.as_bytes().unwrap().to_vec());
        }
        let config = TorrentConfig {
            dht: false,
            trackers: false,
            local_discovery: false,
            listen_addr: (Ipv4Addr::LOCALHOST, 0).into(),
            initial_peers: vec![seeder.listen_addr().expect("seeder listens")],
        };
        let core = crate::FDownlyCore::with_options(root.join("data"), Arc::new(crate::secrets::MemoryStore::new()), config)
            .await
            .unwrap();
        let set_max = |max: u32| {
            let core = core.clone();
            async move {
                let mut settings = core.get_settings().await;
                settings.torrent.max_sharing = max;
                core.update_settings(settings).await.unwrap();
            }
        };
        set_max(1).await;

        let mut ids = Vec::new();
        for bytes in sources {
            let preview = core.inspect_torrent(TorrentSource::File(bytes)).await.unwrap();
            let added = core.add_torrent(&preview, &[], None, root.join("downloads"), Uuid::nil(), None, true).await.unwrap();
            ids.push(added.id);
        }

        // (sharing, waiting) among the two, from the saved rows.
        let counts = || {
            let core = core.clone();
            let ids = ids.clone();
            async move {
                let (mut sharing, mut waiting) = (0, 0);
                for id in ids {
                    let d = core.get_download(id).await.unwrap();
                    let t = d.torrent.unwrap();
                    if d.status == DownloadStatus::Completed && t.seeding && core.torrents.is_running(id).await {
                        sharing += 1;
                    }
                    if d.status == DownloadStatus::Completed && t.share_queued && !core.torrents.is_running(id).await {
                        waiting += 1;
                    }
                }
                (sharing, waiting)
            }
        };

        assert!(wait_for(60, || async { counts().await == (1, 1) }).await, "one shares, one waits: {:?}", counts().await);
        assert_eq!(core.torrents.sharing_count(), 1);

        set_max(2).await;
        assert!(wait_for(30, || async { counts().await == (2, 0) }).await, "both share: {:?}", counts().await);

        set_max(1).await;
        assert!(wait_for(30, || async { counts().await == (1, 1) }).await, "one parked again: {:?}", counts().await);

        // Stopping the one that shares hands its slot to the waiting one.
        let sharing_id = *ids.iter().find(|id| core.torrents.sharing.lock().unwrap().contains(id)).unwrap();
        core.pause_download(sharing_id).await.unwrap();
        assert!(wait_for(30, || async { counts().await == (1, 0) }).await, "slot handed on: {:?}", counts().await);
        assert!(!core.get_download(sharing_id).await.unwrap().torrent.unwrap().seeding);

        core.torrents.shutdown().await;
        seeder.stop().await;
        let _ = std::fs::remove_dir_all(&root);
    }
}
