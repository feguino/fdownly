//! Progress of the running downloads on the taskbar button (Windows), the
//! Dock icon (macOS) and launchers that support it (Linux).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use fdownly_core::FDownlyCore;
use fdownly_types::{CoreEvent, DownloadStatus};
use tauri::window::{ProgressBarState, ProgressBarStatus};
use tauri::Manager;
use tokio::sync::{broadcast::error::RecvError, RwLock};
use uuid::Uuid;

/// Shortest time between two changes.
const INTERVAL: Duration = Duration::from_millis(500);
/// Set again this often: Windows forgets it while the window is hidden.
const REPEAT: u32 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bar {
    Hidden,
    /// Running, but no size is known.
    Busy,
    Percent(u64),
}

#[derive(Clone, Copy)]
struct Item {
    running: bool,
    downloaded: u64,
    total: Option<u64>,
}

/// The running downloads, and those finished since the bar appeared, so that
/// it does not jump back when one is done.
#[derive(Default)]
struct Batch(HashMap<Uuid, Item>);

impl Batch {
    fn status(&mut self, id: Uuid, status: DownloadStatus) {
        match status {
            DownloadStatus::Downloading => {
                self.0.entry(id).or_insert(Item { running: true, downloaded: 0, total: None }).running = true;
            }
            DownloadStatus::Completed => {
                if let Some(item) = self.0.get_mut(&id) {
                    item.running = false;
                    item.downloaded = item.total.unwrap_or(item.downloaded);
                }
            }
            _ => {
                self.0.remove(&id);
            }
        }
        self.end_if_idle();
    }

    fn progress(&mut self, id: Uuid, downloaded: u64, total: Option<u64>) {
        // A torrent that only shares reports progress too.
        if let Some(item) = self.0.get_mut(&id).filter(|i| i.running) {
            item.downloaded = downloaded;
            item.total = total.filter(|t| *t > 0);
        }
    }

    fn remove(&mut self, id: Uuid) {
        self.0.remove(&id);
        self.end_if_idle();
    }

    fn end_if_idle(&mut self) {
        if !self.0.values().any(|i| i.running) {
            self.0.clear();
        }
    }

    fn bar(&self) -> Bar {
        if self.0.is_empty() {
            return Bar::Hidden;
        }
        let known = || self.0.values().filter_map(|i| Some((i, i.total?)));
        if !known().any(|(i, _)| i.running) {
            return Bar::Busy;
        }
        let (done, total) = known().fold((0u128, 0u128), |(done, total), (i, size)| {
            (done + u128::from(i.downloaded.min(size)), total + u128::from(size))
        });
        Bar::Percent((done * 100 / total) as u64)
    }
}

async fn running(core: &RwLock<Option<FDownlyCore>>) -> Batch {
    let mut batch = Batch::default();
    if let Some(core) = core.read().await.as_ref() {
        for d in core.get_all_downloads().await.unwrap_or_default() {
            if d.status == DownloadStatus::Downloading {
                batch.status(d.id, d.status);
                batch.progress(d.id, d.downloaded, d.size);
            }
        }
    }
    batch
}

fn show(app: &tauri::AppHandle, bar: Bar) {
    let Some(window) = app.get_webview_window("main") else { return };
    let (status, progress) = match bar {
        Bar::Hidden => (ProgressBarStatus::None, None),
        Bar::Busy => (ProgressBarStatus::Indeterminate, None),
        Bar::Percent(p) => (ProgressBarStatus::Normal, Some(p)),
    };
    if let Err(e) = window.set_progress_bar(ProgressBarState { status: Some(status), progress }) {
        tracing::debug!("Taskbar progress: {e}");
    }
}

pub fn start(app: tauri::AppHandle, core: Arc<RwLock<Option<FDownlyCore>>>) {
    tauri::async_runtime::spawn(async move {
        let Some(mut events) = core.read().await.as_ref().map(FDownlyCore::subscribe) else { return };
        let mut batch = running(&core).await;
        let mut shown = Bar::Hidden;
        let mut ticks = 0;
        let mut ticker = tokio::time::interval(INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                // Nothing to do while nothing runs.
                _ = ticker.tick(), if shown != Bar::Hidden || !batch.0.is_empty() => {
                    let bar = batch.bar();
                    ticks += 1;
                    if bar != shown || ticks % REPEAT == 0 {
                        show(&app, bar);
                        shown = bar;
                    }
                }
                event = events.recv() => match event {
                    Ok(CoreEvent::DownloadStatusChanged { id, status, .. }) => batch.status(id, status),
                    Ok(CoreEvent::DownloadProgress { id, downloaded, total, .. }) => batch.progress(id, downloaded, total),
                    Ok(CoreEvent::DownloadRemoved { id }) => batch.remove(id),
                    Ok(_) => {}
                    Err(RecvError::Lagged(_)) => batch = running(&core).await,
                    Err(RecvError::Closed) => return show(&app, Bar::Hidden),
                },
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_adds_up_the_running_downloads() {
        let (a, b, c) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        let mut batch = Batch::default();
        assert_eq!(batch.bar(), Bar::Hidden);
        // Sharing a finished torrent is not a download.
        batch.progress(c, 5, Some(10));
        batch.status(c, DownloadStatus::Completed);
        assert_eq!(batch.bar(), Bar::Hidden);

        batch.status(a, DownloadStatus::Downloading);
        assert_eq!(batch.bar(), Bar::Busy);
        batch.progress(a, 300, Some(300));
        batch.status(b, DownloadStatus::Downloading);
        batch.progress(b, 0, Some(100));
        assert_eq!(batch.bar(), Bar::Percent(75));
        // No jump back when one is done.
        batch.status(a, DownloadStatus::Completed);
        assert_eq!(batch.bar(), Bar::Percent(75));
        // One of unknown size does not count.
        batch.status(c, DownloadStatus::Downloading);
        batch.progress(c, 9, None);
        assert_eq!(batch.bar(), Bar::Percent(75));
        batch.status(b, DownloadStatus::Paused);
        assert_eq!(batch.bar(), Bar::Busy);
        batch.remove(c);
        assert_eq!(batch.bar(), Bar::Hidden);
        assert!(batch.0.is_empty());
    }
}
