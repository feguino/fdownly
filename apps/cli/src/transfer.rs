//! Runs downloads in the foreground: starts them, waits until they end and
//! pauses them on Ctrl+C.

use crate::progress::Progress;
use anyhow::{bail, Result};
use fdownly_core::{FDownlyCore, TransferLock};
use fdownly_types::{ChecksumStatus, CoreEvent, Download, DownloadStatus};
use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;
use tokio::sync::broadcast::{error::RecvError, Receiver};
use uuid::Uuid;

const TICK: Duration = Duration::from_millis(500);
/// How long to wait for running downloads to save and stop after Ctrl+C.
const STOP_TIMEOUT: Duration = Duration::from_secs(10);

pub enum Target {
    /// One download, with the number of connections if one was given.
    One { id: Uuid, connections: Option<u32> },
    Queue(Uuid),
}

pub struct Outcome {
    /// Every download that was part of the run, as it ended.
    pub downloads: Vec<Download>,
    pub interrupted: bool,
}

impl Outcome {
    pub fn succeeded(&self) -> bool {
        !self.interrupted && self.downloads.iter().all(|d| problem(d).is_none())
    }
}

/// Why this download is not done, or `None` when it is.
pub fn problem(d: &Download) -> Option<String> {
    match d.status {
        DownloadStatus::Completed => {
            let checksum = d.checksum.as_ref()?;
            match checksum.status {
                ChecksumStatus::Mismatch => Some("the checksum does not match".into()),
                ChecksumStatus::Error => {
                    Some(checksum.error.clone().unwrap_or_else(|| "the checksum could not be checked".into()))
                }
                _ => None,
            }
        }
        DownloadStatus::Failed => Some(d.error.clone().unwrap_or_else(|| "failed".into())),
        DownloadStatus::Paused => Some("paused".into()),
        DownloadStatus::Cancelled => Some("cancelled".into()),
        _ => Some("did not start".into()),
    }
}

/// Hold this while changing or running downloads. `exclusive` is for work on
/// downloads another process could be running.
pub async fn lock(data_dir: &Path, exclusive: bool) -> Result<TransferLock> {
    match TransferLock::acquire(data_dir, exclusive).await? {
        Some(lock) => Ok(lock),
        None => bail!("Another fdownly command is using these downloads. Wait for it to end, or stop it with Ctrl+C."),
    }
}

/// Ctrl+C, or the system asking the program to end.
async fn stop_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            }
            return;
        }
    }
    #[cfg(windows)]
    {
        if let Ok(mut brk) = tokio::signal::windows::ctrl_break() {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = brk.recv() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

/// What has been seen so far of the downloads in the run.
struct Run<'a> {
    core: &'a FDownlyCore,
    queue: Option<Uuid>,
    /// Part of the run, in the order they joined.
    ids: Vec<Uuid>,
    ended: HashSet<Uuid>,
    progress: Progress,
}

impl Run<'_> {
    async fn handle(&mut self, event: &CoreEvent) {
        if let CoreEvent::DownloadStatusChanged { id, status, .. } = event {
            if !self.ids.contains(id) && !self.joins_queue(*id).await {
                return;
            }
            match status {
                DownloadStatus::Downloading => {
                    self.ended.remove(id);
                    self.progress.start(self.core, *id).await;
                }
                DownloadStatus::Queued => {}
                _ => {
                    self.ended.insert(*id);
                }
            }
        }
        self.progress.handle(event);
    }

    /// A download added to the queue while it runs.
    async fn joins_queue(&mut self, id: Uuid) -> bool {
        let Some(queue) = self.queue else { return false };
        let joins = matches!(self.core.get_download(id).await, Ok(d) if d.queue_id == queue);
        if joins {
            self.ids.push(id);
        }
        joins
    }

    async fn running(&self) -> Vec<Uuid> {
        let mut ids = self.core.transferring_ids().await;
        // A finished torrent that shares stays in the session.
        ids.retain(|id| self.ids.contains(id) && !self.ended.contains(id));
        ids
    }

    /// Pause everything and wait until it has stopped, so the progress and the
    /// part files agree for the next run.
    async fn stop(&mut self) {
        if let Some(queue) = self.queue {
            let _ = self.core.stop_queue(queue).await;
        }
        let mut paused = HashSet::new();
        let deadline = tokio::time::Instant::now() + STOP_TIMEOUT;
        loop {
            let mut running = self.core.transferring_ids().await;
            running.retain(|id| self.ids.contains(id));
            for id in &running {
                if paused.insert(*id) {
                    let _ = self.core.pause_download(*id).await;
                }
            }
            if running.is_empty() || tokio::time::Instant::now() >= deadline {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        for id in &self.ids {
            if matches!(self.core.get_download(*id).await, Ok(d) if d.status == DownloadStatus::Downloading) {
                let _ = self.core.update_download_status(*id, DownloadStatus::Paused, None).await;
            }
        }
    }
}

/// Start `target` and stay until it ends. The caller holds the [`lock`].
pub async fn run(core: &FDownlyCore, target: Target) -> Result<Outcome> {
    // It would wait for the adapter without a word.
    if let Some(name) = core.missing_adapter() {
        bail!("The network adapter \"{name}\" is not connected. Connect it, or choose another one in FDownly: Settings, Proxy.");
    }
    // Before starting, so no event is missed.
    let mut events = core.subscribe();
    let stop = stop_signal();
    tokio::pin!(stop);

    let mut run = Run { core, queue: None, ids: Vec::new(), ended: HashSet::new(), progress: Progress::new() };
    match &target {
        Target::One { id, .. } => run.ids.push(*id),
        Target::Queue(queue) => {
            run.queue = Some(*queue);
            for d in core.queue_downloads_in_order(*queue).await? {
                match d.status {
                    DownloadStatus::Queued => {}
                    // A queue only goes on to queued downloads.
                    DownloadStatus::Paused | DownloadStatus::Failed => {
                        core.update_download_status(d.id, DownloadStatus::Queued, None).await?;
                    }
                    _ => continue,
                }
                run.ids.push(d.id);
            }
            if run.ids.is_empty() {
                return Ok(Outcome { downloads: Vec::new(), interrupted: false });
            }
        }
    }

    let start = async {
        match target {
            Target::One { id, connections } => core.start_download(id, connections).await,
            Target::Queue(id) => core.start_queue(id).await,
        }
    };
    let interrupted = tokio::select! {
        started = start => {
            started?;
            follow(&mut run, &mut events, stop.as_mut()).await
        }
        _ = stop.as_mut() => true,
    };
    if interrupted {
        run.stop().await;
    } else {
        wait_for_checksums(&run, &mut events).await;
    }
    run.progress.clear();

    let mut downloads = Vec::with_capacity(run.ids.len());
    for id in &run.ids {
        downloads.push(core.get_download(*id).await?);
    }
    Ok(Outcome { downloads, interrupted })
}

/// Until everything in the run has ended; true when interrupted.
async fn follow(
    run: &mut Run<'_>,
    events: &mut Receiver<CoreEvent>,
    mut stop: std::pin::Pin<&mut impl std::future::Future<Output = ()>>,
) -> bool {
    let mut tick = tokio::time::interval(TICK);
    let mut idle = 0;
    loop {
        tokio::select! {
            event = events.recv() => match event {
                Ok(event) => run.handle(&event).await,
                Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return false,
            },
            // Nothing running and no news: it ended without an event (a lost
            // one, or a download that could not start).
            _ = tick.tick() => {
                idle = if run.running().await.is_empty() { idle + 1 } else { 0 };
                if idle >= 4 {
                    return false;
                }
            }
            _ = stop.as_mut() => return true,
        }
        if run.ids.iter().all(|id| run.ended.contains(id)) {
            return false;
        }
    }
}

/// The core checks a checksum after the download completes.
async fn wait_for_checksums(run: &Run<'_>, events: &mut Receiver<CoreEvent>) {
    loop {
        let mut checking = false;
        for id in &run.ids {
            if let Ok(Download { status: DownloadStatus::Completed, checksum: Some(c), .. }) = run.core.get_download(*id).await {
                checking |= matches!(c.status, ChecksumStatus::Pending | ChecksumStatus::Verifying);
            }
        }
        if !checking {
            return;
        }
        let _ = tokio::time::timeout(TICK, events.recv()).await;
    }
}
