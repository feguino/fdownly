//! Streaming (HLS) downloads end to end, against a small site with a master
//! playlist of two qualities. High segments are all `H`, low ones all `L`, so
//! the file shows which quality it was made of. Also pause and resume of
//! ordinary downloads through [`FDownlyCore`], which need the same setup.

use super::test_server::{pattern, ServerConfig, TestServer};
use crate::{secrets::MemoryStore, FDownlyCore, FDownlyError, DownloadTarget};
use fdownly_types::{Download, DownloadStatus};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use uuid::Uuid;

const SEGMENTS: usize = 40;
const SEGMENT_LEN: usize = 1000;
const PAGE: &str = "http://page.test/watch";

fn playlist(quality: &str) -> String {
    let segments: String = (0..SEGMENTS).map(|i| format!("#EXTINF:4,\n{quality}/{i}.ts\n")).collect();
    format!("#EXTM3U\n#EXT-X-TARGETDURATION:4\n{segments}#EXT-X-ENDLIST\n")
}

fn page(path: &str) -> Option<String> {
    Some(match path {
        "/master.m3u8" => "#EXTM3U\n\
            #EXT-X-STREAM-INF:BANDWIDTH=5000000,RESOLUTION=1920x1080\nhi.m3u8\n\
            #EXT-X-STREAM-INF:BANDWIDTH=500000,RESOLUTION=640x360\nlo.m3u8\n"
            .into(),
        "/hi.m3u8" => playlist("hi"),
        "/lo.m3u8" => playlist("lo"),
        "/encrypted.m3u8" => playlist("lo").replacen("#EXTINF", "#EXT-X-KEY:METHOD=AES-128,URI=\"key\"\n#EXTINF", 1),
        "/video.mpd" => {
            let quality = |id, height, bw| format!(r#"<Representation id="{id}" height="{height}" bandwidth="{bw}"/>"#);
            format!(
                r#"<MPD mediaPresentationDuration="PT{}S"><Period><AdaptationSet mimeType="video/mp4">
                <SegmentTemplate media="$RepresentationID$/$Number$.ts" initialization="$RepresentationID$/init.ts" duration="1"/>
                {}{}</AdaptationSet></Period></MPD>"#,
                SEGMENTS - 1,
                quality("lo", 360, 500_000),
                quality("hi", 1080, 5_000_000),
            )
        }
        p if p.starts_with("/hi/") => "H".repeat(SEGMENT_LEN),
        p if p.starts_with("/lo/") => "L".repeat(SEGMENT_LEN),
        _ => return None,
    })
}

type Requests = Arc<Mutex<Vec<(String, bool)>>>;

/// Address of the site, and whether each request carried the page as Referer.
async fn site() -> (String, Requests) {
    serve(page).await
}

async fn serve(page: impl Fn(&str) -> Option<String> + Clone + Send + 'static) -> (String, Requests) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let log: Requests = Default::default();
    let requests = log.clone();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let (log, page) = (log.clone(), page.clone());
            tokio::spawn(async move {
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    match stream.read_u8().await {
                        Ok(b) => head.push(b),
                        Err(_) => return,
                    }
                }
                let head = String::from_utf8_lossy(&head).to_string();
                let path = head.split(' ').nth(1).unwrap_or("").to_string();
                log.lock().unwrap().push((path.clone(), head.contains(PAGE)));
                if path.ends_with(".ts") {
                    tokio::time::sleep(Duration::from_millis(60)).await;
                }
                let (status, body) = page(&path).map_or((404, String::new()), |b| (200, b));
                let response =
                    format!("HTTP/1.1 {status} -\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = stream.write_all(response.as_bytes()).await;
            });
        }
    });
    (base, requests)
}

struct TestCore {
    core: FDownlyCore,
    dir: PathBuf,
}

impl TestCore {
    async fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("fdownly-stream-{}", Uuid::new_v4()));
        let core = FDownlyCore::with_secret_store(dir.clone(), Arc::new(MemoryStore::new())).await.unwrap();
        Self { core, dir }
    }

    fn target(&self) -> DownloadTarget {
        DownloadTarget { destination: self.dir.join("out"), queue_id: Uuid::nil(), category_id: None }
    }

    async fn start(&self, url: String, quality: Option<usize>) -> Result<Download, FDownlyError> {
        self.core.download_hls_stream(&url, self.target(), quality, Some("clip.ts".into()), None, None, Some(PAGE.into()), true).await
    }

    fn saved_segments(&self, d: &Download) -> usize {
        let dir = d.destination.join(format!(".dlman_hls_{}", d.id));
        std::fs::read_dir(dir).map_or(0, |files| files.count())
    }

    /// Pause with some segments saved and some still to come.
    async fn pause_partway(&self, d: &Download) {
        while self.saved_segments(d) < 8 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        self.core.pause_download(d.id).await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        let saved = self.saved_segments(d);
        assert!((8..SEGMENTS).contains(&saved), "{saved} segments saved");
    }

    /// The finished file as text.
    async fn finished(&self, id: Uuid) -> String {
        for _ in 0..400 {
            let d = self.core.get_download(id).await.unwrap();
            assert_ne!(d.status, DownloadStatus::Failed, "{:?}", d.error);
            if d.status == DownloadStatus::Completed {
                return std::fs::read_to_string(d.destination.join(&d.filename)).unwrap();
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("did not finish");
    }
}

impl Drop for TestCore {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[tokio::test]
async fn resume_continues_in_the_chosen_quality() {
    let (base, requests) = site().await;
    let t = TestCore::new().await;
    let d = t.start(format!("{base}/master.m3u8"), Some(1)).await.unwrap();
    t.pause_partway(&d).await;
    t.core.resume_download(d.id).await.unwrap();

    assert!(t.finished(d.id).await == "L".repeat(SEGMENTS * SEGMENT_LEN), "another quality got in");
    assert!(requests.lock().unwrap().iter().all(|(_, referer)| *referer), "the Referer was lost");
}

#[tokio::test]
async fn retry_continues_in_the_chosen_quality() {
    let (base, _) = site().await;
    let t = TestCore::new().await;
    let d = t.start(format!("{base}/master.m3u8"), Some(1)).await.unwrap();
    t.pause_partway(&d).await;
    t.core.retry_download(d.id).await.unwrap();
    assert!(t.finished(d.id).await == "L".repeat(SEGMENTS * SEGMENT_LEN));
}

/// "Download later" keeps the choice too.
#[tokio::test]
async fn quality_is_kept_until_a_later_start() {
    let (base, _) = site().await;
    let t = TestCore::new().await;
    let url = format!("{base}/master.m3u8");
    let d = t.core.download_hls_stream(&url, t.target(), Some(1), Some("clip.ts".into()), None, None, None, false).await.unwrap();
    t.core.resume_download(d.id).await.unwrap();
    assert!(t.finished(d.id).await == "L".repeat(SEGMENTS * SEGMENT_LEN));
}

/// Paused by a version that did not save the quality: the segments could be of
/// any, so the file is made of new ones only.
#[tokio::test]
async fn segments_of_unknown_quality_are_not_reused() {
    let (base, _) = site().await;
    let t = TestCore::new().await;
    let d = t.start(format!("{base}/master.m3u8"), Some(1)).await.unwrap();
    t.pause_partway(&d).await;
    let pool = t.core.download_manager.db().pool();
    sqlx::query("UPDATE downloads SET stream = NULL").execute(pool).await.unwrap();
    t.core.resume_download(d.id).await.unwrap();
    assert!(t.finished(d.id).await == "H".repeat(SEGMENTS * SEGMENT_LEN));
}

#[tokio::test]
async fn encrypted_stream_is_refused() {
    let (base, _) = site().await;
    let t = TestCore::new().await;
    let refused = t.start(format!("{base}/encrypted.m3u8"), None).await;
    assert!(matches!(refused, Err(FDownlyError::UnsupportedStream(_))), "{refused:?}");
    assert!(t.core.get_all_downloads().await.unwrap().is_empty(), "nothing is added to the list");
}

/// Deleting a running stream stops it and leaves nothing behind.
#[tokio::test]
async fn deleting_a_running_stream_stops_it() {
    let (base, requests) = site().await;
    let t = TestCore::new().await;
    let d = t.start(format!("{base}/master.m3u8"), Some(1)).await.unwrap();
    while t.saved_segments(&d) < 8 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    t.core.delete_download(d.id, false).await.unwrap();

    tokio::time::sleep(Duration::from_millis(100)).await;
    let asked = requests.lock().unwrap().len();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(requests.lock().unwrap().len(), asked, "still downloading");
    assert!(t.core.get_all_downloads().await.unwrap().is_empty());
    assert_eq!(std::fs::read_dir(&d.destination).unwrap().count(), 0, "left files behind");
}

#[tokio::test]
async fn deleting_a_paused_stream_removes_its_segments() {
    let (base, _) = site().await;
    let t = TestCore::new().await;
    let d = t.start(format!("{base}/master.m3u8"), None).await.unwrap();
    t.pause_partway(&d).await;
    t.core.delete_download(d.id, false).await.unwrap();
    assert_eq!(std::fs::read_dir(&d.destination).unwrap().count(), 0);
}

/// A DASH video, paused and resumed, in the chosen quality.
#[tokio::test]
async fn dash_download() {
    let (base, requests) = site().await;
    let t = TestCore::new().await;
    let d = t.start(format!("{base}/video.mpd"), Some(1)).await.unwrap();
    assert_eq!(d.filename, "clip.mp4");
    t.pause_partway(&d).await;
    t.core.resume_download(d.id).await.unwrap();
    assert!(t.finished(d.id).await == "L".repeat(SEGMENTS * SEGMENT_LEN));
    let log = requests.lock().unwrap();
    assert!(log.iter().any(|(path, _)| path == "/lo/init.ts"));
    assert!(log.iter().all(|(_, referer)| *referer), "the Referer was lost");
}

/// Resuming right after a pause, while the old task is still stopping, used to
/// leave the download "Downloading" with nothing running.
#[tokio::test]
async fn resume_right_after_pause() {
    let body = pattern(4 * 1024 * 1024);
    let mut cfg = ServerConfig::new(body.clone());
    cfg.chunk_delay_ms = 15;
    let server = TestServer::start(cfg).await;
    let t = TestCore::new().await;
    let d = t.core.add_download(&server.url, t.dir.join("out"), Uuid::nil(), None, None, false).await.unwrap();
    t.core.resume_download(d.id).await.unwrap();
    for gap in [300, 0, 20, 100, 250] {
        tokio::time::sleep(Duration::from_millis(gap)).await;
        t.core.pause_download(d.id).await.unwrap();
        tokio::time::sleep(Duration::from_millis(gap)).await;
        t.core.resume_download(d.id).await.unwrap();
    }
    // The last thing asked for wins.
    for gap in [0, 0, 0, 1, 5, 20] {
        t.core.pause_download(d.id).await.unwrap();
        let (resumed, paused) = tokio::join!(t.core.resume_download(d.id), async {
            tokio::time::sleep(Duration::from_millis(gap)).await;
            t.core.pause_download(d.id).await
        });
        resumed.and(paused).unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(t.core.get_download(d.id).await.unwrap().status, DownloadStatus::Paused, "pause after {gap} ms");
    }
    for _ in 0..100 {
        if t.core.transferring_ids().await.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(t.core.transferring_ids().await.is_empty(), "still running after a pause");

    server.config.lock().unwrap().chunk_delay_ms = 0;
    t.core.resume_download(d.id).await.unwrap();
    for _ in 0..200 {
        if t.core.get_download(d.id).await.unwrap().status == DownloadStatus::Completed {
            assert!(std::fs::read(t.dir.join("out").join(&d.filename)).unwrap() == body, "wrong content");
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("stuck: {:?}", t.core.get_download(d.id).await.unwrap().status);
}

/// A pause also ends a wait for a server that has gone quiet.
#[tokio::test]
async fn pause_does_not_wait_for_a_silent_server() {
    let mut cfg = ServerConfig::new(pattern(4 * 1024 * 1024));
    cfg.chunk_delay_ms = 60_000;
    let server = TestServer::start(cfg).await;
    let t = TestCore::new().await;
    let d = t.core.add_download(&server.url, t.dir.join("out"), Uuid::nil(), None, None, true).await.unwrap();
    while server.gets().is_empty() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    t.core.pause_download(d.id).await.unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(t.core.transferring_ids().await.is_empty(), "still running");
}

/// The dialog's link check: a refused HEAD is not "sign-in needed".
#[tokio::test]
async fn link_check_survives_a_refused_head() {
    let mut cfg = ServerConfig::new(pattern(5000));
    cfg.head_status = Some(403);
    let server = TestServer::start(cfg).await;
    let t = TestCore::new().await;
    let info = t.core.probe_links(vec![server.url.clone()]).await.remove(0);
    assert!(!info.requires_auth && info.resumable);
    assert_eq!((info.size, info.filename.as_str()), (Some(5000), "file.bin"));
}

/// The folder, queue and category picked in the dialog are used, also after a
/// resume.
#[tokio::test]
async fn stream_goes_where_it_was_told() {
    let (base, _) = site().await;
    let t = TestCore::new().await;
    let queue = t.core.create_queue("Videos", Default::default()).await.unwrap().id;
    let (folder, category) = (t.dir.join("videos"), Uuid::new_v4());
    let d = t.core.add_download(&format!("{base}/lo.m3u8"), folder.clone(), queue, Some(category), None, true).await.unwrap();
    t.pause_partway(&d).await;
    t.core.resume_download(d.id).await.unwrap();
    t.finished(d.id).await;
    let d = t.core.get_download(d.id).await.unwrap();
    assert_eq!((&d.destination, d.queue_id, d.category_id), (&folder, queue, Some(category)));
    assert!(folder.join(&d.filename).is_file());
}

/// A .ts turned into .mp4 does not replace a file that has that name already.
#[tokio::test]
async fn converted_video_does_not_overwrite() {
    let t = TestCore::new().await;
    let mut d = Download::new("http://a.test/x.m3u8".into(), t.dir.join("out"), Uuid::nil());
    d.filename = "clip.ts".into();
    std::fs::create_dir_all(&d.destination).unwrap();
    let name = |file: &'static str| t.core.stream_filename(&d, std::path::Path::new(file));
    assert_eq!(name("out.mp4").await, "clip.mp4");
    std::fs::write(d.destination.join("clip.mp4"), "mine").unwrap();
    assert_eq!(name("out.mp4").await, "clip (1).mp4");
    assert_eq!(name("track_0.ts").await, "clip.ts");
}

/// A live stream of which every reading shows one more segment. It lists the
/// last five, and ends after `length` of them.
#[derive(Clone)]
struct Live {
    shown: Arc<std::sync::atomic::AtomicUsize>,
    length: usize,
    gone: Arc<std::sync::atomic::AtomicBool>,
}

impl Live {
    fn new(length: usize) -> Self {
        // Adding it reads the playlist twice before the recording does.
        Self { shown: Arc::new(2.into()), length, gone: Default::default() }
    }

    async fn site(&self) -> String {
        let live = self.clone();
        serve(move |path| {
            use std::sync::atomic::Ordering::Relaxed;
            if path != "/live.m3u8" {
                return path.strip_prefix("/s")?.strip_suffix(".ts").map(|n| format!("[{n}]"));
            }
            if live.gone.load(Relaxed) {
                return None;
            }
            let shown = (live.shown.fetch_add(1, Relaxed) + 1).min(live.length);
            let first = shown.saturating_sub(5);
            let list: String = (first..shown).map(|i| format!("#EXTINF:0.1,\ns{i}.ts\n")).collect();
            let end = if shown == live.length { "#EXT-X-ENDLIST\n" } else { "" };
            Some(format!("#EXTM3U\n#EXT-X-TARGETDURATION:0\n#EXT-X-MEDIA-SEQUENCE:{first}\n{list}{end}"))
        })
        .await
        .0 + "/live.m3u8"
    }
}

fn segments(range: std::ops::Range<usize>) -> String {
    range.map(|i| format!("[{i}]")).collect()
}

fn recorded(d: &Download) -> String {
    let dir = d.destination.join(format!(".dlman_hls_{}", d.id));
    std::fs::read_to_string(dir.join("rec_0.ts")).unwrap_or_default()
}

async fn until(what: impl Fn() -> bool) {
    for _ in 0..400 {
        if what() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("did not happen");
}

#[tokio::test]
async fn a_live_stream_is_recorded_until_it_ends() {
    let url = Live::new(9).site().await;
    let t = TestCore::new().await;
    let d = t.start(url, None).await.unwrap();
    assert!(d.live);
    until(|| recorded(&d).contains("[5]")).await;
    // Paused, but not for so long that something is missing.
    t.core.pause_download(d.id).await.unwrap();
    assert!(t.core.get_download(d.id).await.unwrap().live);
    t.core.resume_download(d.id).await.unwrap();
    assert_eq!(t.finished(d.id).await, segments(0..9));
}

#[tokio::test]
async fn a_recording_is_stopped_and_kept() {
    let url = Live::new(1000).site().await;
    let t = TestCore::new().await;
    let d = t.start(url, None).await.unwrap();
    until(|| recorded(&d).contains("[6]")).await;
    t.core.finish_recording(d.id).await.unwrap();
    let file = t.finished(d.id).await;
    assert!(file.starts_with(&segments(0..7)), "{file}");
    assert_eq!(std::fs::read_dir(&d.destination).unwrap().count(), 1, "left files behind");
    assert!(t.core.finish_recording(d.id).await.is_err());
}

/// Also when it is not running: kept by the user, or because the stream was
/// over when it was to go on.
#[tokio::test]
async fn a_paused_recording_is_kept() {
    let live = Live::new(1000);
    let url = live.site().await;
    let t = TestCore::new().await;
    let mut both = Vec::new();
    for _ in 0..2 {
        let d = t.start(url.clone(), None).await.unwrap();
        until(|| !recorded(&d).is_empty()).await;
        t.core.pause_download(d.id).await.unwrap();
        both.push(d);
    }
    live.gone.store(true, std::sync::atomic::Ordering::Relaxed);
    t.core.finish_recording(both[0].id).await.unwrap();
    t.core.resume_download(both[1].id).await.unwrap();
    for d in both {
        assert!(t.finished(d.id).await.starts_with('['));
    }
}

/// A stream that just stops, without saying so.
#[tokio::test]
async fn a_stream_that_vanishes_is_kept() {
    let live = Live::new(1000);
    let url = live.site().await;
    let t = TestCore::new().await;
    let d = t.start(url, None).await.unwrap();
    until(|| recorded(&d).contains("[5]")).await;
    live.gone.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(t.finished(d.id).await.starts_with(&segments(0..6)));
}
