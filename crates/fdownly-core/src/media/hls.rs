//! HLS (HTTP Live Streaming) Protocol Handler
//!
//! Parses M3U8 master and media playlists to extract available
//! quality variants and segment URLs for download.
//!
//! Supports:
//! - Master playlists with multiple quality variants
//! - Media playlists with segment lists
//! - Relative and absolute URL resolution
//! - EXT-X-STREAM-INF attributes (BANDWIDTH, RESOLUTION, CODECS)
//! - Sound in a playlist of its own (EXT-X-MEDIA:TYPE=AUDIO)
//! - Fragmented MP4 with one initialization section (EXT-X-MAP)
//! - Live streams, read again and again while they are recorded
//!
//! Does NOT support (yet), and refuses with [`FDownlyError::UnsupportedStream`]
//! rather than saving a file that does not play:
//! - Encrypted segments (EXT-X-KEY)
//! - Byte-range requests (EXT-X-BYTERANGE)

use crate::engine::SiteClient;
use crate::error::FDownlyError;
use crate::media::{ProtocolHandler, StreamSource};
use fdownly_types::{MediaProtocol, MediaVariant};
use std::time::Duration;
use url::Url;

/// What a media playlist lists.
struct Segments {
    urls: Vec<String>,
    /// Fragmented MP4 rather than a transport stream.
    mp4: bool,
    /// Nothing will be added to it.
    finished: bool,
    /// Where it was read.
    playlist: String,
}

/// A segment of a stream that is still going on.
#[derive(Debug, Clone)]
pub struct LiveSegment {
    pub sequence: u64,
    pub url: String,
    pub duration: Duration,
    /// Its clock does not go on from the one before.
    pub discontinuity: bool,
    /// The server says that it does not have it.
    pub missing: bool,
}

/// What the playlist of a live stream lists at the moment.
#[derive(Debug)]
pub struct LivePage {
    pub map: Option<String>,
    pub segments: Vec<LiveSegment>,
    /// About how long until there is more.
    pub target: Duration,
    /// It lists everything since the stream began.
    pub from_start: bool,
    pub ended: bool,
}

/// Handler for HLS (m3u8) streams.
pub struct HlsHandler {
    client: SiteClient,
}

impl HlsHandler {
    pub fn new(client: SiteClient) -> Self {
        Self { client }
    }

    /// Fetch and parse a playlist, returning its content.
    async fn fetch_playlist(
        &self,
        url: &str,
        headers: &[(String, String)],
    ) -> Result<String, FDownlyError> {
        let mut request = self.client.get(url);
        for (key, value) in headers {
            request = request.header(key.as_str(), value.as_str());
        }
        let response = request.send().await?;
        if !response.status().is_success() {
            return Err(FDownlyError::ServerError {
                status: response.status().as_u16(),
                message: format!("Failed to fetch HLS playlist: {}", url),
            });
        }
        let text = response.text().await?;

        // Validate this is actually an m3u8 playlist and not HTML/JSON garbage
        if !text.trim_start().starts_with("#EXTM3U") {
            return Err(FDownlyError::InvalidOperation(format!(
                "URL does not contain a valid HLS playlist (got {} bytes, starts with {:?})",
                text.len(),
                text.chars().take(40).collect::<String>()
            )));
        }

        Ok(text)
    }

    /// Check if a playlist is a master playlist (contains EXT-X-STREAM-INF).
    fn is_master_playlist(content: &str) -> bool {
        content.contains("#EXT-X-STREAM-INF")
    }

    /// Parse a master playlist into quality variants.
    fn parse_master_playlist(content: &str, base_url: &Url) -> Vec<MediaVariant> {
        let mut variants = Vec::new();
        let lines: Vec<&str> = content.lines().collect();

        let mut i = 0;
        while i < lines.len() {
            let line = lines[i].trim();

            if line.starts_with("#EXT-X-STREAM-INF:") {
                let attrs = &line["#EXT-X-STREAM-INF:".len()..];
                let bandwidth = Self::parse_attribute(attrs, "BANDWIDTH")
                    .and_then(|v| v.parse::<u64>().ok());
                let (width, height) = Self::parse_resolution(attrs);
                let codecs = Self::parse_attribute(attrs, "CODECS");
                let audio = Self::parse_attribute(attrs, "AUDIO")
                    .and_then(|group| Self::audio_playlist(&lines, &group))
                    .map(|uri| Self::resolve_url(base_url, &uri));

                // Next non-comment, non-empty line is the variant URL
                i += 1;
                while i < lines.len() {
                    let next = lines[i].trim();
                    if !next.is_empty() && !next.starts_with('#') {
                        let variant_url = Self::resolve_url(base_url, next);
                        let label = Self::build_label(width, height, bandwidth);
                        // A sound-only quality names its own playlist.
                        let audio_url = audio.filter(|a| *a != variant_url);

                        variants.push(MediaVariant {
                            url: variant_url,
                            label,
                            width,
                            height,
                            bandwidth,
                            codecs,
                            audio_only: width.is_none() && height.is_none(),
                            estimated_size: None,
                            audio_url,
                        });
                        break;
                    }
                    i += 1;
                }
            }

            i += 1;
        }

        // Sort by bandwidth descending (best quality first)
        variants.sort_by(|a, b| b.bandwidth.unwrap_or(0).cmp(&a.bandwidth.unwrap_or(0)));
        variants
    }

    /// The playlist of the main sound of an EXT-X-MEDIA group. `None` when
    /// that sound is in the video's own segments.
    fn audio_playlist(lines: &[&str], group: &str) -> Option<String> {
        let sounds: Vec<&str> = lines
            .iter()
            .filter_map(|l| l.trim().strip_prefix("#EXT-X-MEDIA:"))
            .filter(|a| Self::parse_attribute(a, "TYPE").as_deref() == Some("AUDIO"))
            .filter(|a| Self::parse_attribute(a, "GROUP-ID").as_deref() == Some(group))
            .collect();
        let yes = |a: &&&str, name: &str| Self::parse_attribute(a, name).as_deref() == Some("YES");
        let main = sounds
            .iter()
            .find(|a| yes(a, "DEFAULT"))
            .or_else(|| sounds.iter().find(|a| yes(a, "AUTOSELECT")))
            .or(sounds.first())?;
        Self::parse_attribute(main, "URI")
    }

    /// Parse a media playlist into segment URLs, with the initialization
    /// section of fragmented MP4 as the first.
    fn parse_media_playlist(content: &str, base_url: &Url) -> Result<Segments, FDownlyError> {
        let finished = Self::check_supported(content)?;
        let map = content.lines().find_map(|l| l.trim().strip_prefix("#EXT-X-MAP:"));
        let map = map.and_then(|attrs| Self::parse_attribute(attrs, "URI"));
        let mut segments: Vec<String> = map.iter().map(|uri| Self::resolve_url(base_url, uri)).collect();

        for line in content.lines() {
            let line = line.trim();
            // Skip empty lines and comments
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            // This is a segment URL
            segments.push(Self::resolve_url(base_url, line));
        }

        Ok(Segments { urls: segments, mp4: map.is_some(), finished, playlist: base_url.to_string() })
    }

    /// What a live playlist lists now, to be read again later.
    pub async fn live_page(&self, url: &str, headers: &[(String, String)]) -> Result<LivePage, FDownlyError> {
        let content = self.fetch_playlist(url, headers).await?;
        let base = Url::parse(url).map_err(|e| FDownlyError::InvalidUrl(e.to_string()))?;
        Self::parse_live_page(&content, &base)
    }

    fn parse_live_page(content: &str, base: &Url) -> Result<LivePage, FDownlyError> {
        let seconds = |s: &str| s.trim().parse().ok().and_then(|s| Duration::try_from_secs_f64(s).ok());
        let mut page = LivePage {
            map: None,
            segments: Vec::new(),
            target: Duration::from_secs(4),
            from_start: false,
            ended: false,
        };
        let mut sequence = 0;
        let (mut duration, mut discontinuity, mut missing) = (Duration::ZERO, false, false);
        for line in content.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if let Some(attrs) = line.strip_prefix("#EXT-X-KEY:") {
                if Self::parse_attribute(attrs, "METHOD").as_deref() != Some("NONE") {
                    return Err(FDownlyError::UnsupportedStream("it is encrypted"));
                }
            } else if line.starts_with("#EXT-X-BYTERANGE:") {
                return Err(FDownlyError::UnsupportedStream("its video format is not supported yet"));
            } else if let Some(attrs) = line.strip_prefix("#EXT-X-MAP:") {
                let uri = Self::parse_attribute(attrs, "URI").map(|uri| Self::resolve_url(base, &uri));
                page.map = page.map.or(uri);
            } else if let Some(n) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
                sequence = n.trim().parse().unwrap_or(0);
            } else if let Some(n) = line.strip_prefix("#EXT-X-TARGETDURATION:") {
                page.target = seconds(n).unwrap_or(page.target);
            } else if let Some(info) = line.strip_prefix("#EXTINF:") {
                duration = seconds(info.split(',').next().unwrap_or("")).unwrap_or_default();
            } else if line == "#EXT-X-DISCONTINUITY" {
                discontinuity = true;
            } else if line == "#EXT-X-GAP" {
                missing = true;
            } else if line == "#EXT-X-PLAYLIST-TYPE:EVENT" {
                page.from_start = true;
            } else if line == "#EXT-X-ENDLIST" {
                page.ended = true;
            } else if !line.starts_with('#') {
                let url = Self::resolve_url(base, line);
                page.segments.push(LiveSegment { sequence, url, duration, discontinuity, missing });
                (discontinuity, missing) = (false, false);
                sequence += 1;
            }
        }
        Ok(page)
    }

    /// Joining the segments of the playlists refused here would not give a
    /// playable file. Returns whether all segments are listed already.
    fn check_supported(content: &str) -> Result<bool, FDownlyError> {
        const FORMAT: FDownlyError = FDownlyError::UnsupportedStream("its video format is not supported yet");
        let mut finished = false;
        let mut map = None;
        let mut segments = 0;
        for line in content.lines().map(str::trim) {
            if let Some(attrs) = line.strip_prefix("#EXT-X-KEY:") {
                if Self::parse_attribute(attrs, "METHOD").as_deref() != Some("NONE") {
                    return Err(FDownlyError::UnsupportedStream("it is encrypted"));
                }
            } else if let Some(attrs) = line.strip_prefix("#EXT-X-MAP:") {
                // One for all segments, and a file of its own: then it goes first.
                let same = map.map_or(segments == 0, |m| m == attrs);
                if !same || Self::parse_attribute(attrs, "URI").is_none() || Self::parse_attribute(attrs, "BYTERANGE").is_some() {
                    return Err(FORMAT);
                }
                map = Some(attrs);
            } else if line.starts_with("#EXT-X-BYTERANGE:") {
                return Err(FORMAT);
            } else if line == "#EXT-X-ENDLIST" || line == "#EXT-X-PLAYLIST-TYPE:VOD" {
                finished = true;
            } else if !line.is_empty() && !line.starts_with('#') {
                segments += 1;
            }
        }
        Ok(finished)
    }

    /// Resolve a potentially relative URL against a base URL.
    fn resolve_url(base: &Url, relative: &str) -> String {
        if relative.starts_with("http://") || relative.starts_with("https://") {
            return relative.to_string();
        }
        base.join(relative)
            .map(|u| u.to_string())
            .unwrap_or_else(|_| relative.to_string())
    }

    /// Parse a named attribute from an EXT-X-STREAM-INF line.
    fn parse_attribute(attrs: &str, name: &str) -> Option<String> {
        let prefix = format!("{}=", name);
        for part in Self::split_attributes(attrs) {
            let part = part.trim();
            if part.starts_with(&prefix) {
                let value = &part[prefix.len()..];
                // Strip quotes if present
                return Some(value.trim_matches('"').to_string());
            }
        }
        None
    }

    /// Split attribute string respecting quoted values.
    fn split_attributes(s: &str) -> Vec<String> {
        let mut parts = Vec::new();
        let mut current = String::new();
        let mut in_quotes = false;

        for ch in s.chars() {
            match ch {
                '"' => {
                    in_quotes = !in_quotes;
                    current.push(ch);
                }
                ',' if !in_quotes => {
                    parts.push(current.clone());
                    current.clear();
                }
                _ => current.push(ch),
            }
        }
        if !current.is_empty() {
            parts.push(current);
        }
        parts
    }

    /// Parse RESOLUTION=WIDTHxHEIGHT attribute.
    fn parse_resolution(attrs: &str) -> (Option<u32>, Option<u32>) {
        if let Some(res) = Self::parse_attribute(attrs, "RESOLUTION") {
            let parts: Vec<&str> = res.split('x').collect();
            if parts.len() == 2 {
                let w = parts[0].parse::<u32>().ok();
                let h = parts[1].parse::<u32>().ok();
                return (w, h);
            }
        }
        (None, None)
    }

    /// Build a human-readable label from variant attributes.
    fn build_label(_width: Option<u32>, height: Option<u32>, bandwidth: Option<u64>) -> String {
        if let Some(h) = height {
            return format!("{}p", h);
        }
        if let Some(bw) = bandwidth {
            if bw > 1_000_000 {
                return format!("{:.1} Mbps", bw as f64 / 1_000_000.0);
            }
            return format!("{} kbps", bw / 1000);
        }
        "Unknown".to_string()
    }
}

#[async_trait::async_trait]
impl ProtocolHandler for HlsHandler {
    fn protocol(&self) -> MediaProtocol {
        MediaProtocol::Hls
    }

    async fn resolve_variants(
        &self,
        url: &str,
        headers: &[(String, String)],
    ) -> Result<Vec<MediaVariant>, FDownlyError> {
        let content = self.fetch_playlist(url, headers).await?;
        let base_url = Url::parse(url).map_err(|e| FDownlyError::InvalidUrl(e.to_string()))?;

        if Self::is_master_playlist(&content) {
            let variants = Self::parse_master_playlist(&content, &base_url);
            if variants.is_empty() {
                return Err(FDownlyError::InvalidOperation(
                    "No variants found in HLS master playlist".to_string(),
                ));
            }
            Ok(variants)
        } else {
            // Single-variant media playlist — treat as one quality
            Ok(vec![MediaVariant {
                url: url.to_string(),
                label: "Default".to_string(),
                width: None,
                height: None,
                bandwidth: None,
                codecs: None,
                audio_only: false,
                estimated_size: None,
                audio_url: None,
            }])
        }
    }

    async fn get_source(
        &self,
        variant: &MediaVariant,
        headers: &[(String, String)],
    ) -> Result<StreamSource, FDownlyError> {
        let mut tracks = vec![self.segments(&variant.url, headers).await?];
        if let Some(audio) = &variant.audio_url {
            tracks.push(self.segments(audio, headers).await?);
        }
        let extension = if tracks.iter().any(|t| t.mp4) { "mp4" } else { "ts" };
        Ok(StreamSource {
            live: tracks.iter().any(|t| !t.finished),
            playlists: tracks.iter().map(|t| t.playlist.clone()).collect(),
            tracks: tracks.into_iter().map(|t| t.urls).collect(),
            extension,
        })
    }
}

impl HlsHandler {
    /// The segment URLs of a media playlist.
    async fn segments(&self, url: &str, headers: &[(String, String)]) -> Result<Segments, FDownlyError> {
        let content = self.fetch_playlist(url, headers).await?;
        let base_url =
            Url::parse(url).map_err(|e| FDownlyError::InvalidUrl(e.to_string()))?;

        // If this is still a master playlist, we need to fetch the actual media playlist
        if Self::is_master_playlist(&content) {
            let variants = Self::parse_master_playlist(&content, &base_url);
            if let Some(first) = variants.first() {
                let media_content = self.fetch_playlist(&first.url, headers).await?;
                let media_base =
                    Url::parse(&first.url).map_err(|e| FDownlyError::InvalidUrl(e.to_string()))?;
                return Self::parse_media_playlist(&media_content, &media_base);
            }
            return Err(FDownlyError::InvalidOperation(
                "Empty HLS master playlist".to_string(),
            ));
        }

        Self::parse_media_playlist(&content, &base_url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MASTER_PLAYLIST: &str = r#"#EXTM3U
#EXT-X-STREAM-INF:BANDWIDTH=1280000,RESOLUTION=1280x720,CODECS="avc1.4d401f,mp4a.40.2"
720p.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=2560000,RESOLUTION=1920x1080,CODECS="avc1.640028,mp4a.40.2"
1080p.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=640000,RESOLUTION=640x360,CODECS="avc1.42c01e,mp4a.40.2"
360p.m3u8
"#;

    const MEDIA_PLAYLIST: &str = r#"#EXTM3U
#EXT-X-TARGETDURATION:10
#EXT-X-VERSION:3
#EXTINF:9.009,
segment001.ts
#EXTINF:9.009,
segment002.ts
#EXTINF:3.003,
segment003.ts
#EXT-X-ENDLIST
"#;

    #[test]
    fn test_is_master_playlist() {
        assert!(HlsHandler::is_master_playlist(MASTER_PLAYLIST));
        assert!(!HlsHandler::is_master_playlist(MEDIA_PLAYLIST));
    }

    #[test]
    fn test_parse_master_playlist() {
        let base = Url::parse("https://example.com/stream/master.m3u8").unwrap();
        let variants = HlsHandler::parse_master_playlist(MASTER_PLAYLIST, &base);

        assert_eq!(variants.len(), 3);
        // Should be sorted by bandwidth descending
        assert_eq!(variants[0].label, "1080p");
        assert_eq!(variants[0].bandwidth, Some(2560000));
        assert_eq!(variants[1].label, "720p");
        assert_eq!(variants[2].label, "360p");
        assert!(variants[0].url.contains("1080p.m3u8"));
    }

    #[test]
    fn test_parse_media_playlist() {
        let base = Url::parse("https://example.com/stream/720p.m3u8").unwrap();
        let Segments { urls: segments, mp4, .. } = HlsHandler::parse_media_playlist(MEDIA_PLAYLIST, &base).unwrap();

        assert!(!mp4);
        assert_eq!(segments.len(), 3);
        assert!(segments[0].ends_with("segment001.ts"));
        assert!(segments[1].ends_with("segment002.ts"));
        assert!(segments[2].ends_with("segment003.ts"));
    }

    /// Sound in a playlist of its own belongs to the qualities that name its
    /// group; the default language is used.
    #[test]
    fn sound_in_its_own_playlist() {
        let sounds = |default_uri: &str| {
            format!(
                "#EXTM3U\n\
                 #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"French\",AUTOSELECT=YES,URI=\"fr.m3u8\"\n\
                 #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"English, US\",DEFAULT=YES{default_uri}\n\
                 #EXT-X-MEDIA:TYPE=SUBTITLES,GROUP-ID=\"s\",NAME=\"x\",DEFAULT=YES,URI=\"s.m3u8\"\n\
                 #EXT-X-STREAM-INF:BANDWIDTH=3,RESOLUTION=1x3,AUDIO=\"a\"\nhi.m3u8\n\
                 #EXT-X-STREAM-INF:BANDWIDTH=2,RESOLUTION=1x2\nlo.m3u8\n\
                 #EXT-X-STREAM-INF:BANDWIDTH=1,AUDIO=\"a\"\nen.m3u8\n"
            )
        };
        let base = Url::parse("https://a.test/master.m3u8").unwrap();
        let audio = |content: String| -> Vec<Option<String>> {
            HlsHandler::parse_master_playlist(&content, &base).into_iter().map(|v| v.audio_url).collect()
        };
        let english = Some("https://a.test/en.m3u8".to_string());
        assert_eq!(audio(sounds(",URI=\"en.m3u8\"")), [english, None, None]);
        // Without a URI it is in the video already.
        assert_eq!(audio(sounds("")), [None, None, None]);
    }

    #[test]
    fn fragmented_mp4_starts_with_its_initialization_section() {
        let base = Url::parse("https://a.test/v/x.m3u8").unwrap();
        let content = MEDIA_PLAYLIST.replacen("#EXTINF", "#EXT-X-MAP:URI=\"init.mp4?a=1\"\n#EXTINF", 1);
        let found = HlsHandler::parse_media_playlist(&content, &base).unwrap();
        assert!(found.mp4);
        assert_eq!(found.urls.len(), 4);
        assert_eq!(found.urls[0], "https://a.test/v/init.mp4?a=1");
    }

    #[test]
    fn refuses_playlists_it_cannot_save() {
        let with = |tag: &str| MEDIA_PLAYLIST.replacen("#EXTINF", &format!("{tag}\n#EXTINF"), 1);
        let reason = |content: &str| match HlsHandler::check_supported(content) {
            Err(FDownlyError::UnsupportedStream(why)) => why,
            other => panic!("{other:?}"),
        };
        assert!(reason(&with(r#"#EXT-X-KEY:METHOD=AES-128,URI="k""#)).contains("encrypted"));
        assert!(reason(&with(r#"#EXT-X-KEY:METHOD=SAMPLE-AES,URI="skd://k""#)).contains("encrypted"));
        assert!(reason(&with(r#"#EXT-X-MAP:URI="a.mp4",BYTERANGE="700@0""#)).contains("format"));
        let two = with(r#"#EXT-X-MAP:URI="a.mp4""#).replace("segment002.ts", "segment002.ts\n#EXT-X-MAP:URI=\"b.mp4\"");
        assert!(reason(&two).contains("format"));
        let late = MEDIA_PLAYLIST.replace("segment002.ts", "segment002.ts\n#EXT-X-MAP:URI=\"b.mp4\"");
        assert!(reason(&late).contains("format"));
        assert!(reason(&with("#EXT-X-BYTERANGE:1000@0")).contains("format"));

        assert!(HlsHandler::check_supported(&with("#EXT-X-KEY:METHOD=NONE")).unwrap());
        assert!(!HlsHandler::check_supported(&MEDIA_PLAYLIST.replace("#EXT-X-ENDLIST", "")).unwrap(), "it is live");
        let vod = MEDIA_PLAYLIST.replace("#EXT-X-ENDLIST", "#EXT-X-PLAYLIST-TYPE:VOD");
        assert!(HlsHandler::check_supported(&vod).unwrap());
    }

    #[test]
    fn a_live_playlist_numbers_its_segments() {
        let base = Url::parse("https://a.test/v/x.m3u8").unwrap();
        let content = "#EXTM3U\n#EXT-X-TARGETDURATION:6\n#EXT-X-MEDIA-SEQUENCE:41\n#EXT-X-MAP:URI=\"i.mp4\"\n\
            #EXTINF:5.5,live\na.m4s\n#EXT-X-GAP\n#EXTINF:5,\nb.m4s\n#EXT-X-DISCONTINUITY\n#EXTINF:4,\nc.m4s\n\
            #EXT-X-PART:DURATION=1,URI=\"d.0.m4s\"\n";
        let page = HlsHandler::parse_live_page(content, &base).unwrap();
        assert_eq!(page.map.as_deref(), Some("https://a.test/v/i.mp4"));
        let found: Vec<_> = page.segments.iter().filter(|s| !s.missing).map(|s| (s.sequence, s.url.as_str(), s.discontinuity)).collect();
        assert_eq!(found, [(41, "https://a.test/v/a.m4s", false), (43, "https://a.test/v/c.m4s", true)]);
        assert_eq!((page.target, page.segments[0].duration.as_millis()), (Duration::from_secs(6), 5500));
        assert!(!page.ended && !page.from_start);
        let encrypted = content.replace("#EXTINF:5,", "#EXT-X-KEY:METHOD=AES-128,URI=\"k\"\n#EXTINF:5,");
        assert!(HlsHandler::parse_live_page(&encrypted, &base).is_err());
    }

    #[test]
    fn test_parse_resolution() {
        let (w, h) = HlsHandler::parse_resolution("BANDWIDTH=1280000,RESOLUTION=1920x1080");
        assert_eq!(w, Some(1920));
        assert_eq!(h, Some(1080));
    }

    #[test]
    fn test_build_label() {
        assert_eq!(HlsHandler::build_label(Some(1920), Some(1080), Some(5000000)), "1080p");
        assert_eq!(HlsHandler::build_label(None, None, Some(2560000)), "2.6 Mbps");
        assert_eq!(HlsHandler::build_label(None, None, Some(640000)), "640 kbps");
        assert_eq!(HlsHandler::build_label(None, None, None), "Unknown");
    }
}
