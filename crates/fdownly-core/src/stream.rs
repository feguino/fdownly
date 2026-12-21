//! Downloading a streaming (HLS/DASH) video: fetch the segments of each track,
//! join them, and turn the result into one playable file.
//!
//! All of it happens in one folder next to the final file. Nothing carries the
//! final name until it is finished, whatever is there is continued from, and
//! deleting the folder is all the cleaning up there is.

use crate::media::StreamSource;
use crate::{engine, is_streaming_url, FDownlyCore, FDownlyError, DownloadTarget};
use fdownly_types::{CoreEvent, Download, DownloadStatus};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};
use uuid::Uuid;

const MAX_CONCURRENT: usize = 8;
const MAX_RETRIES: usize = 3;

/// Which download a stream is for.
pub(crate) enum StreamRecord {
    New(DownloadTarget),
    Existing(Uuid),
}

/// Where a streaming download is put together.
pub(crate) fn temp_dir(destination: &Path, id: Uuid) -> PathBuf {
    destination.join(format!(".dlman_hls_{id}"))
}

fn ffmpeg() -> Option<tokio::process::Command> {
    let mut command = crate::dependencies::command(crate::dependencies::find_tool("ffmpeg")?);
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    Some(command)
}

/// Refuse up front what could not be finished: two tracks need ffmpeg.
pub(crate) async fn check_tools(source: &StreamSource) -> Result<(), FDownlyError> {
    if source.tracks.len() < 2 {
        return Ok(());
    }
    if let Some(mut cmd) = ffmpeg() {
        if cmd.arg("-version").status().await.is_ok_and(|s| s.success()) {
            return Ok(());
        }
    }
    Err(FDownlyError::UnsupportedStream(
        "its video and sound are separate, and joining them needs ffmpeg. Install ffmpeg and try again",
    ))
}

/// How the clocks of a recording's two tracks relate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Clock {
    /// Both files carry the clock of the stream.
    Shared,
    /// The sound has none in its file (a list of files for ffmpeg): it starts
    /// at this moment, in seconds, of the other's.
    SoundAt(f64),
    /// Nothing is known: both start at the same moment.
    Unknown,
}

/// Copy the tracks into one file of the kind `output` is named after. `live`
/// is for recordings.
async fn remux(tracks: &[PathBuf], output: &Path, live: Option<Clock>) -> Result<(), String> {
    let mut command = ffmpeg().ok_or("FFmpeg is missing")?;
    command.arg("-y");
    if tracks.len() == 2 && matches!(live, Some(Clock::Shared | Clock::SoundAt(_))) {
        // They need not start at the same moment: keep to their common clock.
        command.arg("-copyts");
    }
    for (n, track) in tracks.iter().enumerate() {
        if let (1, Some(Clock::SoundAt(start))) = (n, live) {
            command.args(["-itsoffset", &format!("{start:.6}"), "-f", "concat", "-safe", "0"]);
        }
        command.arg("-i").arg(track);
    }
    if tracks.len() == 2 {
        // Only what each one is for: the video may have a sound track too.
        command.args(["-map", "0:v:0", "-map", "1:a:0"]);
    }
    command.args(["-c", "copy"]);
    if live.is_some() {
        // The clock of a live stream started long before the recording.
        command.args(["-avoid_negative_ts", "make_zero"]);
    }
    if output.extension().is_some_and(|e| e == "mp4") {
        command.args(["-movflags", "+faststart"]);
    }
    match command.arg(output).status().await {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("ffmpeg failed ({status})")),
        Err(e) => Err(format!("ffmpeg could not be started: {e}")),
    }
}

/// Make one playable file of the tracks in `dir`.
pub(crate) async fn join(mut tracks: Vec<PathBuf>, dir: &Path, live: Option<Clock>) -> Result<PathBuf, FDownlyError> {
    let extension = tracks[0].extension().and_then(|e| e.to_str()).unwrap_or("mp4").to_string();
    // Segments of fragmented MP4 make a good file as they are, but for a live
    // stream's clock.
    if tracks.len() == 1 && extension != "ts" && live.is_none() {
        return Ok(tracks.remove(0));
    }
    let output = dir.join(format!("out.{}", if extension == "ts" { "mp4" } else { extension.as_str() }));
    match remux(&tracks, &output, live).await {
        Ok(()) => Ok(output),
        // Plays as it is, only less widely.
        Err(e) if tracks.len() == 1 => {
            debug!("{e}; keeping the .{extension} file");
            Ok(tracks.remove(0))
        }
        Err(e) => Err(FDownlyError::InvalidOperation(format!("Could not join video and sound: {e}"))),
    }
}

/// A stream being fetched.
pub(crate) struct StreamTask {
    pub abort: tokio::task::AbortHandle,
    /// Ends a recording, keeping what there is.
    pub stop: CancellationToken,
}

/// What the segments of one download share.
pub(crate) struct StreamFetch {
    pub(crate) core: FDownlyCore,
    pub(crate) id: Uuid,
    pub(crate) client: engine::SiteClient,
    /// Browser cookies and the URL they were read for: sent only to
    /// segments on that same origin, never to other CDN hosts.
    cookies: Option<(String, String)>,
    referrer: Option<String>,
    pub(crate) progress: Progress,
}

pub(crate) struct Progress {
    /// A live stream has no size to expect.
    live: bool,
    start: Instant,
    /// Bytes on disk, those from before this start included.
    bytes: AtomicU64,
    /// Bytes received since this start, for the speed.
    received: AtomicU64,
    /// Sizes known so far, by segment; the total is estimated from them.
    sizes: parking_lot::Mutex<HashMap<usize, u64>>,
    segments: AtomicU64,
    last_event: parking_lot::Mutex<Option<Instant>>,
}

impl Progress {
    /// A segment that was already there.
    pub(crate) fn have(&self, segment: usize, bytes: u64) {
        self.bytes.fetch_add(bytes, Ordering::Relaxed);
        self.sizes.lock().insert(segment, bytes);
    }
}

impl StreamFetch {
    pub fn new(
        core: FDownlyCore,
        id: Uuid,
        client: engine::SiteClient,
        cookies: Option<(String, String)>,
        referrer: Option<String>,
        live: bool,
    ) -> Self {
        let progress = Progress {
            live,
            start: Instant::now(),
            bytes: AtomicU64::new(0),
            received: AtomicU64::new(0),
            sizes: Default::default(),
            segments: AtomicU64::new(0),
            last_event: Default::default(),
        };
        Self { core, id, client, cookies, referrer, progress }
    }

    /// Download `source` into `dir`. Returns the finished file in there.
    pub async fn run(self, source: &StreamSource, dir: &Path) -> Result<PathBuf, FDownlyError> {
        tokio::fs::create_dir_all(dir).await?;
        let tracks = Arc::new(self).fetch_tracks(source, dir).await?;
        join(tracks, dir, None).await
    }

    /// Segments to fetch at once: a site rule can say how many.
    fn connections(&self, source: &StreamSource) -> usize {
        let first = source.tracks.iter().flatten().next();
        first.and_then(|url| self.client.connections(url)).map_or(MAX_CONCURRENT, |n| n as usize)
    }

    /// Fetch every segment and join each track into one file.
    async fn fetch_tracks(self: Arc<Self>, source: &StreamSource, dir: &Path) -> Result<Vec<PathBuf>, FDownlyError> {
        let joined: Vec<PathBuf> =
            (0..source.tracks.len()).map(|t| dir.join(format!("track_{t}.{}", source.extension))).collect();
        let total: usize = source.tracks.iter().map(Vec::len).sum();
        self.progress.segments.store(total as u64, Ordering::Relaxed);
        info!("[stream] {}: {} segments in {} tracks", self.id, total, source.tracks.len());

        let segment_path = |i: usize| dir.join(format!("seg_{i:06}.ts"));
        let failed = |e: tokio::task::JoinError| FDownlyError::Unknown(format!("Segment task failed: {e}"));
        let slots = Arc::new(Semaphore::new(self.connections(source)));
        // Dropping it, as an aborted download does, stops every request.
        let mut set: JoinSet<Result<(), FDownlyError>> = JoinSet::new();
        let mut first = 0;
        for (track, urls) in source.tracks.iter().enumerate() {
            let range = first..first + urls.len();
            first = range.end;
            if let Ok(meta) = tokio::fs::metadata(&joined[track]).await {
                self.progress.have(range.start, meta.len());
                continue;
            }
            for (i, url) in range.zip(urls) {
                let path = segment_path(i);
                if let Ok(meta) = tokio::fs::metadata(&path).await {
                    self.progress.have(i, meta.len());
                    continue;
                }
                let Ok(slot) = slots.clone().acquire_owned().await else { break };
                // One failed for good: the others would be for nothing.
                while let Some(done) = set.try_join_next() {
                    done.map_err(failed)??;
                }
                // A whole track in one file is worth continuing halfway.
                let (fetch, url, keep_partial) = (self.clone(), url.clone(), urls.len() == 1);
                set.spawn(async move {
                    let _slot = slot;
                    fetch.segment(i, &url, &path, keep_partial).await
                });
            }
        }
        while let Some(done) = set.join_next().await {
            done.map_err(failed)??;
        }

        let mut first = 0;
        for (track, urls) in source.tracks.iter().enumerate() {
            let range = first..first + urls.len();
            first = range.end;
            if joined[track].exists() {
                continue;
            }
            // Renamed once complete, so a half-joined track is never continued
            // from. The segments go only after that.
            let partial = dir.join(format!("track_{track}.part"));
            let mut output = tokio::fs::File::create(&partial).await?;
            for i in range.clone() {
                let mut input = tokio::fs::File::open(segment_path(i)).await?;
                tokio::io::copy(&mut input, &mut output).await?;
            }
            output.flush().await?;
            output.sync_all().await?;
            drop(output);
            tokio::fs::rename(&partial, &joined[track]).await?;
            for i in range {
                let _ = tokio::fs::remove_file(segment_path(i)).await;
            }
        }
        Ok(joined)
    }

    /// Fetch one segment, with retries.
    pub(crate) async fn segment(&self, i: usize, url: &str, path: &Path, keep_partial: bool) -> Result<(), FDownlyError> {
        let partial = path.with_extension("part");
        let mut attempt = 0;
        loop {
            let have = if keep_partial { tokio::fs::metadata(&partial).await.map_or(0, |m| m.len()) } else { 0 };
            match self.attempt(i, url, &partial, have).await {
                // Renamed once complete: a resume takes any seg_*.ts file for
                // a whole segment.
                Ok(()) => return Ok(tokio::fs::rename(&partial, path).await?),
                Err(e) => {
                    attempt += 1;
                    if attempt == MAX_RETRIES {
                        return Err(e);
                    }
                    let delay = Duration::from_millis(500 << (attempt - 1));
                    warn!("[stream] Segment {} failed ({e}), retrying in {delay:?}", i + 1);
                    tokio::time::sleep(delay).await;
                }
            }
        }
    }

    /// Fetch `url` into `partial`, after its first `have` bytes if the server can.
    async fn attempt(&self, i: usize, url: &str, partial: &Path, have: u64) -> Result<(), FDownlyError> {
        let mut request = self.client.get(url);
        if let Some((cookies, origin)) = &self.cookies {
            if engine::same_origin(origin, url) {
                request = request.header(reqwest::header::COOKIE, cookies);
            }
        }
        if let Some(referrer) = &self.referrer {
            request = request.header(reqwest::header::REFERER, referrer);
        }
        if have > 0 {
            request = request.header(reqwest::header::RANGE, format!("bytes={have}-"));
        }
        let mut response = request.send().await?;
        let status = response.status();
        if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
            // Nothing after what is there, or another file: start it over.
            let _ = tokio::fs::remove_file(partial).await;
        }
        if !status.is_success() {
            return Err(FDownlyError::ServerError {
                status: status.as_u16(),
                message: format!("Failed to download segment {}", i + 1),
            });
        }
        let range = response.headers().get(reqwest::header::CONTENT_RANGE).and_then(|v| v.to_str().ok());
        let continued = status == reqwest::StatusCode::PARTIAL_CONTENT
            && range.and_then(engine::parse_content_range).is_some_and(|(first, _, _)| first == have);
        let mut file = if continued {
            tokio::fs::OpenOptions::new().append(true).open(partial).await?
        } else {
            tokio::fs::File::create(partial).await?
        };

        let progress = &self.progress;
        let mut written = if continued { have } else { 0 };
        if let Some(rest) = response.content_length() {
            progress.sizes.lock().insert(i, written + rest);
        }
        progress.bytes.fetch_add(written, Ordering::Relaxed);
        let result: Result<(), FDownlyError> = async {
            while let Some(chunk) = response.chunk().await? {
                let len = chunk.len() as u64;
                self.core.download_manager.global_rate_limiter().acquire(len).await;
                file.write_all(&chunk).await?;
                written += len;
                progress.bytes.fetch_add(len, Ordering::Relaxed);
                progress.received.fetch_add(len, Ordering::Relaxed);
                self.report();
            }
            Ok(())
        }
        .await;
        let result = result.and(file.flush().await.map_err(Into::into));
        if result.is_ok() {
            progress.sizes.lock().insert(i, written);
        } else {
            // The next attempt counts it again.
            progress.bytes.fetch_sub(written, Ordering::Relaxed);
        }
        result
    }

    /// Tell the UI how far it is, a few times a second.
    fn report(&self) {
        let p = &self.progress;
        {
            let mut last = p.last_event.lock();
            if last.is_some_and(|l| l.elapsed() < Duration::from_millis(300)) {
                return;
            }
            *last = Some(Instant::now());
        }
        let downloaded = p.bytes.load(Ordering::Relaxed);
        let speed = (p.received.load(Ordering::Relaxed) as f64 / p.start.elapsed().as_secs_f64().max(0.01)) as u64;
        let total = if p.live {
            None
        } else {
            let sizes = p.sizes.lock();
            let average = sizes.values().sum::<u64>() / (sizes.len() as u64).max(1);
            Some((average * p.segments.load(Ordering::Relaxed)).max(downloaded))
        };
        self.core.emit(CoreEvent::DownloadProgress {
            id: self.id,
            downloaded,
            total,
            speed,
            eta: total.and_then(|t| (t - downloaded).checked_div(speed)),
        });
    }
}

impl FDownlyCore {
    /// Run `work`, which makes the finished file in `dir`, as the task of a
    /// stream. Nothing happens when it has one already.
    pub(crate) async fn run_stream(
        &self,
        started: Download,
        dir: PathBuf,
        stop: CancellationToken,
        work: impl std::future::Future<Output = Result<PathBuf, FDownlyError>> + Send + 'static,
    ) {
        let id = started.id;
        let core = self.clone();
        // The lock is held until the task is registered, so it cannot finish first.
        let mut tasks = self.hls_tasks.write().await;
        if tasks.contains_key(&id) {
            return; // resumed twice
        }
        let task = tokio::spawn(async move {
            let result = work.await;
            // Already taken out: it was paused, cancelled or deleted just now.
            if core.hls_tasks.write().await.remove(&id).is_some() {
                core.stream_done(started, &dir, result).await;
            }
        });
        tasks.insert(id, StreamTask { abort: task.abort_handle(), stop });
    }

    /// Give the finished file its place and name, and say how it went.
    async fn stream_done(&self, started: Download, dir: &Path, result: Result<PathBuf, FDownlyError>) {
        let id = started.id;
        let placed = async {
            let file = result?;
            let name = self.stream_filename(&started, &file).await;
            let bytes = tokio::fs::metadata(&file).await.map_or(0, |m| m.len());
            tokio::fs::rename(&file, started.destination.join(&name)).await?;
            let _ = tokio::fs::remove_dir_all(dir).await;
            Ok::<_, FDownlyError>((name, bytes))
        };
        let db = self.download_manager.db();
        let (status, error) = match placed.await {
            Ok((name, bytes)) => {
                info!("Stream complete: {name} ({bytes} bytes)");
                let done = Download { size: Some(bytes), downloaded: bytes, ..started };
                let saved = async {
                    db.set_filename(id, &name).await?;
                    db.save_transfer(&done).await
                };
                if let Err(e) = saved.await {
                    tracing::error!("Could not save finished stream {id}: {e}");
                }
                self.emit(CoreEvent::DownloadProgress { id, downloaded: bytes, total: Some(bytes), speed: 0, eta: Some(0) });
                (DownloadStatus::Completed, None)
            }
            Err(e) => {
                tracing::error!("Stream download failed: {e}");
                (DownloadStatus::Failed, Some(e.to_string()))
            }
        };
        if let Err(e) = db.update_download_status(id, status, error.clone()).await {
            tracing::error!("Could not save the status of stream {id}: {e}");
        }
        self.emit(CoreEvent::DownloadStatusChanged { id, status, error });
    }

    /// The name for the finished `file` of a stream. HLS becomes .mp4 when
    /// ffmpeg is there and stays .ts without it; that name may be taken.
    pub(crate) async fn stream_filename(&self, download: &Download, file: &Path) -> String {
        let is = file.extension().and_then(|e| e.to_str()).unwrap_or_default();
        match download.filename.rsplit_once('.') {
            // An .m4a is an MP4 file with sound only.
            Some((stem, "ts")) if is == "mp4" => {
                self.unique_filename(&download.destination, &format!("{stem}.mp4"), Some(download.id)).await
            }
            Some((stem, "mp4" | "m4a")) if is == "ts" => {
                self.unique_filename(&download.destination, &format!("{stem}.ts"), Some(download.id)).await
            }
            _ => download.filename.clone(),
        }
    }

    /// Stop a running stream and wait until it has stopped. False when it was
    /// not running.
    pub(crate) async fn stop_stream(&self, id: Uuid) -> bool {
        let Some(task) = self.hls_tasks.write().await.remove(&id) else { return false };
        task.abort.abort();
        while !task.abort.is_finished() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        true
    }

    /// Stop a streaming download and delete what it has not finished.
    pub(crate) async fn discard_stream(&self, download: &Download) {
        if !is_streaming_url(&download.url) {
            return;
        }
        self.stop_stream(download.id).await;
        let dir = temp_dir(&download.destination, download.id);
        // A write that was under way, or ffmpeg, may hold a file a moment longer.
        for _ in 0..40 {
            let _ = tokio::fs::remove_dir_all(&dir).await;
            if !dir.exists() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        warn!("Could not delete {:?}", dir);
    }
}
