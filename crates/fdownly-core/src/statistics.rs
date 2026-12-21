//! How much was downloaded, how fast, from which sites and how reliably.
//!
//! Kept only in this computer's database, one row per day and site: never a
//! link or a file name. Counted from the events downloads send anyway.

use crate::{DownloadDatabase, FDownlyCore, FDownlyError};
use chrono::Local;
use fdownly_types::{CoreEvent, Download, DownloadStatus, Statistics, StatisticsDay, StatisticsSite};
use sqlx::{Row, SqlitePool};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::sync::{broadcast::error::RecvError, mpsc, oneshot};
use uuid::Uuid;

const SAVE_EVERY: Duration = Duration::from_secs(5);
/// Progress comes at least this often while bytes arrive; a longer silence is
/// a stall, not download time.
const LONGEST_STEP: Duration = Duration::from_secs(2);

pub(crate) async fn create_statistics_table(pool: &SqlitePool) -> Result<(), FDownlyError> {
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS statistics (
            day TEXT NOT NULL,
            site TEXT NOT NULL,
            bytes INTEGER NOT NULL DEFAULT 0,
            completed INTEGER NOT NULL DEFAULT 0,
            failed INTEGER NOT NULL DEFAULT 0,
            busy_ms INTEGER NOT NULL DEFAULT 0,
            peak_speed INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (day, site)
        )
        "#,
    )
    .execute(pool)
    .await?;
    Ok(())
}

fn today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

/// The site a person would name: the page a video came from rather than the
/// server that stores it.
fn site_of(download: &Download) -> String {
    if download.torrent.is_some() {
        return "BitTorrent".into();
    }
    let page = download.social_request.as_ref().map(|r| r.page.as_str());
    let host = url::Url::parse(page.unwrap_or(&download.url)).ok().and_then(|u| u.host_str().map(str::to_lowercase));
    let Some(host) = host else { return "?".into() };
    let host = host.strip_prefix("www.").unwrap_or(&host);
    for (cdn, site) in [
        ("googlevideo.com", "youtube.com"),
        ("youtu.be", "youtube.com"),
        ("youtube.com", "youtube.com"),
        ("fbcdn.net", "facebook.com"),
        ("facebook.com", "facebook.com"),
        ("tiktokcdn.com", "tiktok.com"),
        ("tiktokcdn-us.com", "tiktok.com"),
        ("tiktokv.com", "tiktok.com"),
        ("tiktok.com", "tiktok.com"),
    ] {
        if host == cdn || host.strip_suffix(cdn).is_some_and(|h| h.ends_with('.')) {
            return site.into();
        }
    }
    host.to_string()
}

#[derive(Default, Debug, PartialEq)]
struct Counts {
    bytes: u64,
    completed: u64,
    failed: u64,
    busy_ms: u64,
    peak_speed: u64,
}

struct Running {
    site: String,
    /// What was already there when it started, or has been counted since.
    seen: u64,
    last: Instant,
}

/// Turns events into counts. No clock, database or settings of its own.
#[derive(Default)]
struct Counter {
    running: HashMap<Uuid, Running>,
    unsaved: HashMap<(String, String), Counts>,
}

impl Counter {
    fn started(&mut self, download: &Download, now: Instant) {
        let seen = download.downloaded;
        self.running
            .entry(download.id)
            .and_modify(|r| {
                r.seen = seen;
                r.last = now;
            })
            .or_insert_with(|| Running { site: site_of(download), seen, last: now });
    }

    fn progress(&mut self, id: Uuid, downloaded: u64, speed: u64, day: &str, now: Instant) {
        let Some(run) = self.running.get_mut(&id) else { return };
        let step = now.saturating_duration_since(run.last).min(LONGEST_STEP);
        run.last = now;
        // Less than before: it started over, or a part is being fetched again.
        let bytes = downloaded.saturating_sub(run.seen);
        run.seen = downloaded;
        if bytes == 0 {
            return;
        }
        let counts = self.unsaved.entry((day.to_string(), run.site.clone())).or_default();
        counts.bytes += bytes;
        counts.busy_ms += step.as_millis() as u64;
        counts.peak_speed = counts.peak_speed.max(speed);
    }

    /// Returns whether something was counted.
    fn ended(&mut self, id: Uuid, status: DownloadStatus, day: &str) -> bool {
        let Some(run) = self.running.remove(&id) else { return false };
        let counts = self.unsaved.entry((day.to_string(), run.site)).or_default();
        match status {
            DownloadStatus::Completed => counts.completed += 1,
            DownloadStatus::Failed => counts.failed += 1,
            _ => {}
        }
        true
    }
}

impl DownloadDatabase {
    /// Added up with what is there, so the app and a CLI command can both count.
    async fn add_statistics(&self, rows: &HashMap<(String, String), Counts>) -> Result<(), FDownlyError> {
        let mut tx = self.pool().begin().await?;
        for ((day, site), c) in rows {
            sqlx::query(
                r#"
                INSERT INTO statistics (day, site, bytes, completed, failed, busy_ms, peak_speed)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                ON CONFLICT(day, site) DO UPDATE SET
                    bytes = bytes + excluded.bytes,
                    completed = completed + excluded.completed,
                    failed = failed + excluded.failed,
                    busy_ms = busy_ms + excluded.busy_ms,
                    peak_speed = max(peak_speed, excluded.peak_speed)
                "#,
            )
            .bind(day)
            .bind(site)
            .bind(c.bytes as i64)
            .bind(c.completed as i64)
            .bind(c.failed as i64)
            .bind(c.busy_ms as i64)
            .bind(c.peak_speed as i64)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn load_statistics(&self, since: &str) -> Result<Statistics, FDownlyError> {
        let days = sqlx::query("SELECT day, sum(bytes) AS bytes FROM statistics WHERE day >= ? GROUP BY day ORDER BY day")
            .bind(since)
            .fetch_all(self.pool())
            .await?
            .iter()
            .map(|r| StatisticsDay { day: r.get("day"), bytes: r.get::<i64, _>("bytes") as u64 })
            .collect();
        let sites = sqlx::query(
            r#"
            SELECT site, sum(bytes) AS bytes, sum(completed) AS completed, sum(failed) AS failed,
                   sum(busy_ms) AS busy_ms, max(peak_speed) AS peak_speed
            FROM statistics WHERE day >= ? GROUP BY site ORDER BY 2 DESC, site
            "#,
        )
        .bind(since)
        .fetch_all(self.pool())
        .await?
        .iter()
        .map(|r| StatisticsSite {
            site: r.get("site"),
            bytes: r.get::<i64, _>("bytes") as u64,
            completed: r.get::<i64, _>("completed") as u64,
            failed: r.get::<i64, _>("failed") as u64,
            busy_ms: r.get::<i64, _>("busy_ms") as u64,
            peak_speed: r.get::<i64, _>("peak_speed") as u64,
        })
        .collect();
        Ok(Statistics { days, sites })
    }
}

/// What the counting task is asked to do.
pub(crate) enum Request {
    /// Save everything that has happened so far.
    Save(oneshot::Sender<()>),
    Clear(oneshot::Sender<Result<(), FDownlyError>>),
}

impl FDownlyCore {
    /// The last `days` days, today included; `None` for everything.
    pub async fn get_statistics(&self, days: Option<u32>) -> Result<Statistics, FDownlyError> {
        self.save_statistics().await;
        let since = days.map_or(String::new(), |n| {
            let first = Local::now().date_naive() - chrono::Days::new(u64::from(n.max(1) - 1));
            first.format("%Y-%m-%d").to_string()
        });
        self.download_manager.db().load_statistics(&since).await
    }

    pub async fn clear_statistics(&self) -> Result<(), FDownlyError> {
        let (done, wait) = oneshot::channel();
        let _ = self.statistics.send(Request::Clear(done));
        wait.await.unwrap_or_else(|_| Err(FDownlyError::Unknown("The statistics are not being kept".into())))
    }

    /// Returns once everything that has happened so far is saved. Call it
    /// before a process that downloaded something ends.
    pub async fn save_statistics(&self) {
        let (done, wait) = oneshot::channel();
        let _ = self.statistics.send(Request::Save(done));
        let _ = wait.await;
    }

    pub(crate) fn start_statistics(&self, mut requests: mpsc::UnboundedReceiver<Request>) {
        let mut events = self.subscribe();
        let core = self.clone();
        tokio::spawn(async move {
            let mut counter = Counter::default();
            let mut tick = tokio::time::interval(SAVE_EVERY);
            loop {
                tokio::select! {
                    event = events.recv() => match event {
                        Ok(event) => {
                            if core.count(&mut counter, event).await {
                                core.store(&mut counter).await;
                            }
                        }
                        // The next progress makes up for what was missed.
                        Err(RecvError::Lagged(_)) => {}
                        Err(RecvError::Closed) => return,
                    },
                    Some(request) = requests.recv() => {
                        // What was sent before the request comes first.
                        for _ in 0..events.len() {
                            if let Ok(event) = events.try_recv() {
                                core.count(&mut counter, event).await;
                            }
                        }
                        match request {
                            Request::Save(done) => {
                                core.store(&mut counter).await;
                                let _ = done.send(());
                            }
                            Request::Clear(done) => {
                                counter.unsaved.clear();
                                let cleared = sqlx::query("DELETE FROM statistics")
                                    .execute(core.download_manager.db().pool())
                                    .await;
                                let _ = done.send(cleared.map(|_| ()).map_err(Into::into));
                            }
                        }
                    }
                    _ = tick.tick() => core.store(&mut counter).await,
                }
            }
        });
    }

    /// Returns whether a download ended.
    async fn count(&self, counter: &mut Counter, event: CoreEvent) -> bool {
        match event {
            CoreEvent::DownloadStatusChanged { id, status: DownloadStatus::Downloading, .. } => {
                if let Ok(download) = self.get_download(id).await {
                    counter.started(&download, Instant::now());
                }
                false
            }
            CoreEvent::DownloadStatusChanged { status: DownloadStatus::Queued | DownloadStatus::Pending, .. } => false,
            CoreEvent::DownloadStatusChanged { id, status, .. } => counter.ended(id, status, &today()),
            CoreEvent::DownloadRemoved { id } => counter.ended(id, DownloadStatus::Deleted, &today()),
            CoreEvent::DownloadProgress { id, downloaded, speed, .. } => {
                counter.progress(id, downloaded, speed, &today(), Instant::now());
                false
            }
            _ => false,
        }
    }

    async fn store(&self, counter: &mut Counter) {
        counter.unsaved.retain(|_, c| *c != Counts::default());
        if counter.unsaved.is_empty() {
            return;
        }
        if !self.settings.read().await.keep_statistics {
            counter.unsaved.clear();
            return;
        }
        match self.download_manager.db().add_statistics(&counter.unsaved).await {
            Ok(()) => counter.unsaved.clear(),
            // Tried again with the next save.
            Err(e) => tracing::warn!("Could not save the statistics: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn download(url: &str) -> Download {
        Download::new(url.into(), PathBuf::new(), Uuid::nil())
    }

    fn key(day: &str, site: &str) -> (String, String) {
        (day.into(), site.into())
    }

    #[test]
    fn video_servers_count_as_their_site() {
        for (url, site) in [
            ("https://www.example.com/a.zip", "example.com"),
            ("https://rr3---sn-x.googlevideo.com/videoplayback", "youtube.com"),
            ("https://video.xx.fbcdn.net/v.mp4", "facebook.com"),
            ("https://notgooglevideo.com/x", "notgooglevideo.com"),
            ("not a link", "?"),
        ] {
            assert_eq!(site_of(&download(url)), site, "{url}");
        }
    }

    #[test]
    fn counts_only_new_bytes_and_time_spent_receiving() {
        let mut c = Counter::default();
        let mut d = download("https://a.test/f");
        d.downloaded = 1000; // from an earlier session
        let t = Instant::now();
        let at = |s: u64| t + Duration::from_secs(s);
        c.started(&d, t);
        c.progress(d.id, 1500, 500, "d1", at(1));
        c.progress(d.id, 1500, 0, "d1", at(20)); // stalled
        c.progress(d.id, 1700, 900, "d1", at(60)); // at most one step is counted
        c.progress(d.id, 0, 0, "d1", at(61)); // started over
        c.progress(d.id, 300, 100, "d2", at(62)); // the next day
        assert!(c.ended(d.id, DownloadStatus::Completed, "d2"));
        assert!(!c.ended(d.id, DownloadStatus::Completed, "d2"), "counted once");
        assert_eq!(
            c.unsaved[&key("d1", "a.test")],
            Counts { bytes: 700, busy_ms: 3000, peak_speed: 900, ..Default::default() }
        );
        assert_eq!(
            c.unsaved[&key("d2", "a.test")],
            Counts { bytes: 300, busy_ms: 1000, peak_speed: 100, completed: 1, failed: 0 }
        );
    }

    #[test]
    fn a_download_that_only_shares_is_not_counted() {
        let mut c = Counter::default();
        c.progress(Uuid::new_v4(), 5000, 0, "d", Instant::now());
        assert!(c.unsaved.is_empty());
    }

    async fn core() -> (PathBuf, FDownlyCore) {
        let dir = std::env::temp_dir().join(format!("fdownly-statistics-{}", Uuid::new_v4()));
        let store = std::sync::Arc::new(crate::secrets::MemoryStore::new());
        let core = FDownlyCore::with_secret_store(dir.clone(), store).await.unwrap();
        (dir, core)
    }

    async fn run(core: &FDownlyCore, d: &Download, end: DownloadStatus) {
        core.download_manager.db().upsert_download(d).await.unwrap();
        core.emit(CoreEvent::DownloadStatusChanged { id: d.id, status: DownloadStatus::Downloading, error: None });
        core.emit(CoreEvent::DownloadProgress { id: d.id, downloaded: 4096, total: None, speed: 2048, eta: None });
        core.emit(CoreEvent::DownloadStatusChanged { id: d.id, status: end, error: None });
    }

    #[tokio::test]
    async fn statistics_are_kept_added_up_and_cleared() {
        let (dir, core) = core().await;
        run(&core, &download("https://a.test/1"), DownloadStatus::Completed).await;
        run(&core, &download("https://a.test/2"), DownloadStatus::Failed).await;
        run(&core, &download("https://b.test/3"), DownloadStatus::Completed).await;
        let s = core.get_statistics(Some(7)).await.unwrap();
        assert_eq!(s.days.iter().map(|d| (d.day.clone(), d.bytes)).collect::<Vec<_>>(), [(today(), 3 * 4096)]);
        let a = &s.sites[0];
        assert_eq!((a.site.as_str(), a.bytes, a.completed, a.failed, a.peak_speed), ("a.test", 8192, 1, 1, 2048));

        // An older day is outside the range, not gone.
        let old = HashMap::from([(key("2001-01-01", "a.test"), Counts { bytes: 1, ..Default::default() })]);
        core.download_manager.db().add_statistics(&old).await.unwrap();
        assert_eq!(core.get_statistics(Some(1)).await.unwrap().days.len(), 1);
        assert_eq!(core.get_statistics(None).await.unwrap().days.len(), 2);

        core.clear_statistics().await.unwrap();
        assert!(core.get_statistics(None).await.unwrap().sites.is_empty());

        // Switched off: nothing is written.
        let mut settings = core.get_settings().await;
        assert!(settings.keep_statistics);
        settings.keep_statistics = false;
        core.update_settings(settings).await.unwrap();
        assert!(!core.download_manager.db().load_settings().await.unwrap().keep_statistics);
        run(&core, &download("https://a.test/4"), DownloadStatus::Completed).await;
        assert!(core.get_statistics(None).await.unwrap().sites.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
