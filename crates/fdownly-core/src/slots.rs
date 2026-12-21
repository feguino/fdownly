//! Decides when a download may start.
//!
//! Two limits apply: "max concurrent downloads" from the settings, for all
//! downloads together, and the limit of a queue, for what the queue starts by
//! itself. A download the user starts while every slot is taken waits as
//! `Queued` and starts when one is free.

use crate::{FDownlyCore, FDownlyError};
use fdownly_types::{CoreEvent, Download, DownloadStatus};
use std::collections::{HashSet, VecDeque};
use std::time::Duration;
use tokio::sync::{Mutex, MutexGuard, Notify};
use uuid::Uuid;

#[derive(Default)]
pub(crate) struct Slots {
    state: Mutex<State>,
    network_change: Mutex<()>,
    temporary_limit: Mutex<Option<(u64, std::time::SystemTime)>>,
    /// A slot may be free although no download changed its status.
    freed: Notify,
    /// A download left `starting`.
    started: Notify,
}

/// How long a pause waits for a start that is still going on. A torrent or a
/// stream may need the network to start.
const START_PATIENCE: Duration = Duration::from_secs(10);

/// Reasons to keep off the network, each lifted on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Block {
    /// Offline, or a metered connection with data saver on.
    Policy,
    /// The chosen network adapter is not connected.
    Adapter,
}

#[derive(Default)]
struct State {
    /// Why nothing may run now, if anything.
    blocks: HashSet<Block>,
    // Only transfers interrupted by the network policy are resumed.
    held: Vec<(Uuid, Uuid)>,
    /// Being started; not `Downloading` yet.
    starting: Vec<Uuid>,
    /// Started by the user while no slot was free, with the number of
    /// connections asked for.
    waiting: VecDeque<(Uuid, Option<u32>)>,
}

impl FDownlyCore {
    /// The override is process-local. Settings keep the permanent limit.
    pub async fn temporary_speed(&self, limit: u64, minutes: u32) {
        let mut active = self.slots.temporary_limit.lock().await;
        if minutes == 0 {
            *active = None;
            self.download_manager.set_global_speed_limit(self.settings.read().await.global_speed_limit).await;
            return;
        }
        let until = std::time::SystemTime::now() + Duration::from_secs(minutes as u64 * 60);
        *active = Some((limit, until));
        self.download_manager.set_global_speed_limit(Some(limit)).await;
        let core = self.clone();
        tokio::spawn(async move {
            loop {
                let delay = until.duration_since(std::time::SystemTime::now()).unwrap_or_default();
                tokio::time::sleep(delay.min(Duration::from_secs(5))).await;
                let mut active = core.slots.temporary_limit.lock().await;
                if *active != Some((limit, until)) { return; }
                if std::time::SystemTime::now() >= until {
                    *active = None;
                    let saved = core.settings.read().await.global_speed_limit;
                    core.download_manager.set_global_speed_limit(saved).await;
                    return;
                }
            }
        });
    }

    pub(crate) async fn apply_saved_limit(&self, changed: bool) {
        let mut active = self.slots.temporary_limit.lock().await;
        if changed { *active = None; }
        if active.is_none() {
            self.download_manager.set_global_speed_limit(self.settings.read().await.global_speed_limit).await;
        }
    }

    /// Downloads that take a slot: running or being started. Torrents that
    /// only share, and downloads about to stop, take none.
    async fn busy(&self, state: &State) -> HashSet<Uuid> {
        let mut ids: HashSet<Uuid> = state.starting.iter().copied().collect();
        for id in self.transferring_ids().await {
            if matches!(self.get_download(id).await, Ok(d) if d.status == DownloadStatus::Downloading) {
                ids.insert(id);
            }
        }
        ids
    }

    /// Whether one more may start (a limit of 0 means no limit).
    async fn has_free_slot(&self, state: &State) -> bool {
        if !state.blocks.is_empty() { return false; }
        let max = self.settings.read().await.max_concurrent_downloads as usize;
        max == 0 || self.busy(state).await.len() < max
    }

    /// Start or resume a download, or let it wait for a free slot.
    /// `connections` replaces the number of segments from the settings; a
    /// download already split keeps its own.
    pub async fn start_download(&self, id: Uuid, connections: Option<u32>) -> Result<(), FDownlyError> {
        // First of all: a pause that comes later must find this start.
        let mut state = self.slots.state.lock().await;
        let download = self.get_download(id).await?;
        state.waiting.retain(|(other, _)| *other != id);
        // A finished torrent only shares, which has a limit of its own.
        let needs_slot = download.status != DownloadStatus::Completed && !self.busy(&state).await.contains(&id);
        state.held.retain(|(other, _)| *other != id);
        if needs_slot && !self.has_free_slot(&state).await {
            state.waiting.push_back((id, connections));
            return self.update_download_status(id, DownloadStatus::Queued, None).await;
        }
        self.start_in_slot(state, id, connections).await
    }

    /// Start with the slot that `state` was checked for.
    async fn start_in_slot(
        &self,
        mut state: MutexGuard<'_, State>,
        id: Uuid,
        connections: Option<u32>,
    ) -> Result<(), FDownlyError> {
        state.starting.push(id);
        drop(state);
        let result = self.start_now(id, connections).await;
        self.leave_starting(id).await;
        if result.is_err() {
            self.slots.freed.notify_one();
        }
        result
    }

    async fn leave_starting(&self, id: Uuid) {
        let mut state = self.slots.state.lock().await;
        if let Some(i) = state.starting.iter().position(|other| *other == id) {
            state.starting.swap_remove(i);
        }
        self.slots.started.notify_waiters();
    }

    /// Nobody is there to see the error of a start that was waiting, so the
    /// download shows it.
    async fn start_or_fail(&self, state: MutexGuard<'_, State>, id: Uuid, connections: Option<u32>) {
        let Err(e) = self.start_in_slot(state, id, connections).await else { return };
        tracing::warn!("Could not start download {}: {}", id, e);
        if matches!(self.get_download(id).await, Ok(d) if d.status == DownloadStatus::Queued) {
            let _ = self.update_download_status(id, DownloadStatus::Failed, Some(e.to_string())).await;
        }
    }

    /// Add a new stream, which starts while it is added if a slot is free.
    pub(crate) async fn add_stream_in_slot<F>(
        &self,
        auto_start: bool,
        add: impl FnOnce(bool) -> F,
    ) -> Result<Download, FDownlyError>
    where
        F: std::future::Future<Output = Result<Download, FDownlyError>>,
    {
        // It has no id yet, so another one holds its place.
        let place = Uuid::new_v4();
        let start = auto_start && {
            let mut state = self.slots.state.lock().await;
            let free = self.has_free_slot(&state).await;
            if free {
                state.starting.push(place);
            }
            free
        };
        let added = add(start).await;
        self.leave_starting(place).await;
        match &added {
            Ok(download) if auto_start && !start => {
                self.slots.state.lock().await.waiting.push_back((download.id, None));
                self.slots.freed.notify_one();
            }
            Err(_) => self.slots.freed.notify_one(),
            _ => {}
        }
        added
    }

    /// A download is about to be paused, cancelled or deleted: it waits no
    /// more. If it is being started, this returns once it has, because there
    /// is nothing to stop before that.
    pub(crate) async fn stop_waiting(&self, id: Uuid) {
        let until_started = async {
            loop {
                let mut started = std::pin::pin!(self.slots.started.notified());
                started.as_mut().enable();
                {
                    let mut state = self.slots.state.lock().await;
                    state.held.retain(|(other, _)| *other != id);
                    state.waiting.retain(|(other, _)| *other != id);
                    if !state.starting.contains(&id) {
                        return;
                    }
                }
                started.await;
            }
        };
        if tokio::time::timeout(START_PATIENCE, until_started).await.is_err() {
            tracing::warn!("Download {} is still starting", id);
        }
    }

    /// Take everything out of the line; returns what was in it.
    pub(crate) async fn stop_all_waiting(&self) -> Vec<Uuid> {
        let mut state = self.slots.state.lock().await;
        state.held.clear();
        state.waiting.drain(..).map(|(id, _)| id).collect()
    }

    pub(crate) async fn forget_network_queue(&self, queue: Uuid) {
        self.slots.state.lock().await.held.retain(|(_, q)| *q != queue);
    }

    /// Pause active work without changing schedules or consuming retry attempts.
    pub async fn set_network_blocked(&self, blocked: bool) -> Result<(), FDownlyError> {
        self.set_blocked(Block::Policy, blocked).await
    }

    pub(crate) async fn set_blocked(&self, why: Block, blocked: bool) -> Result<(), FDownlyError> {
        let _change = self.slots.network_change.lock().await;
        {
            let mut state = self.slots.state.lock().await;
            if blocked {
                state.blocks.insert(why);
            } else if !state.blocks.remove(&why) || !state.blocks.is_empty() {
                return Ok(());
            }
        }
        if blocked {
            // Repeat on each blocked sample to catch starts already in flight.
            for id in self.transferring_ids().await {
                let Ok(d) = self.get_download(id).await else { continue };
                if d.status != DownloadStatus::Downloading { continue; }
                self.pause_download(id).await?;
                self.slots.state.lock().await.held.push((id, d.queue_id));
            }
        } else {
            let mut state = self.slots.state.lock().await;
            while let Some((id, _)) = state.held.pop() {
                let Ok(d) = self.get_download(id).await else { continue };
                if d.status != DownloadStatus::Paused { continue; }
                self.update_download_status(id, DownloadStatus::Queued, None).await?;
                if !self.queue_manager.is_running(d.queue_id).await {
                    state.waiting.push_front((id, None));
                }
            }
            self.slots_changed();
        }
        Ok(())
    }

    /// Look again whether something can start.
    pub(crate) fn slots_changed(&self) {
        self.slots.freed.notify_one();
    }

    async fn start_waiting(&self) {
        loop {
            let mut state = self.slots.state.lock().await;
            if state.waiting.is_empty() || !self.has_free_slot(&state).await {
                return;
            }
            let Some((id, connections)) = state.waiting.pop_front() else { return };
            if matches!(self.get_download(id).await, Ok(d) if d.status == DownloadStatus::Queued) {
                self.start_or_fail(state, id, connections).await;
            }
        }
    }

    /// Start queued downloads of a running queue, up to its limit and the one
    /// for all downloads, in scheduling order (priority, manual rank, age).
    /// Running ones are never preempted. The queue stops when none are left.
    pub(crate) async fn fill_queue(&self, queue_id: Uuid) -> Result<(), FDownlyError> {
        let mut tried = HashSet::new();
        loop {
            let mut state = self.slots.state.lock().await;
            if !state.blocks.is_empty() || !self.queue_manager.is_running(queue_id).await {
                return Ok(());
            }
            let queue = self.queue_manager.get_queue(queue_id).await.ok_or(FDownlyError::NotFound(queue_id))?;
            let downloads = self.queue_downloads_in_order(queue_id).await?;
            let busy = self.busy(&state).await;
            let active =
                downloads.iter().filter(|d| d.status == DownloadStatus::Downloading || busy.contains(&d.id)).count();
            let mut queued = downloads.iter().filter(|d| d.status == DownloadStatus::Queued && !busy.contains(&d.id));
            let next = queued.find(|d| !tried.contains(&d.id)).map(|d| d.id);
            let Some(next) = next else {
                drop(state);
                if active == 0 {
                    tracing::info!("Queue '{}' has no more downloads to start", queue.name);
                    self.queue_manager.stop_queue(queue_id).await?;
                }
                return Ok(());
            };
            if active >= queue.max_concurrent as usize || !self.has_free_slot(&state).await {
                return Ok(());
            }
            tried.insert(next);
            state.waiting.retain(|(id, _)| *id != next);
            self.start_or_fail(state, next, None).await;
        }
    }

    /// Start a queue: everything in it that is not done, paused and failed
    /// downloads included.
    pub async fn start_queue(&self, id: Uuid) -> Result<(), FDownlyError> {
        self.queue_manager.mark_running(id).await?;
        for d in self.queue_downloads_in_order(id).await? {
            if matches!(d.status, DownloadStatus::Paused | DownloadStatus::Failed) {
                self.update_download_status(d.id, DownloadStatus::Queued, None).await?;
            }
        }
        self.fill_queue(id).await
    }

    /// Start what can start now. `except` is a queue to leave as it is.
    async fn advance(&self, except: Option<Uuid>) {
        self.start_waiting().await;
        for queue in self.queue_manager.running_queues().await {
            if Some(queue) != except {
                if let Err(e) = self.fill_queue(queue).await {
                    tracing::warn!("Failed to advance queue {}: {}", queue, e);
                }
            }
        }
    }

    /// Start the next downloads whenever one ends.
    pub(crate) fn start_queue_advance_listener(&self) {
        use tokio::sync::broadcast::error::RecvError;
        let mut events = self.subscribe();
        let core = self.clone();
        tokio::spawn(async move {
            loop {
                let event = tokio::select! {
                    event = events.recv() => event,
                    _ = core.slots.freed.notified() => {
                        core.advance(None).await;
                        continue;
                    }
                };
                match event {
                    Ok(CoreEvent::DownloadStatusChanged {
                        status: DownloadStatus::Completed | DownloadStatus::Failed | DownloadStatus::Cancelled,
                        ..
                    }) => core.advance(None).await,
                    // Pausing one download does not start the next of its
                    // queue, but others may be waiting for the slot.
                    Ok(CoreEvent::DownloadStatusChanged { id, status: DownloadStatus::Paused, .. }) => {
                        let queue = core.get_download(id).await.ok().map(|d| d.queue_id);
                        core.advance(queue).await;
                    }
                    // What was missed may have been the end of a download.
                    Err(RecvError::Lagged(_)) => core.advance(None).await,
                    Err(RecvError::Closed) => break,
                    Ok(_) => {}
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::test_server::{pattern, ServerConfig, TestServer};
    use crate::secrets::MemoryStore;
    use crate::FDownlyCore;
    use fdownly_types::{Download, DownloadStatus, QueueOptions};
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::Duration;
    use uuid::Uuid;

    struct Test {
        core: FDownlyCore,
        server: TestServer,
        body: Vec<u8>,
        dir: PathBuf,
    }

    impl Test {
        /// A server that takes a moment for each file of `len` bytes.
        async fn new(max: u32, len: usize, chunk_delay_ms: u64) -> Self {
            let body = pattern(len);
            let mut config = ServerConfig::new(body.clone());
            config.chunk_delay_ms = chunk_delay_ms;
            let server = TestServer::start(config).await;
            let dir = std::env::temp_dir().join(format!("fdownly-slots-{}", Uuid::new_v4()));
            let core = FDownlyCore::with_secret_store(dir.clone(), Arc::new(MemoryStore::new())).await.unwrap();
            let mut settings = core.get_settings().await;
            settings.max_concurrent_downloads = max;
            core.update_settings(settings).await.unwrap();
            Self { core, server, body, dir }
        }

        async fn add(&self, name: &str, queue: Uuid) -> Uuid {
            let d = Download::new(self.server.url.clone(), self.dir.join("out"), queue);
            let d = Download { filename: name.into(), status: DownloadStatus::Queued, ..d };
            self.core.download_manager.db().upsert_download(&d).await.unwrap();
            d.id
        }

        async fn statuses(&self, ids: &[Uuid]) -> Vec<DownloadStatus> {
            // One query, so they are from the same moment.
            let all = self.core.get_all_downloads().await.unwrap();
            ids.iter().map(|id| all.iter().find(|d| d.id == *id).unwrap().status).collect()
        }

        /// Wait until all are completed; returns the most that ran at once.
        async fn finish(&self, ids: &[Uuid]) -> usize {
            let mut most = 0;
            for _ in 0..3000 {
                let all = self.statuses(ids).await;
                if all.contains(&DownloadStatus::Failed) {
                    let errors: Vec<_> = self.core.get_all_downloads().await.unwrap().into_iter().filter_map(|d| d.error).collect();
                    panic!("{all:?} {errors:?}");
                }
                most = most.max(all.iter().filter(|s| **s == DownloadStatus::Downloading).count());
                if all.iter().all(|s| *s == DownloadStatus::Completed) {
                    return most;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            panic!("did not finish: {:?}", self.statuses(ids).await);
        }
    }

    impl Drop for Test {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[tokio::test]
    async fn downloads_wait_for_a_free_slot() {
        let t = Test::new(2, 200_000, 10).await;
        let mut ids = Vec::new();
        for i in 0..5 {
            ids.push(t.add(&format!("{i}.bin"), Uuid::nil()).await);
        }
        futures::future::join_all(ids.iter().map(|id| t.core.resume_download(*id))).await;
        assert_eq!(t.statuses(&ids).await.iter().filter(|s| **s == DownloadStatus::Queued).count(), 3);
        assert_eq!(t.finish(&ids).await, 2);
    }

    /// Paused and failed downloads of the queue run too, and it keeps to its limit.
    #[tokio::test]
    async fn queue_runs_everything_within_its_limit() {
        let t = Test::new(4, 100_000, 5).await;
        let queue = t.core.create_queue("q", QueueOptions { max_concurrent: Some(1), ..Default::default() }).await.unwrap().id;
        let mut ids = Vec::new();
        for (i, status) in [DownloadStatus::Queued, DownloadStatus::Paused, DownloadStatus::Failed].into_iter().enumerate() {
            let id = t.add(&format!("{i}.bin"), queue).await;
            t.core.download_manager.db().update_download_status(id, status, None).await.unwrap();
            ids.push(id);
        }
        // Started by the user before the queue: it counts for the limit.
        t.core.resume_download(ids[0]).await.unwrap();
        t.core.start_queue(queue).await.unwrap();
        assert_eq!(t.finish(&ids).await, 1);
        tokio::time::timeout(Duration::from_secs(5), async {
            while !t.core.queue_manager.running_queues().await.is_empty() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the queue stops when it is done");
    }

    #[tokio::test]
    async fn network_hold_resumes_an_interrupted_transfer() {
        let t = Test::new(1, 1_000_000, 15).await;
        let id = t.add("network.bin", Uuid::nil()).await;
        t.core.resume_download(id).await.unwrap();
        for _ in 0..100 {
            if t.statuses(&[id]).await == [DownloadStatus::Downloading] { break; }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        t.core.set_network_blocked(true).await.unwrap();
        assert_eq!(t.statuses(&[id]).await, vec![DownloadStatus::Paused]);
        t.core.set_network_blocked(true).await.unwrap();
        t.core.set_network_blocked(false).await.unwrap();
        t.finish(&[id]).await;
    }

    #[tokio::test]
    async fn temporary_limit_survives_unrelated_settings_and_can_be_cancelled() {
        let t = Test::new(1, 1024, 0).await;
        t.core.temporary_speed(512000, 15).await;
        let mut settings = t.core.get_settings().await;
        assert_eq!(settings.global_speed_limit, None);
        settings.max_concurrent_downloads = 2;
        t.core.update_settings(settings).await.unwrap();
        assert_eq!(t.core.slots.temporary_limit.lock().await.map(|v| v.0), Some(512000));
        t.core.temporary_speed(0, 0).await;
        assert!(t.core.slots.temporary_limit.lock().await.is_none());
    }

    #[tokio::test]
    async fn network_hold_queues_starts_and_honours_manual_pause() {
        let t = Test::new(1, 128 * 1024, 5).await;
        let a = t.add("a", Uuid::nil()).await;
        let b = t.add("b", Uuid::nil()).await;
        t.core.set_network_blocked(true).await.unwrap();
        t.core.resume_download(a).await.unwrap();
        t.core.resume_download(b).await.unwrap();
        assert_eq!(t.statuses(&[a,b]).await, vec![DownloadStatus::Queued; 2]);
        t.core.pause_download(b).await.unwrap();
        t.core.set_network_blocked(false).await.unwrap();
        t.finish(&[a]).await;
        assert_eq!(t.statuses(&[b]).await, vec![DownloadStatus::Paused]);
    }

    #[tokio::test]
    async fn pause_all_starts_nothing_else() {
        let t = Test::new(1, 2_000_000, 20).await;
        let queue = t.core.create_queue("q", QueueOptions::default()).await.unwrap().id;
        let ids = [t.add("a", Uuid::nil()).await, t.add("b", Uuid::nil()).await, t.add("c", queue).await];
        t.core.resume_download(ids[0]).await.unwrap();
        t.core.resume_download(ids[1]).await.unwrap();
        t.core.start_queue(queue).await.unwrap();
        t.core.pause_all_downloads().await.unwrap();
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert_eq!(t.statuses(&ids).await, [DownloadStatus::Paused, DownloadStatus::Paused, DownloadStatus::Queued]);
    }

    /// A start that fails does not keep its slot.
    #[tokio::test]
    async fn failed_start_frees_the_slot() {
        let t = Test::new(1, 50_000, 5).await;
        let broken = t.add("x", Uuid::nil()).await;
        let mut d = t.core.get_download(broken).await.unwrap();
        d.url = "http://127.0.0.1:1/x.m3u8".into();
        t.core.download_manager.db().upsert_download(&d).await.unwrap();
        let next = t.add("next.bin", Uuid::nil()).await;
        assert!(t.core.resume_download(broken).await.is_err());
        t.core.resume_download(next).await.unwrap();
        t.finish(&[next]).await;
    }

    /// What the user changes while a download runs is still there at the end.
    #[tokio::test]
    async fn changes_made_while_running_are_kept() {
        let t = Test::new(4, 300_000, 20).await;
        let id = t.add("a.bin", Uuid::nil()).await;
        t.core.resume_download(id).await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        let category = Uuid::new_v4();
        let db = t.core.download_manager.db();
        db.set_category(id, Some(category)).await.unwrap();
        t.core.update_download_speed_limit(id, Some(50_000_000)).await.unwrap();
        t.finish(&[id]).await;
        let d = t.core.get_download(id).await.unwrap();
        assert_eq!((d.category_id, d.speed_limit), (Some(category), Some(50_000_000)));
        let age = chrono::Utc::now() - d.completed_at.expect("a completion date");
        assert!(age.num_seconds() < 60);
    }

    /// Parts stay where they are when the folder for new ones changes.
    #[tokio::test]
    async fn resume_finds_the_parts_after_a_folder_change() {
        let t = Test::new(4, 3_000_000, 20).await;
        let id = t.add("a.bin", Uuid::nil()).await;
        let mut settings = t.core.get_settings().await;
        settings.temp_storage.mode = "custom".into();
        settings.temp_storage.custom_path = Some(t.dir.join("first"));
        t.core.update_settings(settings.clone()).await.unwrap();
        t.core.resume_download(id).await.unwrap();
        let received = || -> u64 {
            let parts = std::fs::read_dir(t.dir.join("first")).into_iter().flatten().flatten();
            // By path: Windows lists open files with an old size.
            parts.map(|f| std::fs::metadata(f.path()).map_or(0, |m| m.len())).sum()
        };
        for _ in 0..1000 {
            if received() > 300_000 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        t.core.pause_download(id).await.unwrap();
        assert_ne!(t.core.get_download(id).await.unwrap().status, DownloadStatus::Completed);
        settings.temp_storage.custom_path = Some(t.dir.join("second"));
        t.core.update_settings(settings).await.unwrap();

        let before = t.server.gets().len();
        t.core.resume_download(id).await.unwrap();
        t.finish(&[id]).await;
        assert!(std::fs::read(t.dir.join("out").join("a.bin")).unwrap() == t.body);
        assert!(!t.dir.join("second").exists(), "it started over in the new folder");
        assert!(t.server.gets().len() > before);
    }

    #[tokio::test]
    async fn moving_a_file_keeps_one_with_the_same_name() {
        let t = Test::new(4, 10_000, 0).await;
        let id = t.add("a.bin", Uuid::nil()).await;
        t.core.resume_download(id).await.unwrap();
        t.finish(&[id]).await;
        let other = t.dir.join("other");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("a.bin"), "mine").unwrap();
        let d = t.core.move_file(id, other.clone()).await.unwrap();
        assert_eq!((d.destination.as_path(), d.filename.as_str()), (other.as_path(), "a (1).bin"));
        assert_eq!(std::fs::read(other.join("a.bin")).unwrap(), b"mine");
        assert!(std::fs::read(other.join("a (1).bin")).unwrap() == t.body);
        assert!(!t.dir.join("out").join("a.bin").exists());
        // Nothing to do, and no new name.
        assert_eq!(t.core.move_file(id, other).await.unwrap().filename, "a (1).bin");
    }
}
