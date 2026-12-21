//! Playing a download that is not finished. A player may ask for any part of
//! it: what is on disk is read from there, wherever it is, and the rest is
//! asked of the server right away, without saving it a second time.

use crate::engine::{merge_path, parse_content_range, same_origin};
use crate::media::hls::LivePage;
use crate::share::ShareLink;
use crate::stream::temp_dir;
use crate::{is_streaming_url, recording, FDownlyCore, FDownlyError};
use fdownly_types::{Download, DownloadStatus, MediaProtocol};
use futures::stream::BoxStream;
use futures::StreamExt;
use reqwest::header::{CONTENT_RANGE, COOKIE, RANGE, REFERER};
use reqwest::{Response, StatusCode};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use uuid::Uuid;

const CHUNK: u64 = 256 * 1024;
/// Asked of the server at once: the download may have the next part by then.
const DIRECT: u64 = 8 * 1024 * 1024;
/// Closer than this to what is being downloaded, waiting is quicker.
const NEAR: u64 = 2 * 1024 * 1024;
const NEAR_PATIENCE: Duration = Duration::from_secs(3);
const PATIENCE: Duration = Duration::from_secs(60);

/// What a player opens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Playable {
    pub name: String,
    /// A playlist (HLS) rather than one file.
    pub stream: bool,
    /// The sound is a file of its own.
    pub sound: bool,
    /// It is the finished file.
    pub finished: bool,
}

/// One of the things a player asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaPart {
    File,
    Sound,
    /// A segment of a track of a stream.
    Segment(usize, usize),
    /// The growing file of a track that is being recorded.
    Recording(usize),
}

pub type MediaBytes = BoxStream<'static, Result<Vec<u8>, FDownlyError>>;

/// The playlists of the streams being played, by download.
pub(crate) type Pages = Arc<tokio::sync::Mutex<HashMap<Uuid, Arc<Vec<LivePage>>>>>;

/// Files a player can be expected to know.
pub fn is_media(name: &str) -> bool {
    const KNOWN: [&str; 21] = [
        "mp4", "m4v", "mov", "webm", "mkv", "avi", "wmv", "flv", "mpg", "mpeg", "ts", "m2ts", "ogv", "3gp", "mp3", "m4a",
        "aac", "ogg", "opus", "flac", "wav",
    ];
    name.rsplit_once('.').is_some_and(|(_, ext)| KNOWN.contains(&ext.to_ascii_lowercase().as_str()))
}

fn not_yet(why: &str) -> FDownlyError {
    FDownlyError::InvalidOperation(why.into())
}

/// The finished file is made of the parts, not equal to them.
fn is_converted(d: &Download) -> bool {
    d.social_audio.is_some() || d.audio_convert.is_some()
}

/// The file of a torrent to play: the largest one a player knows.
fn torrent_file(d: &Download) -> Option<&fdownly_types::TorrentFile> {
    let files = &d.torrent.as_ref()?.files;
    files.iter().filter(|f| f.selected && is_media(&f.path)).max_by_key(|f| f.size)
}

impl FDownlyCore {
    /// How to play a download, finished or not.
    pub async fn playable(&self, id: Uuid) -> Result<Playable, FDownlyError> {
        let d = self.get_download(id).await?;
        let mut name = d.filename.clone();
        let finished = d.status == DownloadStatus::Completed;
        if d.torrent.is_some() {
            let file = torrent_file(&d).ok_or_else(|| not_yet("This torrent has no video or music"))?;
            name = file.path.rsplit('/').next().unwrap_or(&file.path).into();
            return Ok(Playable { name, stream: false, sound: false, finished: false });
        }
        if finished {
            return Ok(Playable { name, stream: false, sound: false, finished });
        }
        if is_streaming_url(&d.url) {
            if crate::streaming_protocol(&d.url) != MediaProtocol::Hls {
                return Err(not_yet("This kind of stream can only be played once it is finished"));
            }
            let recorded = !recording::read_index(&temp_dir(&d.destination, id), 0).is_empty();
            if d.live && !recorded {
                return Err(not_yet("Nothing is recorded yet. Try again in a moment"));
            }
            return Ok(Playable { name, stream: true, sound: false, finished });
        }
        // Not known before the first start.
        if d.size.is_none() || Self::needs_lookup(&d) {
            return Err(not_yet("Start the download first"));
        }
        Ok(Playable { name, stream: false, sound: d.social_audio.is_some(), finished })
    }

    /// The length of a part, when it is known before reading it. `finished` is
    /// what [`Playable`] said: the finished file can be another one.
    pub async fn media_size(&self, id: Uuid, part: MediaPart, finished: bool) -> Result<Option<u64>, FDownlyError> {
        let d = self.get_download(id).await?;
        let on_disk = |path: PathBuf| async move { Ok(Some(tokio::fs::metadata(path).await?.len())) };
        match part {
            MediaPart::File if d.torrent.is_some() => Ok(torrent_file(&d).map(|f| f.size)),
            MediaPart::File if finished => on_disk(d.destination.join(&d.filename)).await,
            MediaPart::File if d.status == DownloadStatus::Completed && is_converted(&d) => {
                Err(not_yet("The download has finished"))
            }
            MediaPart::File => d.size.map(Some).ok_or_else(|| not_yet("The size is not known yet")),
            MediaPart::Sound => {
                let url = d.social_audio.clone().ok_or_else(|| not_yet("The download has finished"))?;
                let response = self.ask(&d, &url, Some((0, 0))).await?;
                Ok(range_of(&response).and_then(|(_, total)| total))
            }
            MediaPart::Segment(..) => Ok(None),
            MediaPart::Recording(track) => {
                let recorded = recording::tracks(&temp_dir(&d.destination, id)).into_iter().nth(track);
                on_disk(recorded.ok_or_else(|| not_yet("The recording has finished"))?).await
            }
        }
    }

    /// The bytes of a part, from `start` to `end` (the last one).
    pub async fn read_media(&self, id: Uuid, part: MediaPart, start: u64, end: u64) -> Result<MediaBytes, FDownlyError> {
        let d = self.get_download(id).await?;
        match part {
            MediaPart::File if d.torrent.is_some() => {
                let index = torrent_file(&d).map(|f| f.index).ok_or_else(|| not_yet("Nothing to play"))?;
                let mut file = self.torrents.read_file(id, index).await?;
                file.seek(std::io::SeekFrom::Start(start)).await?;
                Ok(read_on(file.take(end + 1 - start)))
            }
            MediaPart::File => Ok(Reader::new(self.clone(), id, start, end).stream()),
            MediaPart::Sound => {
                let url = d.social_audio.clone().ok_or_else(|| not_yet("The download has finished"))?;
                Ok(self.pass_on(self.ask(&d, &url, Some((start, end))).await?))
            }
            MediaPart::Segment(track, n) => {
                let pages = self.pages(&d).await?;
                let page = pages.get(track).ok_or_else(|| not_yet("No such track"))?;
                let count = |p: &LivePage| p.segments.len() + usize::from(p.map.is_some());
                let file: usize = pages[..track].iter().map(count).sum::<usize>() + n;
                let saved = temp_dir(&d.destination, id).join(format!("seg_{file:06}.ts"));
                if let Ok(file) = tokio::fs::File::open(saved).await {
                    return Ok(read_on(file));
                }
                let url = match (&page.map, n) {
                    (Some(map), 0) => Some(map),
                    (map, n) => page.segments.get(n - usize::from(map.is_some())).map(|s| &s.url),
                };
                let url = url.ok_or_else(|| not_yet("No such segment"))?;
                Ok(self.pass_on(self.ask(&d, url, None).await?))
            }
            MediaPart::Recording(track) => {
                let recorded = recording::tracks(&temp_dir(&d.destination, id)).into_iter().nth(track);
                let mut file = tokio::fs::File::open(recorded.ok_or_else(|| not_yet("The recording has finished"))?).await?;
                file.seek(std::io::SeekFrom::Start(start)).await?;
                Ok(read_on(file.take(end + 1 - start)))
            }
        }
    }

    /// A playlist of a stream for the player: the main one, or a track's.
    pub async fn media_playlist(&self, id: Uuid, track: Option<usize>) -> Result<String, FDownlyError> {
        let d = self.get_download(id).await?;
        if d.live {
            let dir = temp_dir(&d.destination, id);
            return match track {
                None => Ok(main_playlist(recording::tracks(&dir).len(), None)),
                Some(track) => {
                    let entries = recording::read_index(&dir, track);
                    if entries.is_empty() { Err(not_yet("The recording has finished")) } else { Ok(recorded_playlist(&entries, track)) }
                }
            };
        }
        let pages = self.pages(&d).await?;
        match track {
            None => {
                let choice = self.download_manager.db().load_stream_choice(id).await?;
                Ok(main_playlist(pages.len(), choice.and_then(|c| c.variant.codecs).as_deref()))
            }
            Some(track) => pages.get(track).map(|p| track_playlist(p, track)).ok_or_else(|| not_yet("No such track")),
        }
    }

    /// Nobody plays this download any more.
    pub async fn stop_playing(&self, id: Uuid) {
        self.playing.lock().await.remove(&id);
    }

    /// What the playlists of the chosen quality list.
    async fn pages(&self, d: &Download) -> Result<Arc<Vec<LivePage>>, FDownlyError> {
        let mut playing = self.playing.lock().await;
        if let Some(pages) = playing.get(&d.id) {
            return Ok(pages.clone());
        }
        let choice = self.download_manager.db().load_stream_choice(d.id).await?;
        let choice = choice.ok_or_else(|| not_yet("Start the download first"))?;
        let mut media = Self::stream_of(d);
        media.referrer = media.referrer.or(choice.referrer);
        let client = self.download_manager.client()?.for_site(&d.url);
        let resolver = crate::media::MediaResolver::new(client.clone());
        let source = resolver.get_source(&media, &choice.variant).await?;
        let handler = crate::media::hls::HlsHandler::new(client);
        let headers = resolver.build_headers(&media);
        let read = source.playlists.iter().map(|url| handler.live_page(url, &headers));
        let pages = Arc::new(futures::future::try_join_all(read).await?);
        playing.insert(d.id, pages.clone());
        Ok(pages)
    }

    /// Ask the download's server, as the download itself does.
    async fn ask(&self, d: &Download, url: &str, range: Option<(u64, u64)>) -> Result<Response, FDownlyError> {
        let mut request = self.download_manager.client()?.for_site(&d.url).get(url);
        if let Some(cookies) = d.cookies.as_ref().filter(|_| same_origin(&d.url, url)) {
            request = request.header(COOKIE, cookies);
        }
        let choice = self.download_manager.db().load_stream_choice(d.id).await?;
        if let Some(referrer) = d.referrer.clone().or(choice.and_then(|c| c.referrer)) {
            request = request.header(REFERER, referrer);
        }
        if let Some((user, password)) = self.find_credentials_for_download(url).await {
            request = request.basic_auth(&user, Some(&password));
        }
        if let Some((start, end)) = range {
            request = request.header(RANGE, format!("bytes={start}-{end}"));
        }
        let response = request.send().await?;
        let status = response.status();
        if !status.is_success() || (range.is_some() && status != StatusCode::PARTIAL_CONTENT) {
            return Err(FDownlyError::ServerError {
                status: status.as_u16(),
                message: "This part of the file cannot be played yet".into(),
            });
        }
        Ok(response)
    }

    fn pass_on(&self, response: Response) -> MediaBytes {
        let limit = self.download_manager.global_rate_limiter();
        let chunks = response.bytes_stream().then(move |chunk| {
            let limit = limit.clone();
            async move {
                let chunk = chunk?;
                limit.acquire(chunk.len() as u64).await;
                Ok(chunk.to_vec())
            }
        });
        chunks.boxed()
    }
}

fn range_of(response: &Response) -> Option<(u64, Option<u64>)> {
    let range = response.headers().get(CONTENT_RANGE)?.to_str().ok()?;
    parse_content_range(range).map(|(first, _, total)| (first, total))
}

fn read_on(input: impl tokio::io::AsyncRead + Send + Unpin + 'static) -> MediaBytes {
    let chunks = tokio_util::io::ReaderStream::with_capacity(input, CHUNK as usize);
    chunks.map(|c| c.map(|b| b.to_vec()).map_err(Into::into)).boxed()
}

// ---------------------------------------------------------------------------
// One file, from its parts
// ---------------------------------------------------------------------------

struct Reader {
    core: FDownlyCore,
    id: Uuid,
    at: u64,
    end: u64,
    /// An answer of the server being passed on.
    direct: Option<MediaBytes>,
    /// It does not send parts of the file.
    refused: bool,
    waiting: Option<Instant>,
}

/// Where the byte asked for is.
enum Place {
    Here(Vec<u8>),
    /// The part it belongs to is not that far: how many bytes are missing
    /// before it, and where the part ends.
    Missing { before: u64, part_end: u64 },
}

async fn read_at(path: PathBuf, from: u64, most: u64) -> Option<Vec<u8>> {
    let mut file = tokio::fs::File::open(path).await.ok()?;
    file.seek(std::io::SeekFrom::Start(from)).await.ok()?;
    let mut bytes = Vec::new();
    file.take(most).read_to_end(&mut bytes).await.ok()?;
    (!bytes.is_empty()).then_some(bytes)
}

impl Reader {
    fn new(core: FDownlyCore, id: Uuid, at: u64, end: u64) -> Self {
        Self { core, id, at, end, direct: None, refused: false, waiting: None }
    }

    fn stream(self) -> MediaBytes {
        futures::stream::try_unfold(self, |mut reader| async move {
            Ok(reader.next().await?.map(|bytes| (bytes, reader)))
        })
        .boxed()
    }

    async fn find(&mut self, d: &Download) -> Result<Place, FDownlyError> {
        let most = CHUNK.min(self.end + 1 - self.at);
        if d.status == DownloadStatus::Completed {
            let file = read_at(d.destination.join(&d.filename), self.at, most).await;
            return file.map(Place::Here).ok_or_else(|| not_yet("The file is no longer there"));
        }
        // Being joined, a part is in one place or the other.
        if let Some(bytes) = read_at(merge_path(&d.destination, d.id), self.at, most).await {
            return Ok(Place::Here(bytes));
        }
        let segment = d.segments.iter().find(|s| s.start <= self.at && (self.at <= s.end || s.is_unknown_size()));
        let Some(segment) = segment else { return Ok(Place::Missing { before: u64::MAX, part_end: self.end }) };
        let offset = self.at - segment.start;
        let mut have = 0;
        if let Some(dir) = self.core.download_manager.db().load_temp_dir(d.id).await? {
            let path = dir.join(format!("{}_segment_{}.part", d.id, segment.index));
            if let Some(bytes) = read_at(path.clone(), offset, most.min(segment.end - self.at + 1)).await {
                return Ok(Place::Here(bytes));
            }
            have = tokio::fs::metadata(path).await.map_or(0, |m| m.len());
        }
        Ok(Place::Missing { before: offset.saturating_sub(have), part_end: segment.end })
    }

    async fn next(&mut self) -> Result<Option<Vec<u8>>, FDownlyError> {
        while self.at <= self.end {
            if let Some(direct) = &mut self.direct {
                match direct.next().await {
                    Some(Ok(mut bytes)) => {
                        bytes.truncate((self.end + 1 - self.at) as usize);
                        self.at += bytes.len() as u64;
                        self.waiting = None;
                        return Ok(Some(bytes));
                    }
                    // Go on wherever that ended.
                    _ => self.direct = None,
                }
                continue;
            }
            let d = self.core.get_download(self.id).await?;
            let (before, part_end) = match self.find(&d).await? {
                Place::Here(bytes) => {
                    self.at += bytes.len() as u64;
                    self.waiting = None;
                    return Ok(Some(bytes));
                }
                Place::Missing { before, part_end } => (before, part_end),
            };
            let waited = self.waiting.get_or_insert_with(Instant::now).elapsed();
            if waited > PATIENCE {
                return Err(FDownlyError::Timeout);
            }
            let soon = before < NEAR && waited < NEAR_PATIENCE && self.core.download_manager.is_active(self.id).await;
            // The address of a file-sharing link is not one to ask directly.
            if !soon && !self.refused && ShareLink::parse(&d.url).is_none() {
                let end = self.end.min(part_end).min(self.at + DIRECT - 1);
                match self.core.ask(&d, &d.url, Some((self.at, end))).await {
                    Ok(answer) if range_of(&answer).is_some_and(|(first, total)| first == self.at && total == d.size) => {
                        self.direct = Some(self.core.pass_on(answer));
                        continue;
                    }
                    Ok(_) => self.refused = true,
                    Err(e) => {
                        tracing::debug!("[playback] {}: {e}", self.id);
                        self.refused = matches!(e, FDownlyError::ServerError { .. });
                    }
                }
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        Ok(None)
    }
}

// ---------------------------------------------------------------------------
// Playlists for the player. Addresses are relative to `list/N.m3u8`.
// ---------------------------------------------------------------------------

fn main_playlist(tracks: usize, codecs: Option<&str>) -> String {
    let codecs = codecs.filter(|c| !c.contains(['"', '\n', '\r'])).map(|c| format!(",CODECS=\"{c}\"")).unwrap_or_default();
    let (sound, group) = if tracks > 1 {
        let line = "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"sound\",NAME=\"Sound\",DEFAULT=YES,AUTOSELECT=YES,URI=\"list/1.m3u8\"\n";
        (line, ",AUDIO=\"sound\"")
    } else {
        ("", "")
    };
    format!("#EXTM3U\n#EXT-X-VERSION:7\n{sound}#EXT-X-STREAM-INF:BANDWIDTH=5000000{codecs}{group}\nlist/0.m3u8\n")
}

fn head(longest: Duration, kind: &str) -> String {
    let longest = longest.as_secs_f64().ceil().max(1.0);
    format!("#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-TARGETDURATION:{longest}\n#EXT-X-MEDIA-SEQUENCE:0\n#EXT-X-PLAYLIST-TYPE:{kind}\n")
}

fn track_playlist(page: &LivePage, track: usize) -> String {
    let mut out = head(page.segments.iter().map(|s| s.duration).max().unwrap_or_default(), "VOD");
    if page.map.is_some() {
        out += &format!("#EXT-X-MAP:URI=\"../seg/{track}/0\"\n");
    }
    let first = usize::from(page.map.is_some());
    for (n, segment) in page.segments.iter().enumerate() {
        if segment.discontinuity {
            out += "#EXT-X-DISCONTINUITY\n";
        }
        out += &format!("#EXTINF:{:.3},\n../seg/{track}/{}\n", segment.duration.as_secs_f64(), n + first);
    }
    out + "#EXT-X-ENDLIST\n"
}

fn recorded_playlist(entries: &[recording::Entry], track: usize) -> String {
    let mut out = head(Duration::from_millis(entries.iter().map(|e| e.ms).max().unwrap_or(0)), "EVENT");
    let mut at = 0;
    for entry in entries {
        let place = format!("{}@{at}", entry.bytes);
        at += entry.bytes;
        if entry.sequence.is_none() {
            out += &format!("#EXT-X-MAP:URI=\"../rec/{track}\",BYTERANGE=\"{place}\"\n");
            continue;
        }
        if entry.discontinuity {
            out += "#EXT-X-DISCONTINUITY\n";
        }
        out += &format!("#EXTINF:{:.3},\n#EXT-X-BYTERANGE:{place}\n../rec/{track}\n", entry.ms as f64 / 1000.0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_server::{pattern, ServerConfig, TestServer};
    use crate::secrets::MemoryStore;

    async fn read(core: &FDownlyCore, id: Uuid, start: u64, end: u64) -> Vec<u8> {
        let mut stream = core.read_media(id, MediaPart::File, start, end).await.unwrap();
        let mut all = Vec::new();
        while let Some(chunk) = stream.next().await {
            all.extend(chunk.unwrap());
        }
        all
    }

    #[tokio::test]
    async fn any_part_can_be_read_while_it_downloads() {
        let body = pattern(3 * 1024 * 1024);
        let mut config = ServerConfig::new(body.clone());
        config.chunk_delay_ms = 25;
        let server = TestServer::start(config).await;
        let dir = std::env::temp_dir().join(format!("fdownly-play-{}", Uuid::new_v4()));
        let core = FDownlyCore::with_secret_store(dir.clone(), Arc::new(MemoryStore::new())).await.unwrap();
        let d = core.add_download(&server.url, dir.join("out"), Uuid::nil(), None, None, false).await.unwrap();
        assert!(core.playable(d.id).await.is_err(), "nothing is known about it yet");
        core.start_download(d.id, Some(3)).await.unwrap();
        while core.get_download(d.id).await.unwrap().segments.is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let play = core.playable(d.id).await.unwrap();
        assert!(!play.stream && !play.sound && !play.finished);
        let size = core.media_size(d.id, MediaPart::File, false).await.unwrap().unwrap();
        assert_eq!(size, body.len() as u64);

        // The end first, as players do, then all of it from the start.
        let tail = body.len() - 5000;
        assert!(read(&core, d.id, tail as u64, size - 1).await == body[tail..]);
        core.pause_download(d.id).await.unwrap();
        assert_eq!(core.get_download(d.id).await.unwrap().status, DownloadStatus::Paused);
        server.config.lock().unwrap().chunk_delay_ms = 0;
        assert!(read(&core, d.id, 0, size - 1).await == body, "paused: the rest comes from the server");
        core.resume_download(d.id).await.unwrap();
        assert!(read(&core, d.id, 100, size - 1).await == body[100..], "while it finishes");
        while core.get_download(d.id).await.unwrap().status != DownloadStatus::Completed {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(read(&core, d.id, 0, 99).await == body[..100]);
        assert!(core.playable(d.id).await.unwrap().finished);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn playlists_for_the_player() {
        let main = main_playlist(2, Some("avc1.4d401f,mp4a.40.2"));
        assert!(main.contains("AUDIO=\"sound\"") && main.contains("CODECS=\"avc1.4d401f,mp4a.40.2\""));
        assert!(!main_playlist(1, Some("a\"b")).contains("CODECS"));

        let entries: Vec<recording::Entry> = serde_json::from_str(
            r#"[{"sequence":null,"bytes":7,"ms":0,"key":"m"},{"sequence":4,"bytes":10,"ms":2000,"key":"a"},
            {"sequence":9,"bytes":20,"ms":4100,"discontinuity":true,"key":"b"}]"#,
        )
        .unwrap();
        let list = recorded_playlist(&entries, 1);
        assert!(list.contains("#EXT-X-TARGETDURATION:5\n"));
        assert!(list.contains("#EXT-X-MAP:URI=\"../rec/1\",BYTERANGE=\"7@0\"\n"));
        assert!(list.contains("#EXTINF:2.000,\n#EXT-X-BYTERANGE:10@7\n../rec/1\n#EXT-X-DISCONTINUITY\n#EXTINF:4.100,\n#EXT-X-BYTERANGE:20@17\n"));
        assert!(!list.contains("ENDLIST"));
        assert!(is_media("a.MKV") && !is_media("a.zip") && !is_media("mp4"));
    }
}
