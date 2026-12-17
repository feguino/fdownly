//! End-to-end engine tests against [`TestServer`].
//!
//! Each test runs a real `DownloadTask` (HTTP, segment files, SQLite, merge)
//! and checks the two things users see: the file on disk is byte-for-byte the
//! server's file, and the reported size/progress match it.

use super::test_server::{pattern, ServerConfig, TestServer};
use super::{ConnectionLimiter, DownloadDatabase, DownloadTask, RateLimiter};
use fdownly_types::{CoreEvent, Download, DownloadStatus, Segment};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tokio::sync::broadcast;
use uuid::Uuid;

pub struct Harness {
    pub dir: PathBuf,
    pub db: DownloadDatabase,
    pub events: broadcast::Sender<CoreEvent>,
    pub download: Download,
    /// Largest `downloaded` in any progress event so far.
    pub max_progress: Arc<std::sync::atomic::AtomicU64>,
    pub limiter: Option<ConnectionLimiter>,
    /// Speed limit shared by all downloads.
    pub global: RateLimiter,
    pub credentials: Option<(String, String)>,
    /// Stands in for a file-sharing site.
    pub share_base: Option<String>,
}

impl Harness {
    pub async fn new(url: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("fdownly-engine-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = DownloadDatabase::new(dir.join("db.sqlite")).await.unwrap();
        let mut download = Download::new(url.to_string(), dir.join("out"), Uuid::new_v4());
        download.filename = "file.bin".into();
        db.upsert_download(&download).await.unwrap();
        let (events, mut rx) = broadcast::channel::<CoreEvent>(4096);
        let max_progress = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let max = max_progress.clone();
        tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(CoreEvent::DownloadProgress { downloaded, .. }) => {
                        max.fetch_max(downloaded, std::sync::atomic::Ordering::Relaxed);
                    }
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(_) => break,
                }
            }
        });
        Self { dir, db, events, download, max_progress, limiter: None, global: RateLimiter::unlimited(), credentials: None, share_base: None }
    }

    /// Run one task to its end, then reload the download from the database.
    pub async fn run(&mut self, segments: u32, max_retries: u32) -> Result<(), String> {
        let mut task = DownloadTask::new_with_credentials(
            self.download.clone(),
            self.dir.join("temp"),
            reqwest::Client::new(),
            RateLimiter::unlimited(),
            self.db.clone(),
            self.events.clone(),
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            segments,
            max_retries,
            0,
            self.credentials.clone(),
        );
        task = task.with_global_rate_limiter(self.global.clone()).with_share_base(self.share_base.clone());
        if let Some(limiter) = &self.limiter {
            task = task.with_connection_limiter(limiter.clone());
        }
        let result = task.run().await.map_err(|e| e.to_string());
        self.reload().await;
        result
    }

    pub async fn reload(&mut self) {
        let id = self.download.id;
        self.download = self.db.load_all_downloads().await.unwrap().into_iter().find(|d| d.id == id).unwrap();
    }

    pub fn output(&self) -> Option<Vec<u8>> {
        std::fs::read(self.dir.join("out").join("file.bin")).ok()
    }

    /// The last progress event sent for this download.
    pub fn assert_completed_exactly(&self, body: &[u8]) {
        assert_eq!(self.download.status, DownloadStatus::Completed, "error: {:?}", self.download.error);
        let out = self.output().expect("output file");
        assert_eq!(out.len(), body.len(), "file length");
        assert!(out == body, "file content differs from the server's file");
        assert_eq!(self.download.size, Some(body.len() as u64), "reported size");
        assert_eq!(self.download.downloaded, body.len() as u64, "reported downloaded bytes");
        let peak = self.max_progress.load(std::sync::atomic::Ordering::Relaxed);
        assert!(peak <= body.len() as u64, "progress reached {peak} of {} bytes", body.len());
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const MIB: usize = 1024 * 1024;

#[tokio::test]
async fn multi_segment_download_is_exact() {
    let body = pattern(3 * MIB + 12_345);
    let server = TestServer::start(ServerConfig::new(body.clone())).await;
    let mut h = Harness::new(&server.url).await;
    h.run(4, 2).await.unwrap();
    h.assert_completed_exactly(&body);
    assert!(server.gets().iter().all(|r| r.range.is_some()), "segments use ranges");
}

/// The global speed limit is one budget for all downloads together.
#[tokio::test]
async fn global_speed_limit_is_shared_by_downloads() {
    let body = pattern(300_000);
    let server = TestServer::start(ServerConfig::new(body.clone())).await;
    let limit = RateLimiter::new(300_000);
    let (mut a, mut b) = (Harness::new(&server.url).await, Harness::new(&server.url).await);
    a.global = limit.clone();
    b.global = limit;
    let start = std::time::Instant::now();
    let (ra, rb) = tokio::join!(a.run(2, 1), b.run(2, 1));
    ra.unwrap();
    rb.unwrap();
    // 600 kB at 300 kB/s, less the 300 kB the bucket starts with.
    assert!(start.elapsed().as_millis() >= 850, "took {:?}", start.elapsed());
    a.assert_completed_exactly(&body);
    b.assert_completed_exactly(&body);
}

/// B6: the server says it supports ranges but answers every GET with the
/// whole file. Each segment used to store the full body.
#[tokio::test]
async fn server_ignoring_ranges_falls_back_to_one_connection() {
    let body = pattern(3 * MIB);
    let mut cfg = ServerConfig::new(body.clone());
    cfg.honor_ranges = false;
    let server = TestServer::start(cfg).await;
    let mut h = Harness::new(&server.url).await;
    h.run(4, 2).await.unwrap();
    h.assert_completed_exactly(&body);
}

/// A connection drops mid-segment; the retry must continue, not double count.
#[tokio::test]
async fn interrupted_segment_resumes_without_double_counting() {
    let body = pattern(3 * MIB);
    let mut cfg = ServerConfig::new(body.clone());
    cfg.cut_after = Some(300_000);
    cfg.cut_times = 2;
    let server = TestServer::start(cfg).await;
    let mut h = Harness::new(&server.url).await;
    h.run(4, 3).await.unwrap();
    h.assert_completed_exactly(&body);
}

/// B6: a single-connection download is interrupted, then resumed, but the
/// server ignores the resume range and sends the whole file again.
#[tokio::test]
async fn resume_against_server_without_ranges_restarts_cleanly() {
    let body = pattern(MIB / 2);
    let mut cfg = ServerConfig::new(body.clone());
    cfg.advertise_ranges = false;
    cfg.honor_ranges = false;
    cfg.cut_after = Some(200_000);
    cfg.cut_times = 1;
    let server = TestServer::start(cfg).await;
    let mut h = Harness::new(&server.url).await;
    let _ = h.run(1, 0).await; // first attempt is cut short
    h.download.status = DownloadStatus::Queued;
    h.run(1, 0).await.unwrap();
    h.assert_completed_exactly(&body);
}

/// The server promises more bytes than it sends. That is a failure, not a
/// completed download with a wrong size.
#[tokio::test]
async fn short_body_is_not_reported_complete() {
    let body = pattern(MIB / 4);
    let mut cfg = ServerConfig::new(body.clone());
    cfg.claimed_length = Some(body.len() as u64 + 50_000);
    cfg.advertise_ranges = false;
    let server = TestServer::start(cfg).await;
    let mut h = Harness::new(&server.url).await;
    let result = h.run(1, 1).await;
    assert!(result.is_err(), "must fail");
    assert_ne!(h.download.status, DownloadStatus::Completed);
}

/// 503 with `Retry-After: 1`, twice: the engine waits as asked (the
/// configured delay is 0, so any wait comes from the header) and finishes.
#[tokio::test]
async fn retry_after_is_honored() {
    let body = pattern(MIB / 2);
    let mut cfg = ServerConfig::new(body.clone());
    cfg.fail_statuses = vec![503, 429];
    cfg.retry_after_secs = Some(1);
    let server = TestServer::start(cfg).await;
    let mut h = Harness::new(&server.url).await;
    h.run(1, 3).await.unwrap();
    h.assert_completed_exactly(&body);
    let gets = server.gets();
    assert_eq!(gets.len(), 3, "two refusals, then the download");
    for pair in gets.windows(2) {
        let gap = pair[1].at - pair[0].at;
        assert!(gap >= std::time::Duration::from_millis(900), "retried after {gap:?}");
    }
}

/// Retries are limited: a server that keeps refusing fails the download.
#[tokio::test]
async fn retries_give_up_after_the_limit() {
    let body = pattern(1000);
    let mut cfg = ServerConfig::new(body);
    cfg.fail_statuses = vec![503; 10];
    let server = TestServer::start(cfg).await;
    let mut h = Harness::new(&server.url).await;
    let err = h.run(1, 2).await.unwrap_err();
    assert!(err.contains("503"), "{err}");
    assert_eq!(h.download.status, DownloadStatus::Failed);
    assert_eq!(server.gets().len(), 3, "first try + 2 retries");
}

/// Interrupt a download, then change the file on the server.
async fn interrupted(cfg: ServerConfig, segments: u32) -> (TestServer, Harness) {
    let server = TestServer::start(cfg).await;
    let mut h = Harness::new(&server.url).await;
    assert!(h.run(segments, 0).await.is_err(), "first attempt is cut short");
    h.download.status = DownloadStatus::Queued;
    (server, h)
}

/// The file has an ETag and is unchanged: the resume sends `If-Range` and
/// continues where it stopped.
#[tokio::test]
async fn unchanged_file_resumes_with_if_range() {
    let body = pattern(MIB / 2);
    let mut cfg = ServerConfig::new(body.clone());
    cfg.etag = Some("\"v1\"".into());
    cfg.cut_after = Some(200_000);
    cfg.cut_times = 1;
    let (server, mut h) = interrupted(cfg, 1).await;
    h.run(1, 0).await.unwrap();
    h.assert_completed_exactly(&body);
    let last = server.gets().pop().unwrap();
    assert_eq!(last.if_range.as_deref(), Some("\"v1\""));
    assert!(last.range.as_deref().is_some_and(|r| r != "bytes=0-"), "resumed: {:?}", last.range);
}

/// The file was replaced (new ETag) between attempts: the old part is
/// dropped and the new file is downloaded whole, never a mix of both.
#[tokio::test]
async fn changed_file_with_new_etag_starts_over() {
    let old = pattern(MIB / 2);
    let mut cfg = ServerConfig::new(old.clone());
    cfg.etag = Some("\"v1\"".into());
    cfg.last_modified = Some("Wed, 21 Oct 2015 07:28:00 GMT".into());
    cfg.cut_after = Some(200_000);
    cfg.cut_times = 1;
    let (server, mut h) = interrupted(cfg, 1).await;
    let new: Vec<u8> = old.iter().map(|b| b.wrapping_add(1)).collect();
    {
        let mut c = server.config.lock().unwrap();
        c.body = new.clone();
        c.etag = Some("\"v2\"".into());
    }
    h.run(1, 0).await.unwrap();
    h.assert_completed_exactly(&new);
}

/// No validators, but the size changed: a segment's `Content-Range` total
/// gives it away and the download starts over with the new size.
#[tokio::test]
async fn changed_size_without_validators_starts_over() {
    let old = pattern(3 * MIB);
    let mut cfg = ServerConfig::new(old);
    cfg.cut_after = Some(100_000);
    cfg.cut_times = 1;
    let (server, mut h) = interrupted(cfg, 4).await;
    let new = pattern(3 * MIB + 777);
    server.config.lock().unwrap().body = new.clone();
    h.run(4, 0).await.unwrap();
    h.assert_completed_exactly(&new);
}

/// Two downloads from one server with 4 segments each, capped at 3
/// connections to that server: never more than 3 open at once.
#[tokio::test]
async fn per_host_cap_limits_open_connections() {
    let body = pattern(2 * MIB);
    let mut cfg = ServerConfig::new(body.clone());
    cfg.chunk_delay_ms = 2;
    let server = TestServer::start(cfg).await;
    let limiter = ConnectionLimiter::new(fdownly_types::ConnectionLimits { max_total: 0, max_per_host: 3 });
    let mut a = Harness::new(&server.url).await;
    let mut b = Harness::new(&server.url).await;
    a.limiter = Some(limiter.clone());
    b.limiter = Some(limiter.clone());
    let (ra, rb) = tokio::join!(a.run(4, 0), b.run(4, 0));
    ra.unwrap();
    rb.unwrap();
    a.assert_completed_exactly(&body);
    b.assert_completed_exactly(&body);
    let peak = server.peak_connections.lock().unwrap().1;
    assert!(peak <= 3, "peak {peak} connections");
    assert_eq!(limiter.open(&server.url), (0, 0), "all slots released");
}

// ---------------------------------------------------------------------------
// Mirrors (docs/multi-mirror.md §7)
// ---------------------------------------------------------------------------

impl Harness {
    /// Expect this content: makes the download verified.
    pub fn expect_hash(&mut self, body: &[u8]) {
        use sha2::Digest;
        let hex: String = sha2::Sha256::digest(body).iter().map(|b| format!("{b:02x}")).collect();
        self.download.checksum = Some(fdownly_types::Checksum::parse(&hex, None).unwrap());
    }

    pub async fn add_mirror(&self, url: &str, priority: i32) -> Uuid {
        let m = fdownly_types::DownloadMirror {
            id: Uuid::new_v4(),
            download_id: self.download.id,
            url: url.to_string(),
            enabled: true,
            priority,
            max_connections: None,
            validation: fdownly_types::MirrorValidation::Pending,
            size: None,
            last_error: None,
            checked_at: None,
            created_at: chrono::Utc::now(),
        };
        self.db.save_mirror(&m).await.unwrap();
        m.id
    }

    pub async fn mirror(&self, id: Uuid) -> fdownly_types::DownloadMirror {
        self.db.load_mirror(id).await.unwrap().unwrap()
    }
}

/// GETs that carried a segment range (not the one-byte validation probe).
fn segment_gets(server: &TestServer) -> usize {
    server.gets().iter().filter(|r| r.range.as_deref().is_some_and(|r| r != "bytes=0-0")).count()
}

fn slow(body: &[u8]) -> ServerConfig {
    let mut cfg = ServerConfig::new(body.to_vec());
    cfg.chunk_delay_ms = 1;
    cfg
}

/// Verified download, primary + two mirrors: all three serve segments and
/// the file is exact.
#[tokio::test]
async fn verified_mirrors_share_the_work() {
    let body = pattern(6 * MIB + 321);
    let primary = TestServer::start(slow(&body)).await;
    let a = TestServer::start(slow(&body)).await;
    let b = TestServer::start(slow(&body)).await;
    let mut h = Harness::new(&primary.url).await;
    h.expect_hash(&body);
    h.add_mirror(&a.url, 0).await;
    h.add_mirror(&b.url, 1).await;
    h.run(2, 2).await.unwrap();
    h.assert_completed_exactly(&body);
    for (name, s) in [("primary", &primary), ("a", &a), ("b", &b)] {
        assert!(segment_gets(s) > 0, "{name} served no segments");
    }
    assert!(h.download.segments.len() > 2, "split into pieces for the pool");
}

/// A mirror with another file and one that ignores ranges are tested and
/// never used for segments.
#[tokio::test]
async fn incompatible_mirrors_are_never_mixed_in() {
    let body = pattern(3 * MIB);
    let primary = TestServer::start(ServerConfig::new(body.clone())).await;
    let other = TestServer::start(ServerConfig::new(pattern(3 * MIB + 10))).await;
    let mut cfg = ServerConfig::new(body.clone());
    cfg.honor_ranges = false;
    let whole = TestServer::start(cfg).await;
    let mut h = Harness::new(&primary.url).await;
    h.expect_hash(&body);
    let other_id = h.add_mirror(&other.url, 0).await;
    let whole_id = h.add_mirror(&whole.url, 1).await;
    h.run(4, 1).await.unwrap();
    h.assert_completed_exactly(&body);
    assert_eq!(segment_gets(&other), 0);
    assert_eq!(segment_gets(&whole), 0);
    assert_eq!(h.mirror(other_id).await.validation, fdownly_types::MirrorValidation::Incompatible);
    assert_eq!(h.mirror(whole_id).await.validation, fdownly_types::MirrorValidation::NoRanges);
}

/// A mirror that keeps dropping connections is taken out; its segments,
/// with the bytes it already wrote, finish on the primary.
#[tokio::test]
async fn failing_mirror_hands_its_segments_over() {
    let body = pattern(4 * MIB);
    let primary = TestServer::start(slow(&body)).await;
    let mut cfg = slow(&body);
    cfg.cut_after = Some(64 * 1024);
    cfg.cut_times = 1000;
    let flaky = TestServer::start(cfg).await;
    let mut h = Harness::new(&primary.url).await;
    h.expect_hash(&body);
    let id = h.add_mirror(&flaky.url, 0).await;
    h.run(2, 1).await.unwrap();
    h.assert_completed_exactly(&body);
    assert!(segment_gets(&flaky) > 0, "the mirror was used");
    assert_eq!(h.mirror(id).await.validation, fdownly_types::MirrorValidation::Unreachable);
}

/// Unverified: the primary fails for good after writing some bytes. The
/// download restarts on the mirror; the file has only the mirror's bytes.
#[tokio::test]
async fn unverified_download_restarts_on_a_mirror() {
    let primary_body = pattern(MIB / 2);
    let mirror_body: Vec<u8> = primary_body.iter().map(|b| b.wrapping_add(7)).collect();
    let mut cfg = ServerConfig::new(primary_body);
    cfg.cut_after = Some(100_000);
    cfg.cut_times = 1000;
    let primary = TestServer::start(cfg).await;
    let mirror = TestServer::start(ServerConfig::new(mirror_body.clone())).await;
    let mut h = Harness::new(&primary.url).await;
    let id = h.add_mirror(&mirror.url, 0).await;
    h.run(1, 0).await.unwrap();
    h.assert_completed_exactly(&mirror_body);
    assert_eq!(h.db.load_mirror_set(h.download.id).await.unwrap().active_source, Some(id));
}

/// The primary is down from the start (its size probe fails too): the
/// mirror is used.
#[tokio::test]
async fn primary_down_from_the_start() {
    let body = pattern(300_000);
    let mirror = TestServer::start(ServerConfig::new(body.clone())).await;
    let mut h = Harness::new("http://127.0.0.1:9/file.bin").await;
    h.add_mirror(&mirror.url, 0).await;
    h.run(1, 0).await.unwrap();
    h.assert_completed_exactly(&body);
}

/// Saved credentials and browser cookies go to the primary's origin only.
#[tokio::test]
async fn credentials_and_cookies_stay_on_the_primary() {
    let body = pattern(3 * MIB);
    let primary = TestServer::start(slow(&body)).await;
    let mirror = TestServer::start(slow(&body)).await;
    let mut h = Harness::new(&primary.url).await;
    h.expect_hash(&body);
    h.download.cookies = Some("session=secret".into());
    h.credentials = Some(("user".into(), "pass".into()));
    h.add_mirror(&mirror.url, 0).await;
    h.run(2, 1).await.unwrap();
    h.assert_completed_exactly(&body);
    assert!(segment_gets(&mirror) > 0);
    assert!(mirror.requests().iter().all(|r| r.authorization.is_none() && r.cookie.is_none()), "leaked to mirror");
    assert!(primary.gets().iter().any(|r| r.authorization.is_some() && r.cookie.is_some()));
}

/// A server that cannot be reached ends the download
/// as failed: it used to stay `Downloading` for ever.
#[tokio::test]
async fn failing_before_the_first_byte_is_recorded() {
    let closed = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap();
    let mut h = Harness::new(&format!("http://{closed}/file.bin")).await;
    assert!(h.run(4, 0).await.is_err());
    assert_eq!(h.download.status, DownloadStatus::Failed);
    assert!(h.download.error.is_some());
}

/// Put a finished but not joined download of `body` in two parts on disk.
async fn two_finished_parts(h: &mut Harness, body: &[u8]) -> [PathBuf; 2] {
    let half = body.len() / 2;
    h.download.segments = vec![Segment::new(0, 0, half as u64 - 1), Segment::new(1, half as u64, body.len() as u64 - 1)];
    for s in &mut h.download.segments {
        s.complete = true;
        s.downloaded = s.size();
    }
    h.download.size = Some(body.len() as u64);
    h.download.downloaded = body.len() as u64;
    h.db.upsert_download(&h.download).await.unwrap();
    let temp = h.dir.join("temp");
    std::fs::create_dir_all(&temp).unwrap();
    let parts = [0, 1].map(|i| temp.join(format!("{}_segment_{i}.part", h.download.id)));
    std::fs::write(&parts[0], &body[..half]).unwrap();
    std::fs::write(&parts[1], &body[half..]).unwrap();
    parts
}

fn merge_file(h: &Harness) -> PathBuf {
    super::download_task::merge_path(&h.download.destination, h.download.id)
}

/// The app died while joining: the first part is in the merge file and gone,
/// the second was copied halfway. The next start finishes without the network.
#[tokio::test]
async fn interrupted_merge_continues() {
    let body = pattern(3 * MIB);
    let server = TestServer::start(ServerConfig::new(body.clone())).await;
    let mut h = Harness::new(&server.url).await;
    let parts = two_finished_parts(&mut h, &body).await;
    std::fs::create_dir_all(&h.download.destination).unwrap();
    std::fs::write(merge_file(&h), &body[..2 * MIB]).unwrap();
    std::fs::remove_file(&parts[0]).unwrap();

    h.run(2, 0).await.unwrap();
    h.assert_completed_exactly(&body);
    assert!(server.requests().is_empty(), "nothing had to be downloaded");
    assert!(!merge_file(&h).exists() && !parts[1].exists(), "left files behind");
}

/// A part is gone for good, which older versions left after a failed merge
/// together with half a file under the final name. Only that part is fetched.
#[tokio::test]
async fn lost_part_is_downloaded_again() {
    let body = pattern(3 * MIB);
    let server = TestServer::start(ServerConfig::new(body.clone())).await;
    let mut h = Harness::new(&server.url).await;
    let parts = two_finished_parts(&mut h, &body).await;
    std::fs::create_dir_all(&h.download.destination).unwrap();
    std::fs::write(h.download.destination.join("file.bin"), &body[..1000]).unwrap();
    std::fs::remove_file(&parts[0]).unwrap();

    h.run(2, 0).await.unwrap();
    h.assert_completed_exactly(&body);
    let half = body.len() / 2;
    assert_eq!(server.gets().len(), 1);
    assert_eq!(server.gets()[0].range, Some(format!("bytes=0-{}", half - 1)));
}

/// Joining fails (here a folder has the file's name): the download is marked
/// failed, nothing is lost, and a retry after fixing it finishes.
#[tokio::test]
async fn failed_merge_can_be_retried() {
    let body = pattern(3 * MIB);
    let server = TestServer::start(ServerConfig::new(body.clone())).await;
    let mut h = Harness::new(&server.url).await;
    let blocker = h.download.destination.join("file.bin").join("in the way");
    std::fs::create_dir_all(&blocker).unwrap();
    h.run(4, 0).await.unwrap_err();
    assert_eq!(h.download.status, DownloadStatus::Failed);
    let gets = server.gets().len();

    std::fs::remove_dir_all(h.download.destination.join("file.bin")).unwrap();
    h.run(4, 0).await.unwrap();
    h.assert_completed_exactly(&body);
    assert_eq!(server.gets().len(), gets, "the retry downloaded again");
}

/// Pre-signed links answer HEAD with 403 but serve the file.
#[tokio::test]
async fn refused_head_falls_back_to_get() {
    let body = pattern(3 * MIB);
    for status in [403, 405] {
        let mut cfg = ServerConfig::new(body.clone());
        cfg.head_status = Some(status);
        cfg.etag = Some("\"v1\"".into());
        let server = TestServer::start(cfg).await;
        let mut h = Harness::new(&server.url).await;
        h.run(4, 0).await.unwrap();
        h.assert_completed_exactly(&body);
        assert_eq!(h.download.segments.len(), 4, "ranges were not noticed");
        assert_eq!(h.db.load_validators(h.download.id).await.unwrap().0.as_deref(), Some("\"v1\""));
    }
}

/// Another download finished just now and removed the empty shared folder.
#[tokio::test]
async fn shared_folder_removed_before_the_first_part() {
    let body = pattern(3 * MIB);
    let mut cfg = ServerConfig::new(body.clone());
    cfg.head_delay_ms = 300;
    let server = TestServer::start(cfg).await;
    let mut h = Harness::new(&server.url).await;
    let temp = h.dir.join("temp");
    let remover = tokio::spawn(async move {
        while !temp.exists() {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        std::fs::remove_dir(&temp).unwrap();
    });
    h.run(2, 0).await.unwrap();
    remover.await.unwrap();
    h.assert_completed_exactly(&body);
}

/// When GET is refused too, the file really needs a sign-in.
#[tokio::test]
async fn refused_get_asks_for_a_sign_in() {
    let mut cfg = ServerConfig::new(pattern(1000));
    cfg.head_status = Some(403);
    cfg.fail_statuses = vec![401; 4];
    let server = TestServer::start(cfg).await;
    let mut h = Harness::new(&server.url).await;
    let error = h.run(1, 0).await.unwrap_err();
    assert!(error.to_lowercase().contains("auth"), "{error}");
    assert_eq!(server.gets().len(), 1);
}

/// MEGA and others never answer HEAD.
#[tokio::test]
async fn unanswered_head_falls_back_to_get() {
    let body = pattern(3 * MIB);
    let mut cfg = ServerConfig::new(body.clone());
    cfg.head_delay_ms = 600_000;
    let server = TestServer::start(cfg).await;
    let mut h = Harness::new(&server.url).await;
    h.run(4, 0).await.unwrap();
    h.assert_completed_exactly(&body);
    assert_eq!(h.download.segments.len(), 4, "ranges were not noticed");

    let dir = h.dir.join("core");
    let core = crate::FDownlyCore::with_secret_store(dir, Arc::new(crate::secrets::MemoryStore::new())).await.unwrap();
    let info = core.probe_links(vec![server.url.clone()]).await.remove(0);
    assert_eq!((info.error, info.size, info.resumable), (None, Some(body.len() as u64), true));
}

async fn core(h: &Harness) -> crate::FDownlyCore {
    let store = Arc::new(crate::secrets::MemoryStore::new());
    crate::FDownlyCore::with_secret_store(h.dir.join("core"), store).await.unwrap()
}

/// SharePoint and others send a sign-in page to anyone but the browser.
#[tokio::test]
async fn links_behind_a_sign_in_use_the_browser_session() {
    let body = pattern(5000);
    let mut cfg = ServerConfig::new(body.clone());
    cfg.login_cookie = Some("FedAuth=1");
    let server = TestServer::start(cfg).await;
    let mut h = Harness::new(&server.url).await;
    let core = core(&h).await;

    let page = core.probe_link(&server.url, None, None).await;
    assert!(page.content_type.unwrap().starts_with("text/html"));
    assert!(!core.can_fetch(&server.url, None, None).await);

    let (cookies, referrer) = (Some("FedAuth=1"), Some("http://127.0.0.1/library"));
    let file = core.probe_link(&server.url, cookies, referrer).await;
    assert_eq!((file.error, file.size, file.content_type), (None, Some(5000), None));
    assert!(core.can_fetch(&server.url, cookies, referrer).await);
    assert!(server.requests().iter().rev().take(2).all(|r| r.referer.as_deref() == referrer));

    h.download.cookies = cookies.map(str::to_string);
    h.run(1, 0).await.unwrap();
    h.assert_completed_exactly(&body);
}

#[tokio::test]
async fn a_web_page_in_answer_to_head_is_not_the_file() {
    let body = pattern(3 * MIB);
    let mut cfg = ServerConfig::new(body.clone());
    cfg.head_page = true;
    let server = TestServer::start(cfg).await;
    let mut h = Harness::new(&server.url).await;
    let info = core(&h).await.probe_link(&server.url, None, None).await;
    assert_eq!((info.size, info.content_type), (Some(body.len() as u64), None));
    h.run(4, 0).await.unwrap();
    h.assert_completed_exactly(&body);
}

#[tokio::test]
async fn only_a_clear_refusal_keeps_a_download_in_the_browser() {
    let mut cfg = ServerConfig::new(pattern(10));
    cfg.fail_statuses = vec![403, 404, 410, 429, 503];
    let server = TestServer::start(cfg).await;
    let h = Harness::new(&server.url).await;
    let core = core(&h).await;
    let mut answers = Vec::new();
    for _ in 0..6 {
        answers.push(core.can_fetch(&server.url, None, None).await);
    }
    assert_eq!(answers, [false, false, false, true, true, true]);
}

#[test]
fn referrers_to_other_sites_hold_only_the_origin() {
    use super::http_client::referrer_for;
    let page = "https://u:p@a.test/list?token=1#top";
    assert_eq!(referrer_for("https://a.test/f", page).as_deref(), Some("https://a.test/list?token=1"));
    assert_eq!(referrer_for("https://b.test/f", page).as_deref(), Some("https://a.test/"));
    assert_eq!(referrer_for("http://a.test/f", page), None);
    assert_eq!(referrer_for("https://a.test/f", "chrome-extension://x/y"), None);
}

/// A MEGA file behind a server that plays both its API and its storage.
async fn mega(body: &[u8], change: impl FnOnce(&mut ServerConfig)) -> (Harness, TestServer) {
    let (link, attributes, encrypted) = crate::share::encrypt_for_test("a.bin", body);
    let mut cfg = ServerConfig::new(encrypted);
    cfg.advertise_ranges = false;
    cfg.post_answers = vec![format!(r#"[{{"s":{},"at":"{attributes}","g":"URL"}}]"#, body.len())];
    change(&mut cfg);
    let server = TestServer::start(cfg).await;
    let mut h = Harness::new(&link).await;
    h.share_base = Some(server.url.clone());
    (h, server)
}

fn posts(server: &TestServer) -> usize {
    server.requests().iter().filter(|r| r.method == "POST").count()
}

#[tokio::test]
async fn mega_files_are_decrypted() {
    // Segments that do not start on a cipher block, and more than one
    // full-size chunk of the checksum.
    for (len, segments) in [(7 * MIB + 5, 3), (1000, 4)] {
        let body = pattern(len);
        let (mut h, server) = mega(&body, |_| {}).await;
        h.run(segments, 0).await.unwrap();
        h.assert_completed_exactly(&body);
        assert_eq!(h.download.final_url, None, "the address is temporary");
        assert!(server.requests().iter().all(|r| r.method != "HEAD"));
        assert_eq!(posts(&server), 1);
    }
}

/// Cut connections continue at any byte, with the same address.
#[tokio::test]
async fn mega_downloads_continue_after_a_cut() {
    let body = pattern(3 * MIB);
    let (mut h, server) = mega(&body, |cfg| {
        cfg.cut_after = Some(100_003);
        cfg.cut_times = 5;
    })
    .await;
    // The first run gives up, the second one resumes with a new address.
    h.run(2, 1).await.unwrap_err();
    h.run(2, 3).await.unwrap();
    h.assert_completed_exactly(&body);
    let starts = server.gets().into_iter().map(|r| r.range.unwrap()[6..].split('-').next().unwrap().parse::<u64>().unwrap());
    assert!(starts.into_iter().any(|start| start % 16 != 0), "no resume inside a cipher block");
    assert_eq!(posts(&server), 2);
}

#[tokio::test]
async fn an_expired_mega_address_is_replaced() {
    let body = pattern(3 * MIB);
    let (mut h, server) = mega(&body, |cfg| cfg.fail_statuses = vec![404, 403]).await;
    h.run(2, 0).await.unwrap();
    h.assert_completed_exactly(&body);
    assert!(posts(&server) >= 2);

    // New addresses that do not work either are not asked for forever.
    let (mut h, server) = mega(&body, |cfg| cfg.fail_statuses = vec![404; 50]).await;
    assert!(h.run(1, 0).await.unwrap_err().contains("expired"));
    assert_eq!(posts(&server), 4);
}

#[tokio::test]
async fn a_damaged_mega_file_is_not_kept() {
    let body = pattern(2 * MIB);
    for segments in [1, 3] {
        let (mut h, server) = mega(&body, |cfg| cfg.body[1_500_000] ^= 1).await;
        assert!(h.run(segments, 0).await.unwrap_err().contains("damaged"));
        assert_eq!(h.download.status, DownloadStatus::Failed);
        assert_eq!(h.output(), None);
        assert!(std::fs::read_dir(h.dir.join("out")).unwrap().next().is_none(), "the damaged file was left behind");
        server.config.lock().unwrap().body[1_500_000] ^= 1;
        h.run(segments, 0).await.unwrap();
        h.assert_completed_exactly(&body);
    }
}

#[tokio::test]
async fn mega_says_why_it_refuses() {
    let body = pattern(1000);
    for (answer, expected) in [
        ("[-9]", "does not exist"),
        ("-16", "blocked"),
        (r#"[{"e":-17,"tl":3000}]"#, "in 50 minutes"),
        ("{}", "does not understand"),
    ] {
        let (mut h, _server) = mega(&body, |cfg| cfg.post_answers = vec![answer.into()]).await;
        let error = h.run(1, 0).await.unwrap_err();
        assert!(error.starts_with("MEGA: ") && error.contains(expected), "{error}");
        assert_eq!(h.download.status, DownloadStatus::Failed);
    }
    // Busy once, then fine.
    let (mut h, server) = mega(&body, |cfg| cfg.post_answers.insert(0, "-3".into())).await;
    h.run(1, 0).await.unwrap();
    h.assert_completed_exactly(&body);
    assert_eq!(posts(&server), 2);
    // The storage server refuses, whatever the number of retries.
    let (mut h, server) = mega(&body, |cfg| cfg.fail_statuses = vec![509; 9]).await;
    assert!(h.run(1, 5).await.unwrap_err().contains("transfer limit"));
    assert_eq!(server.gets().len(), 1);
}

/// A MediaFire file behind a server that plays the site and its storage.
async fn mediafire(body: &[u8], change: impl FnOnce(&mut ServerConfig)) -> (Harness, TestServer) {
    use sha2::Digest;
    let hash: String = sha2::Sha256::digest(body).iter().map(|b| format!("{b:02x}")).collect();
    let mut cfg = ServerConfig::new(body.to_vec());
    cfg.pages = vec![
        ("/get_info.php?quick_key=abcdefghijk1234&", format!(r#"{{"response":{{"file_info":{{"filename":"a.zip","size":"{}","hash":"{hash}","password_protected":"no"}}}}}}"#, body.len())),
        ("/file/abcdefghijk1234", r#"<a href="URL" id="downloadButton">"#.into()),
    ];
    change(&mut cfg);
    let server = TestServer::start(cfg).await;
    let mut h = Harness::new("https://www.mediafire.com/file/abcdefghijk1234/a.zip/file").await;
    h.share_base = Some(server.url.trim_end_matches("/file.bin").into());
    (h, server)
}

#[tokio::test]
async fn mediafire_links_give_the_file_not_the_page() {
    let body = pattern(3 * MIB + 5);
    let (mut h, server) = mediafire(&body, |_| {}).await;
    h.run(3, 0).await.unwrap();
    h.assert_completed_exactly(&body);
    assert_eq!(h.download.segments.len(), 3);
    assert_eq!(h.download.final_url, None, "the address is temporary");
    assert!(server.requests().iter().all(|r| r.method == "GET"));
}

/// An expired address leads to a web page, which is never saved as the file.
#[tokio::test]
async fn a_web_page_is_not_saved_as_a_mediafire_file() {
    let body = pattern(5000);
    let (mut h, server) = mediafire(&body, |cfg| cfg.pages.push(("/file.bin", "<html>Expired</html>".into()))).await;
    assert!(h.run(2, 0).await.unwrap_err().contains("expired"));
    assert_eq!(h.output(), None);
    assert_eq!(server.requests().iter().filter(|r| r.path == "/file.bin").count(), 4);
    server.config.lock().unwrap().pages.pop();
    h.run(2, 0).await.unwrap();
    h.assert_completed_exactly(&body);

    let (mut h, server) = mediafire(&body, |cfg| cfg.body[77] ^= 1).await;
    assert!(h.run(1, 0).await.unwrap_err().starts_with("MediaFire: the downloaded file is damaged"));
    assert_eq!(h.output(), None);
    server.config.lock().unwrap().body[77] ^= 1;
    h.run(1, 0).await.unwrap();
    h.assert_completed_exactly(&body);
}

#[tokio::test]
async fn mediafire_says_why_it_refuses() {
    for (page, answer, expected) in [
        (0, r#"{"response":{"error":110,"result":"Error"}}"#, "does not exist"),
        (0, r#"{"response":{"file_info":{"password_protected":"yes"}}}"#, "password"),
        (1, "<html>Are you a robot?</html>", "did not offer the file"),
    ] {
        let (mut h, _server) = mediafire(&pattern(10), |cfg| cfg.pages[page].1 = answer.into()).await;
        let error = h.run(1, 0).await.unwrap_err();
        assert!(error.starts_with("MediaFire: ") && error.contains(expected), "{error}");
    }
}

/// A link to a site that serves the file itself.
async fn shared(link: &str, body: &[u8], pages: Vec<(&'static str, String)>) -> (Harness, TestServer) {
    let mut cfg = ServerConfig::new(body.to_vec());
    cfg.pages = pages;
    let server = TestServer::start(cfg).await;
    let mut h = Harness::new(link).await;
    h.share_base = Some(server.url.trim_end_matches("/file.bin").into());
    (h, server)
}

#[tokio::test]
async fn dropbox_and_pixeldrain_links_give_the_file() {
    let body = pattern(3 * MIB);
    let (mut h, server) = shared("https://www.dropbox.com/scl/fi/abc/a.zip?rlkey=k&dl=0", &body, vec![]).await;
    h.run(3, 0).await.unwrap();
    h.assert_completed_exactly(&body);
    assert_eq!((h.download.segments.len(), &h.download.final_url), (3, &None));
    assert!(server.requests().iter().all(|r| r.path == "/scl/fi/abc/a.zip?rlkey=k&dl=1"));

    let info = format!(r#"{{"name":"a.zip","size":{},"availability":"","can_download":true}}"#, body.len());
    let (mut h, _server) = shared("https://pixeldrain.com/u/abc12345", &body, vec![("/api/file/abc12345/info", info)]).await;
    h.run(3, 0).await.unwrap();
    h.assert_completed_exactly(&body);
    for (info, expected) in [
        (r#"{"success":false,"value":"not_found"}"#, "does not exist"),
        (r#"{"size":1,"availability":"file_rate_limited_captcha_required"}"#, "a person"),
        ("<html>", "did not offer"),
    ] {
        let (mut h, _server) = shared("https://pixeldrain.com/u/abc12345", &body, vec![("/info", info.into())]).await;
        let error = h.run(1, 0).await.unwrap_err();
        assert!(error.starts_with("Pixeldrain: ") && error.contains(expected), "{error}");
    }
}

/// Large Google Drive files come after a page that says they are not checked
/// for viruses.
#[tokio::test]
async fn google_drive_files_and_their_warning_page() {
    let link = "https://drive.google.com/file/d/abc/view?usp=sharing";
    let body = pattern(3 * MIB);
    let (mut h, _server) = shared(link, &body, vec![]).await;
    h.run(2, 0).await.unwrap();
    h.assert_completed_exactly(&body);

    let warning = r#"<form id="download-form" action="https://x/download"><input type="submit" value="Download anyway"/><input type="hidden" name="id" value="abc"><input type="hidden" name="confirm" value="t"><input type="hidden" name="uuid" value="u-1"></form>"#;
    let (mut h, server) = shared(link, &body, vec![("export=download", warning.into())]).await;
    h.run(2, 0).await.unwrap();
    h.assert_completed_exactly(&body);
    assert_eq!(server.gets().last().unwrap().path, "/download?id=abc&confirm=t&uuid=u-1");

    for (page, expected) in [("<title>Google Drive - Quota exceeded</title>", "too many people"), ("<html>", "did not offer")] {
        let (mut h, _server) = shared(link, &body, vec![("/download", page.into())]).await;
        let error = h.run(1, 0).await.unwrap_err();
        assert!(error.starts_with("Google Drive: ") && error.contains(expected), "{error}");
        assert_eq!(h.output(), None);
    }
}

/// Sites that need a browser say so, and nothing is asked of them.
#[tokio::test]
async fn browser_only_sites_say_what_to_do() {
    let mut h = Harness::new("https://www.4shared.com/zip/abc/a.html").await;
    let error = h.run(1, 0).await.unwrap_err();
    assert!(error.starts_with("4shared: ") && error.contains("browser"), "{error}");
    assert_eq!(h.download.status, DownloadStatus::Failed);
}
