//! Recording a live (HLS) stream: read its playlist again and again, and add
//! each new segment to one growing file per track, until the stream ends or
//! the user stops it.
//!
//! `rec_N.index` says what `rec_N.ts` consists of, a line per segment. It is
//! written after the segment, so a recording that was cut off, by a pause or a
//! crash, continues after the last whole one.

use crate::media::hls::{HlsHandler, LivePage, LiveSegment};
use crate::media::StreamSource;
use crate::stream::{join, temp_dir, Clock, StreamFetch};
use crate::{FDownlyCore, FDownlyError};
use fdownly_types::Download;
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};
use uuid::Uuid;

/// Segments fetched at once, to catch up with a stream that lists many.
const AT_ONCE: usize = 4;
const PLAYLIST_TIMEOUT: Duration = Duration::from_secs(20);
/// Of a stream that goes back further, only this much of the past is taken.
const PAST: Duration = Duration::from_secs(60);
/// How long the playlist may be refused before it counts as gone.
const GONE_AFTER: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 20 });
/// How long a playlist may list nothing new before the stream counts as over.
const STALE_AFTER: Duration = Duration::from_secs(if cfg!(test) { 3 } else { 90 });
/// How long to wait for a connection that dropped.
const OFFLINE_FOR: Duration = Duration::from_secs(if cfg!(test) { 6 } else { 5 * 60 });

/// One segment in the file of a track.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Entry {
    /// `None` for the initialization section of fragmented MP4.
    pub sequence: Option<u64>,
    pub bytes: u64,
    pub ms: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub discontinuity: bool,
    /// The address without its token, which tells segments apart after the
    /// server starts counting anew.
    key: String,
}

fn index_path(dir: &Path, track: usize) -> PathBuf {
    dir.join(format!("rec_{track}.index"))
}

/// What a track's file holds; a line that was cut off does not count.
pub(crate) fn read_index(dir: &Path, track: usize) -> Vec<Entry> {
    let text = std::fs::read_to_string(index_path(dir, track)).unwrap_or_default();
    text.split_inclusive('\n').filter(|l| l.ends_with('\n')).map_while(|l| serde_json::from_str(l).ok()).collect()
}

/// The recorded files, in the order of their tracks.
pub(crate) fn tracks(dir: &Path) -> Vec<PathBuf> {
    (0..2)
        .filter(|t| !read_index(dir, *t).is_empty())
        .filter_map(|t| ["ts", "mp4"].map(|ext| dir.join(format!("rec_{t}.{ext}"))).into_iter().find(|p| p.exists()))
        .collect()
}

fn key_of(url: &str) -> String {
    url.split(['?', '#']).next().unwrap_or(url).to_string()
}

/// The server says that there is no such thing (any more).
pub(crate) fn is_gone(e: &FDownlyError) -> bool {
    matches!(e, FDownlyError::ServerError { status: 401 | 403 | 404 | 410, .. })
}

/// The growing file of one track.
struct Track {
    file: tokio::fs::File,
    index: tokio::fs::File,
    /// The last segment seen, also when it could not be had.
    last: Option<u64>,
    /// The last one in the file.
    written: Option<u64>,
    recent: VecDeque<String>,
    empty: bool,
}

impl Track {
    async fn open(dir: &Path, number: usize, extension: &str) -> Result<(Self, u64), FDownlyError> {
        let mut entries = read_index(dir, number);
        let bytes: u64 = entries.iter().map(|e| e.bytes).sum();
        let path = dir.join(format!("rec_{number}.{extension}"));
        let mut file = tokio::fs::OpenOptions::new().create(true).write(true).truncate(false).open(&path).await?;
        if file.metadata().await?.len() < bytes {
            // Not what was written there: start over.
            entries.clear();
        }
        let bytes: u64 = entries.iter().map(|e| e.bytes).sum();
        file.set_len(bytes).await?;
        file.seek(std::io::SeekFrom::End(0)).await?;
        // Without the line that was cut off.
        let lines: String = entries.iter().map(line_of).collect();
        tokio::fs::write(index_path(dir, number), lines).await?;
        let index = tokio::fs::OpenOptions::new().append(true).open(index_path(dir, number)).await?;
        let recent = entries.iter().rev().take(500).rev().map(|e| e.key.clone()).collect();
        let last = entries.iter().rev().find_map(|e| e.sequence);
        Ok((Self { file, index, last, written: last, recent, empty: entries.is_empty() }, bytes))
    }

    /// What a playlist lists that is not recorded yet.
    fn fresh(&self, page: &LivePage) -> Vec<LiveSegment> {
        let Some(newest) = page.segments.last() else { return Vec::new() };
        let Some(last) = self.last else {
            let whole = page.from_start || page.segments[0].sequence <= 1;
            let mut past = Duration::ZERO;
            let recent = page.segments.iter().rev().take_while(|s| {
                past += s.duration;
                whole || past <= PAST
            });
            let count = recent.count().max(1);
            return page.segments[page.segments.len() - count..].to_vec();
        };
        let new = |s: &&LiveSegment| {
            if newest.sequence >= last { s.sequence > last } else { !self.recent.contains(&key_of(&s.url)) }
        };
        page.segments.iter().filter(new).filter(|s| !s.missing).cloned().collect()
    }

    async fn append(&mut self, segment: &Path, entry: Entry) -> Result<(), FDownlyError> {
        let mut input = tokio::fs::File::open(segment).await?;
        tokio::io::copy(&mut input, &mut self.file).await?;
        self.file.flush().await?;
        self.index.write_all(line_of(&entry).as_bytes()).await?;
        self.index.flush().await?;
        drop(input);
        let _ = tokio::fs::remove_file(segment).await;
        self.last = entry.sequence.or(self.last);
        self.written = entry.sequence.or(self.written);
        self.empty = false;
        self.recent.push_back(entry.key);
        if self.recent.len() > 500 {
            self.recent.pop_front();
        }
        Ok(())
    }
}

fn line_of(entry: &Entry) -> String {
    serde_json::to_string(entry).unwrap_or_default() + "\n"
}

type Headers = Vec<(String, String)>;

impl StreamFetch {
    /// Record until the stream is over or `stop` is set. Returns the finished
    /// file, which has everything recorded so far.
    pub async fn record(
        self,
        source: &StreamSource,
        headers: &Headers,
        dir: &Path,
        stop: &CancellationToken,
    ) -> Result<PathBuf, FDownlyError> {
        tokio::fs::create_dir_all(dir).await?;
        info!("[recording] {}: {} tracks", self.id, source.playlists.len());
        // Two tracks are one stream: when one ends, so does the other.
        let over = stop.child_token();
        let all = source.playlists.iter().enumerate().map(|(track, playlist)| {
            let over = &over;
            let this = &self;
            async move {
                let done = this.record_track(playlist.clone(), headers, track, source.extension, dir, over).await;
                over.cancel();
                done
            }
        });
        futures::future::try_join_all(all).await?;
        finish(dir).await
    }

    async fn record_track(
        &self,
        mut playlist: String,
        headers: &Headers,
        number: usize,
        extension: &str,
        dir: &Path,
        stop: &CancellationToken,
    ) -> Result<(), FDownlyError> {
        let (mut track, bytes) = Track::open(dir, number, extension).await?;
        self.progress.have(number, bytes);
        let handler = HlsHandler::new(self.client.clone());
        let mut headers = headers.clone();
        let mut last_page = Instant::now();
        let mut last_new = Instant::now();
        loop {
            let asked = Instant::now();
            let read = tokio::time::timeout(PLAYLIST_TIMEOUT, handler.live_page(&playlist, &headers));
            let read = tokio::select! {
                _ = stop.cancelled() => return Ok(()),
                read = read => read.unwrap_or(Err(FDownlyError::Timeout)),
            };
            let page = match read {
                Ok(page) => page,
                Err(e @ FDownlyError::UnsupportedStream(_)) => {
                    warn!("[recording] {} ends: {e}", self.id);
                    return Ok(());
                }
                Err(e) => {
                    let gone = is_gone(&e);
                    if gone && last_page.elapsed() >= GONE_AFTER {
                        // Its address may only have expired.
                        let Some((source, new)) = self.core.renew_live(self.id).await else {
                            info!("[recording] {} is over: {e}", self.id);
                            return Ok(());
                        };
                        let Some(next) = source.playlists.get(number) else { return Ok(()) };
                        playlist = next.clone();
                        headers = new;
                        last_page = Instant::now();
                    } else if last_page.elapsed() >= OFFLINE_FOR {
                        warn!("[recording] {} ends without a connection: {e}", self.id);
                        return Ok(());
                    }
                    if wait(stop, Duration::from_secs(2)).await {
                        return Ok(());
                    }
                    continue;
                }
            };
            last_page = Instant::now();

            let fresh = track.fresh(&page);
            let any = !fresh.is_empty();
            if let Some(map) = page.map.as_ref().filter(|_| track.empty && any) {
                let path = dir.join(format!("new_{number}_map.ts"));
                self.segment(number, map, &path, false).await?;
                let bytes = tokio::fs::metadata(&path).await?.len();
                track.append(&path, Entry { sequence: None, bytes, ms: 0, discontinuity: false, key: key_of(map) }).await?;
            }
            let mut got_all = true;
            let mut files = std::pin::pin!(futures::stream::iter(fresh)
                .map(|s| async {
                    let path = dir.join(format!("new_{number}_{}.ts", s.sequence));
                    let done = self.segment(number, &s.url, &path, false).await;
                    (s, path, done)
                })
                .buffered(AT_ONCE));
            loop {
                let next = tokio::select! {
                    biased;
                    _ = stop.cancelled() => return Ok(()),
                    next = files.next() => next,
                };
                let Some((segment, path, done)) = next else { break };
                match done {
                    Ok(()) => {
                        let bytes = tokio::fs::metadata(&path).await?.len();
                        let entry = Entry {
                            sequence: Some(segment.sequence),
                            bytes,
                            ms: segment.duration.as_millis() as u64,
                            // Also after a pause, or a part that was missed.
                            discontinuity: segment.discontinuity
                                || track.written.is_some_and(|w| w + 1 != segment.sequence),
                            key: key_of(&segment.url),
                        };
                        track.append(&path, entry).await?;
                        last_new = Instant::now();
                    }
                    // Too late for this one: the recording goes on without it.
                    Err(e) if is_gone(&e) => {
                        warn!("[recording] {} misses a part: {e}", self.id);
                        track.last = Some(segment.sequence);
                    }
                    Err(e @ FDownlyError::Io(_)) => return Err(e),
                    // No connection: the playlist says what is still to be had.
                    Err(e) => {
                        warn!("[recording] {}: {e}", self.id);
                        got_all = false;
                        break;
                    }
                }
            }
            if page.ended && got_all {
                return Ok(());
            }
            if last_new.elapsed() >= STALE_AFTER.max(page.target * 6) && got_all {
                info!("[recording] {} has had nothing new for a while: it is over", self.id);
                return Ok(());
            }
            let every = if any { page.target } else { page.target / 2 };
            let every = every.clamp(Duration::from_millis(500), Duration::from_secs(10));
            if wait(stop, every.saturating_sub(asked.elapsed())).await {
                return Ok(());
            }
        }
    }
}

/// Wait a moment; true when the recording was stopped meanwhile.
async fn wait(stop: &CancellationToken, time: Duration) -> bool {
    tokio::time::timeout(time, stop.cancelled()).await.is_ok()
}

/// The moment a segment of bare audio starts, in seconds. Such a file has no
/// clock but this ID3 tag in front (RFC 8216, 3.4).
fn audio_clock(head: &[u8]) -> Option<f64> {
    const OWNER: &[u8] = b"com.apple.streaming.transportStreamTimestamp\0";
    if !head.starts_with(b"ID3") {
        return None;
    }
    let at = head.windows(OWNER.len()).position(|w| w == OWNER)? + OWNER.len();
    let ticks = u64::from_be_bytes(head.get(at..at + 8)?.try_into().ok()?);
    Some((ticks & 0x1_FFFF_FFFF) as f64 / 90_000.0)
}

/// A part of bare audio without a gap in it.
struct Stretch {
    start: f64,
    seconds: f64,
    bytes: u64,
}

/// `starts` has the clock of each segment.
fn stretches(entries: &[Entry], starts: &[f64]) -> Vec<Stretch> {
    let mut all: Vec<Stretch> = Vec::new();
    for (entry, start) in entries.iter().zip(starts) {
        let seconds = entry.ms as f64 / 1000.0;
        match all.last_mut() {
            // The clock starts anew after 26 hours: no gap either.
            Some(s) if *start < s.start || start - (s.start + s.seconds) < 0.5 => {
                s.seconds += seconds;
                s.bytes += entry.bytes;
            }
            _ => all.push(Stretch { start: *start, seconds, bytes: entry.bytes }),
        }
    }
    all
}

/// Put bare audio on the clock of the video next to it: a list of files for
/// ffmpeg takes the place of `sound`. Other audio has the clock inside.
async fn set_clock(dir: &Path, sound: &mut PathBuf) -> Result<Clock, FDownlyError> {
    let entries = read_index(dir, 1);
    let mut file = tokio::fs::File::open(&*sound).await?;
    let mut starts = Vec::with_capacity(entries.len());
    let mut at = 0;
    for entry in &entries {
        let mut head = vec![0; entry.bytes.min(512) as usize];
        file.seek(std::io::SeekFrom::Start(at)).await?;
        file.read_exact(&mut head).await?;
        let Some(start) = audio_clock(&head) else {
            let bare = head.starts_with(b"ID3") || matches!(head[..], [0xFF, b, ..] if b & 0xF0 == 0xF0);
            return Ok(if bare { Clock::Unknown } else { Clock::Shared });
        };
        starts.push(start);
        at += entry.bytes;
    }
    let all = stretches(&entries, &starts);
    let Some(first) = all.first().map(|s| s.start) else { return Ok(Clock::Shared) };
    let mut list = String::from("ffconcat version 1.0\n");
    file.seek(std::io::SeekFrom::Start(0)).await?;
    for (n, stretch) in all.iter().enumerate() {
        let name = format!("sound_{n}.aac");
        let mut part = tokio::fs::File::create(dir.join(&name)).await?;
        tokio::io::copy(&mut (&mut file).take(stretch.bytes), &mut part).await?;
        part.flush().await?;
        list += &format!("file {name}\n");
        if let Some(next) = all.get(n + 1) {
            list += &format!("duration {:.6}\n", next.start - stretch.start);
        }
    }
    *sound = dir.join("sound.ffconcat");
    tokio::fs::write(&*sound, list).await?;
    Ok(Clock::SoundAt(first))
}

/// Make one playable file of what is recorded.
async fn finish(dir: &Path) -> Result<PathBuf, FDownlyError> {
    let mut tracks = tracks(dir);
    if tracks.is_empty() {
        return Err(FDownlyError::InvalidOperation("Nothing was recorded".into()));
    }
    let clock = match tracks.get_mut(1) {
        Some(sound) => set_clock(dir, sound).await?,
        None => Clock::Shared,
    };
    join(tracks, dir, Some(clock)).await
}

impl FDownlyCore {
    /// Whether some of this download is a recording.
    pub(crate) fn has_recording(&self, download: &Download) -> bool {
        !tracks(&temp_dir(&download.destination, download.id)).is_empty()
    }

    /// Stop recording a live stream and keep what there is as the finished
    /// file, whether it is being recorded, paused or failed.
    pub async fn finish_recording(&self, id: Uuid) -> Result<(), FDownlyError> {
        self.stop_waiting(id).await;
        if let Some(task) = self.hls_tasks.read().await.get(&id) {
            task.stop.cancel();
            return Ok(());
        }
        let download = self.get_download(id).await?;
        if !self.has_recording(&download) {
            return Err(FDownlyError::InvalidOperation("Nothing was recorded".into()));
        }
        self.finish_recording_now(download).await
    }

    /// Make the finished file of a recording that is not running.
    pub(crate) async fn finish_recording_now(&self, download: Download) -> Result<(), FDownlyError> {
        let dir = temp_dir(&download.destination, download.id);
        self.run_stream(download, dir.clone(), CancellationToken::new(), async move { finish(&dir).await }).await;
        Ok(())
    }

    /// The address of a site's live stream, asked for again. `None` when it is
    /// over, or was not found through a site.
    pub(crate) async fn renew_live(&self, id: Uuid) -> Option<(StreamSource, Headers)> {
        let mut d = self.get_download(id).await.ok()?;
        let request = d.social_request.clone()?;
        let route = self.download_manager.route();
        let (video, format) = crate::social::take_format(&request.page, &request.quality, &route).await.ok()?;
        if !video.live {
            return None;
        }
        let choice = self.use_format(&mut d, &video, &format).await.ok()??;
        self.save_video(&d, Some(choice.clone())).await.ok()?;
        let media = Self::stream_of(&d);
        let client = self.download_manager.client().ok()?.for_site(&d.url);
        let resolver = crate::media::MediaResolver::new(client);
        let source = resolver.get_source(&media, &choice.variant).await.ok()?;
        Some((source, resolver.build_headers(&media)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn bare_audio_is_put_on_the_clock_of_its_tags() {
        let segment = |seconds: u64| {
            let mut bytes = b"ID3\x04\0\0\0\0\0\x3fPRIV\0\0\0\x35\0\0com.apple.streaming.transportStreamTimestamp\0".to_vec();
            bytes.extend((seconds * 90_000).to_be_bytes());
            bytes.extend([0xFF, 0xF1, 0, 0]);
            bytes
        };
        assert_eq!(audio_clock(&segment(4833)), Some(4833.0));
        assert_eq!(audio_clock(&[0xFF, 0xF1, 0x50]), None);

        // Two segments, a pause of a minute, and one more.
        let dir = std::env::temp_dir().join(format!("fdownly-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut sound = dir.join("rec_1.ts");
        let parts = [segment(100), segment(105), segment(170)];
        std::fs::write(&sound, parts.concat()).unwrap();
        let entry = |p: &Vec<u8>| Entry { sequence: Some(1), bytes: p.len() as u64, ms: 5000, discontinuity: false, key: "a".into() };
        std::fs::write(index_path(&dir, 1), parts.iter().map(|p| line_of(&entry(p))).collect::<String>()).unwrap();
        assert_eq!(set_clock(&dir, &mut sound).await.unwrap(), Clock::SoundAt(100.0));
        let list = std::fs::read_to_string(&sound).unwrap();
        assert_eq!(list, "ffconcat version 1.0\nfile sound_0.aac\nduration 70.000000\nfile sound_1.aac\n");
        assert_eq!(std::fs::read(dir.join("sound_0.aac")).unwrap(), parts[..2].concat());
        assert_eq!(std::fs::read(dir.join("sound_1.aac")).unwrap(), parts[2]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn page(first: u64, count: u64, from_start: bool) -> LivePage {
        let segment = |i| LiveSegment {
            sequence: i,
            url: format!("http://x.test/{i}.ts?token={first}"),
            duration: Duration::from_secs(10),
            discontinuity: false,
            missing: false,
        };
        LivePage {
            map: None,
            segments: (first..first + count).map(segment).collect(),
            target: Duration::from_secs(10),
            from_start,
            ended: false,
        }
    }

    #[tokio::test]
    async fn only_new_segments_are_taken() {
        let dir = std::env::temp_dir().join(format!("fdownly-rec-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let (mut track, _) = Track::open(&dir, 0, "ts").await.unwrap();
        let fresh = |t: &Track, p: LivePage| t.fresh(&p).iter().map(|s| s.sequence).collect::<Vec<_>>();
        assert_eq!(fresh(&track, page(100, 20, false)).len(), 6, "the last minute");
        assert_eq!(fresh(&track, page(100, 20, true)).len(), 20);
        assert_eq!(fresh(&track, page(0, 20, false)).len(), 20, "listed from its start");

        let entry = |i: u64| Entry {
            sequence: Some(i),
            bytes: 3,
            ms: 10_000,
            discontinuity: false,
            key: format!("http://x.test/{i}.ts"),
        };
        for i in [118, 119] {
            std::fs::write(dir.join("seg"), "abc").unwrap();
            track.append(&dir.join("seg"), entry(i)).await.unwrap();
        }
        assert_eq!(fresh(&track, page(110, 12, false)), [120, 121]);
        assert_eq!(fresh(&track, page(0, 3, false)), [0, 1, 2], "the server counts anew");

        // Cut off while writing: what is whole stays.
        drop(track);
        let append = |name: &str, text: &str| {
            use std::io::Write;
            std::fs::OpenOptions::new().append(true).open(dir.join(name)).unwrap().write_all(text.as_bytes()).unwrap()
        };
        append("rec_0.ts", "half");
        append("rec_0.index", "{\"sequence\":120,");
        let (track, bytes) = Track::open(&dir, 0, "ts").await.unwrap();
        assert_eq!((track.last, bytes), (Some(119), 6));
        assert_eq!(std::fs::read_to_string(dir.join("rec_0.ts")).unwrap(), "abcabc");
        assert_eq!(read_index(&dir, 0).len(), 2);
        assert_eq!(tracks(&dir), [dir.join("rec_0.ts")]);
        drop(track);
        let _ = std::fs::remove_dir_all(dir);
    }
}
