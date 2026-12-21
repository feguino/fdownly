//! DASH (MPD) Protocol Handler
//!
//! Reads MPD manifests into quality variants and segment URLs. A DASH quality
//! is usually video only, with the sound in an adaptation set of its own, so a
//! variant can resolve to two tracks.
//!
//! Supports SegmentTemplate (by duration or SegmentTimeline), SegmentList and
//! single files (BaseURL). Live, encrypted, multi-period and byte-range
//! manifests are refused with [`FDownlyError::UnsupportedStream`].

use crate::engine::SiteClient;
use crate::error::FDownlyError;
use crate::media::{ProtocolHandler, StreamSource};
use fdownly_types::{MediaProtocol, MediaVariant};
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use url::Url;

/// More segments than any real video has; a manifest can claim any number.
const MAX_SEGMENTS: u64 = 200_000;
const MAX_XML_DEPTH: usize = 64;

pub struct DashHandler {
    client: SiteClient,
}

impl DashHandler {
    pub fn new(client: SiteClient) -> Self {
        Self { client }
    }

    /// The manifest, and its URL after redirects: relative URLs start there.
    async fn fetch_mpd(&self, url: &str, headers: &[(String, String)]) -> Result<(Node, Url), FDownlyError> {
        let mut req = self.client.get(url);
        for (k, v) in headers {
            req = req.header(k.as_str(), v.as_str());
        }
        let resp = req.send().await?;
        if !resp.status().is_success() {
            return Err(FDownlyError::ServerError {
                status: resp.status().as_u16(),
                message: format!("Failed to fetch MPD: {url}"),
            });
        }
        let base = resp.url().clone();
        Ok((parse_xml(&resp.text().await?)?, base))
    }
}

// ── XML ──────────────────────────────────────────────────────────────────

/// An XML element, with names stripped of their namespace prefix.
#[derive(Debug, Default)]
struct Node {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<Node>,
    text: String,
}

impl Node {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }

    fn num<T: std::str::FromStr>(&self, name: &str) -> Option<T> {
        self.attr(name)?.parse().ok()
    }

    fn all<'a>(&'a self, name: &'static str) -> impl Iterator<Item = &'a Node> {
        self.children.iter().filter(move |c| c.name == name)
    }

    fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }
}

fn invalid(e: impl std::fmt::Display) -> FDownlyError {
    FDownlyError::InvalidOperation(format!("MPD XML parse error: {e}"))
}

fn open_element(e: &BytesStart) -> Result<Node, FDownlyError> {
    let mut node = Node { name: e.local_name().as_ref().to_string(), ..Default::default() };
    for attr in e.attributes() {
        let attr = attr.map_err(invalid)?;
        let value = attr.normalized_value(XmlVersion::Implicit1_0).map_err(invalid)?.into_owned();
        node.attrs.push((attr.key.local_name().as_ref().to_string(), value));
    }
    Ok(node)
}

fn parse_xml(xml: &str) -> Result<Node, FDownlyError> {
    let mut reader = Reader::from_str(xml);
    // The bottom one holds the root element.
    let mut stack = vec![Node::default()];
    loop {
        let closed = match reader.read_event().map_err(invalid)? {
            Event::Start(e) => {
                if stack.len() >= MAX_XML_DEPTH {
                    return Err(invalid("nested too deeply"));
                }
                stack.push(open_element(&e)?);
                continue;
            }
            Event::Empty(e) => open_element(&e)?,
            // The reader has checked that it closes the open element.
            Event::End(_) => match stack.pop() {
                Some(mut node) => {
                    node.text = node.text.trim().to_string();
                    node
                }
                None => break,
            },
            Event::Text(t) => {
                if let Some(node) = stack.last_mut() {
                    node.text.push_str(&t.xml10_content());
                }
                continue;
            }
            // "&amp;" in a URL comes on its own, between two texts.
            Event::GeneralRef(r) => {
                let text = crate::metalink::entity_text(&r).ok_or_else(|| invalid("unknown entity"))?;
                if let Some(node) = stack.last_mut() {
                    node.text.push_str(&text);
                }
                continue;
            }
            Event::CData(t) => {
                if let Some(node) = stack.last_mut() {
                    node.text.push_str(&t.xml10_content());
                }
                continue;
            }
            Event::Eof => break,
            _ => continue,
        };
        if let Some(parent) = stack.last_mut() {
            parent.children.push(closed);
        }
    }
    let document = stack.into_iter().next().unwrap_or_default();
    document.children.into_iter().find(|c| c.name == "MPD").ok_or_else(|| invalid("no MPD element"))
}

/// Parse ISO 8601 duration like "P1DT1H2M3.4S" into seconds.
fn parse_iso8601_duration(s: &str) -> f64 {
    let mut secs = 0.0f64;
    let mut num = String::new();
    for ch in s.trim().chars() {
        let unit = match ch.to_ascii_uppercase() {
            'D' => 86_400.0,
            'H' => 3600.0,
            'M' => 60.0,
            'S' => 1.0,
            'P' | 'T' => continue,
            _ => {
                num.push(ch);
                continue;
            }
        };
        secs += num.parse::<f64>().unwrap_or(0.0) * unit;
        num.clear();
    }
    secs
}

// ── Representations ──────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Video,
    Audio,
}

/// One quality of one track.
struct Representation<'a> {
    node: &'a Node,
    set: &'a Node,
    /// Position of `set` in the manifest.
    set_index: usize,
    period: &'a Node,
    kind: Kind,
    /// What its URLs are relative to: every BaseURL from the manifest down.
    base: Url,
    /// Seconds.
    duration: f64,
}

/// The video and audio tracks of a manifest; subtitles and thumbnails are left out.
fn representations<'a>(mpd: &'a Node, url: &Url) -> Result<Vec<Representation<'a>>, FDownlyError> {
    if mpd.attr("type") == Some("dynamic") {
        return Err(FDownlyError::UnsupportedStream("it is live, or has not ended yet"));
    }
    let mut periods = mpd.all("Period");
    let period = periods.next().ok_or_else(|| FDownlyError::InvalidOperation("The MPD is empty".into()))?;
    if periods.next().is_some() {
        return Err(FDownlyError::UnsupportedStream("it is made of several separate parts"));
    }
    let duration =
        period.attr("duration").or(mpd.attr("mediaPresentationDuration")).map_or(0.0, parse_iso8601_duration);

    let mut found = Vec::new();
    for (set_index, set) in period.all("AdaptationSet").enumerate() {
        for node in set.all("Representation") {
            let attr = |name: &str| node.attr(name).or(set.attr(name));
            let mime = attr("mimeType").or(set.attr("contentType")).unwrap_or("");
            let kind = match mime.split('/').next().unwrap_or("") {
                "video" => Kind::Video,
                "audio" => Kind::Audio,
                "" if attr("height").is_some() => Kind::Video,
                "" if attr("audioSamplingRate").is_some() => Kind::Audio,
                _ => continue,
            };
            let mut base = url.clone();
            for level in [mpd, period, set, node] {
                if let Some(relative) = level.child("BaseURL") {
                    base = join(&base, &relative.text)?;
                }
            }
            found.push(Representation { node, set, set_index, period, kind, base, duration });
        }
    }
    Ok(found)
}

fn join(base: &Url, relative: &str) -> Result<Url, FDownlyError> {
    base.join(relative).map_err(|e| FDownlyError::InvalidOperation(format!("Bad URL in the MPD: {e}")))
}

impl<'a> Representation<'a> {
    /// An attribute, its own or the adaptation set's.
    fn attr(&self, name: &str) -> Option<&'a str> {
        self.node.attr(name).or(self.set.attr(name))
    }

    /// `pick` from the closest `<tag>`: its own, the set's or the period's.
    /// Each one only overrides what it says.
    fn inherited<T>(&self, tag: &str, pick: impl Fn(&'a Node) -> Option<T>) -> Option<T> {
        [self.node, self.set, self.period].into_iter().find_map(|level| pick(level.child(tag)?))
    }

    fn id(&self) -> &'a str {
        self.node.attr("id").unwrap_or("")
    }

    fn bandwidth(&self) -> u64 {
        self.node.num("bandwidth").unwrap_or(0)
    }

    fn container(&self) -> &'a str {
        self.attr("mimeType").and_then(|m| m.split('/').nth(1)).unwrap_or("mp4")
    }

    /// A video track that has the sound too.
    fn has_sound(&self) -> bool {
        let sound = ["mp4a", "opus", "vorbis", "ac-3", "ec-3", "flac"];
        self.attr("codecs").is_some_and(|c| sound.iter().any(|s| c.to_ascii_lowercase().contains(s)))
    }

    fn label(&self) -> String {
        match (self.kind, self.attr("height"), self.bandwidth()) {
            (Kind::Video, Some(height), _) => format!("{height}p"),
            (Kind::Audio, _, 0) => "Audio".into(),
            (Kind::Audio, _, bw) => format!("Audio {}kbps", bw / 1000),
            (_, _, 0) if self.id().is_empty() => "Unknown".into(),
            (_, _, 0) => self.id().into(),
            (_, _, bw) => format!("{}kbps", bw / 1000),
        }
    }

    /// Its URL is the manifest's with the id as the fragment, which is never
    /// sent: it tells apart qualities that all come from one manifest.
    fn variant(&self, mpd_url: &str) -> MediaVariant {
        let mpd_url = mpd_url.split('#').next().unwrap_or(mpd_url);
        MediaVariant {
            url: format!("{mpd_url}#{}", urlencoding::encode(self.id())),
            label: self.label(),
            width: self.attr("width").and_then(|v| v.parse().ok()),
            height: self.attr("height").and_then(|v| v.parse().ok()),
            bandwidth: self.node.num("bandwidth"),
            codecs: self.attr("codecs").map(str::to_string),
            audio_only: self.kind == Kind::Audio,
            estimated_size: None,
            audio_url: None,
        }
    }

    /// Its files in order, the initialization segment first.
    fn urls(&self) -> Result<Vec<String>, FDownlyError> {
        if self.node.child("ContentProtection").is_some() || self.set.child("ContentProtection").is_some() {
            return Err(FDownlyError::UnsupportedStream("it is encrypted"));
        }
        const FORMAT: FDownlyError = FDownlyError::UnsupportedStream("its video format is not supported yet");
        let mut urls = Vec::new();

        if let Some(media) = self.inherited("SegmentTemplate", |t| t.attr("media")) {
            let segments = self.template_segments()?;
            let first = *segments.first().ok_or(FORMAT)?;
            if let Some(init) = self.inherited("SegmentTemplate", |t| t.attr("initialization")) {
                urls.push(join(&self.base, &self.expand(init, first))?.to_string());
            }
            for segment in segments {
                urls.push(join(&self.base, &self.expand(media, segment))?.to_string());
            }
            return Ok(urls);
        }

        if let Some(list) = [self.node, self.set, self.period].into_iter().find_map(|l| l.child("SegmentList")) {
            if let Some(init) = self.inherited("SegmentList", |l| l.child("Initialization")) {
                match init.attr("sourceURL") {
                    Some(url) if init.attr("range").is_none() => urls.push(join(&self.base, url)?.to_string()),
                    _ => return Err(FORMAT),
                }
            }
            for segment in list.all("SegmentURL") {
                match segment.attr("media") {
                    Some(url) if segment.attr("mediaRange").is_none() => urls.push(join(&self.base, url)?.to_string()),
                    _ => return Err(FORMAT),
                }
            }
            return Ok(urls);
        }

        // The whole track is one file.
        if self.node.child("BaseURL").or(self.set.child("BaseURL")).is_some() {
            return Ok(vec![self.base.to_string()]);
        }
        Err(FORMAT)
    }

    /// `(number, time)` of every segment of a SegmentTemplate.
    fn template_segments(&self) -> Result<Vec<(u64, u64)>, FDownlyError> {
        let number = |name: &'static str| self.inherited("SegmentTemplate", move |t| t.num::<u64>(name));
        let start = number("startNumber").unwrap_or(1);
        let offset = number("presentationTimeOffset").unwrap_or(0);
        let end = offset as f64 + self.duration * number("timescale").unwrap_or(1).max(1) as f64;
        // How many segments fill the time; a sliver of rounding is not one more.
        let fill = |from: u64, until: f64, length: u64| ((until - from as f64) / length as f64 - 0.001).ceil() as u64;
        let too_many = || FDownlyError::InvalidOperation("The MPD lists too many segments".into());

        let mut segments = Vec::new();
        if let Some(timeline) = self.inherited("SegmentTemplate", |t| t.child("SegmentTimeline")) {
            let entries: Vec<&Node> = timeline.all("S").collect();
            let mut time = offset;
            for (i, entry) in entries.iter().enumerate() {
                time = entry.num("t").unwrap_or(time);
                let Some(length) = entry.num::<u64>("d").filter(|d| *d > 0) else { continue };
                let repeat = match entry.num::<i64>("r").unwrap_or(0) {
                    // Until the next entry, or the end.
                    r if r < 0 => {
                        let next = entries.get(i + 1).and_then(|n| n.num::<u64>("t"));
                        fill(time, next.map_or(end, |t| t as f64), length).max(1)
                    }
                    r => r as u64 + 1,
                };
                if repeat > MAX_SEGMENTS - segments.len() as u64 {
                    return Err(too_many());
                }
                for _ in 0..repeat {
                    segments.push((start.saturating_add(segments.len() as u64), time));
                    time = time.saturating_add(length);
                }
            }
        } else if let Some(length) = number("duration").filter(|d| *d > 0) {
            let count = fill(offset, end, length);
            if count > MAX_SEGMENTS {
                return Err(too_many());
            }
            segments
                .extend((0..count).map(|i| (start.saturating_add(i), offset.saturating_add(i.saturating_mul(length)))));
        }
        Ok(segments)
    }

    /// Fill in a SegmentTemplate pattern: `$Number$`, `$Time$`, `$Bandwidth$`
    /// (each also as `$Number%05d$`), `$RepresentationID$` and `$$`.
    fn expand(&self, pattern: &str, (number, time): (u64, u64)) -> String {
        let mut out = String::new();
        for (i, part) in pattern.split('$').enumerate() {
            if i % 2 == 0 {
                out.push_str(part);
                continue;
            }
            let (name, format) = part.split_once('%').unwrap_or((part, ""));
            let width = format.trim_end_matches('d').parse::<usize>().unwrap_or(0).min(32);
            let value = match name {
                "" => "$".to_string(),
                "RepresentationID" => self.id().to_string(),
                "Number" => format!("{number:0width$}"),
                "Time" => format!("{time:0width$}"),
                "Bandwidth" => format!("{:0width$}", self.bandwidth()),
                _ => continue,
            };
            out.push_str(&value);
        }
        out
    }
}

/// The sound for a video track: the main language, in the same container if
/// there is one, in the best quality.
fn sound_for<'r, 'a>(video: &Representation, all: &'r [Representation<'a>]) -> Option<&'r Representation<'a>> {
    let main = |r: &Representation| r.set.all("Role").any(|role| role.attr("value") == Some("main"));
    all.iter()
        .filter(|r| r.kind == Kind::Audio)
        .max_by_key(|r| (main(r), r.container() == video.container(), std::cmp::Reverse(r.set_index), r.bandwidth()))
}

/// What to download for `variant`.
fn source_of(mpd: &Node, url: &Url, variant: &MediaVariant) -> Result<StreamSource, FDownlyError> {
    let all = representations(mpd, url)?;
    let chosen = all
        .iter()
        .find(|r| r.variant(&variant.url).url == variant.url && (r.kind == Kind::Audio) == variant.audio_only)
        .ok_or_else(|| FDownlyError::InvalidOperation("Could not find matching DASH representation".into()))?;

    let mut tracks = vec![chosen.urls()?];
    let mut extension = match (chosen.kind, chosen.container()) {
        (_, "webm") => "webm",
        (Kind::Audio, _) => "m4a",
        (Kind::Video, _) => "mp4",
    };
    if chosen.kind == Kind::Video && !chosen.has_sound() {
        if let Some(sound) = sound_for(chosen, &all) {
            tracks.push(sound.urls()?);
            if extension == "webm" && sound.container() != "webm" {
                extension = "mkv"; // the one that takes both
            }
        }
    }
    Ok(StreamSource::finished(tracks, extension))
}

// ── ProtocolHandler impl ─────────────────────────────────────────────────

#[async_trait::async_trait]
impl ProtocolHandler for DashHandler {
    fn protocol(&self) -> MediaProtocol {
        MediaProtocol::Dash
    }

    async fn resolve_variants(
        &self,
        url: &str,
        headers: &[(String, String)],
    ) -> Result<Vec<MediaVariant>, FDownlyError> {
        let (mpd, base) = self.fetch_mpd(url, headers).await?;
        let mut variants: Vec<MediaVariant> = representations(&mpd, &base)?.iter().map(|r| r.variant(url)).collect();

        // Sort: video by height desc, audio last
        variants.sort_by(|a, b| {
            a.audio_only
                .cmp(&b.audio_only)
                .then_with(|| b.height.unwrap_or(0).cmp(&a.height.unwrap_or(0)))
                .then_with(|| b.bandwidth.unwrap_or(0).cmp(&a.bandwidth.unwrap_or(0)))
        });
        Ok(variants)
    }

    async fn get_source(
        &self,
        variant: &MediaVariant,
        headers: &[(String, String)],
    ) -> Result<StreamSource, FDownlyError> {
        let (mpd, base) = self.fetch_mpd(&variant.url, headers).await?;
        source_of(&mpd, &base, variant)
    }
}

// ── Tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    const URL: &str = "https://cdn.test/v/manifest.mpd?t=1";

    /// The source of the variant labelled `label`.
    fn resolve(xml: &str, label: &str) -> Result<StreamSource, FDownlyError> {
        let (mpd, url) = (parse_xml(xml)?, Url::parse(URL).unwrap());
        let variant = representations(&mpd, &url)?.iter().map(|r| r.variant(URL)).find(|v| v.label == label);
        source_of(&mpd, &url, &variant.expect("variant"))
    }

    fn mpd(attrs: &str, sets: &str) -> String {
        format!(r#"<?xml version="1.0"?><MPD xmlns="urn:mpeg:dash:schema:mpd:2011" {attrs}><Period>{sets}</Period></MPD>"#)
    }

    fn vod(sets: &str) -> String {
        mpd(r#"mediaPresentationDuration="PT5S""#, sets)
    }

    #[test]
    fn test_iso8601_duration() {
        for (text, secs) in [("PT1H2M3.5S", 3723.5), ("PT30S", 30.0), ("PT2M", 120.0), ("P1DT1S", 86_401.0)] {
            assert!((parse_iso8601_duration(text) - secs).abs() < 0.01, "{text}");
        }
    }

    /// Video comes with its sound, and templates are inherited: a template
    /// inside one quality does not apply to the others.
    #[test]
    fn video_and_sound_tracks() {
        let xml = vod(
            r#"<AdaptationSet mimeType="video/mp4">
                 <SegmentTemplate media="$RepresentationID$/$Number%03d$.m4s" initialization="$RepresentationID$/init.mp4" startNumber="0" timescale="1000" duration="2000"/>
                 <Representation id="hi" bandwidth="3000000" height="1080" codecs="avc1.4d401f">
                   <SegmentTemplate media="own-$Number$.m4s"/>
                 </Representation>
                 <Representation id="lo" bandwidth="500000" height="360" codecs="avc1.4d401e"/>
               </AdaptationSet>
               <AdaptationSet mimeType="audio/mp4" lang="fr">
                 <BaseURL>fr/</BaseURL>
                 <Representation id="a1" bandwidth="64000"><BaseURL>low.m4a</BaseURL></Representation>
                 <Representation id="a2" bandwidth="128000"><BaseURL>high.m4a?a=1&amp;b=2</BaseURL></Representation>
               </AdaptationSet>
               <AdaptationSet mimeType="audio/mp4" lang="en">
                 <Representation id="a3" bandwidth="256000"><BaseURL>en.m4a</BaseURL></Representation>
               </AdaptationSet>
               <AdaptationSet mimeType="text/vtt"><Representation id="s"><BaseURL>s.vtt</BaseURL></Representation></AdaptationSet>"#,
        );
        let sound = vec!["https://cdn.test/v/fr/high.m4a?a=1&b=2".to_string()];

        let low = resolve(&xml, "360p").unwrap();
        let video = ["init.mp4", "000.m4s", "001.m4s", "002.m4s"].map(|f| format!("https://cdn.test/v/lo/{f}"));
        assert_eq!(low.tracks, [video.to_vec(), sound.clone()]);
        assert_eq!(low.extension, "mp4");

        let high = resolve(&xml, "1080p").unwrap();
        assert_eq!(high.tracks[0][..2], ["https://cdn.test/v/hi/init.mp4", "https://cdn.test/v/own-0.m4s"]);

        let audio = resolve(&xml, "Audio 128kbps").unwrap();
        assert_eq!((audio.tracks, audio.extension), (vec![sound], "m4a"));
    }

    #[test]
    fn segment_timeline() {
        let xml = vod(
            r#"<AdaptationSet contentType="video"><SegmentTemplate media="$Time$-$Number$.m4s" timescale="10">
                 <SegmentTimeline><S t="5" d="10" r="1"/><S d="4"/><S t="30" d="10" r="-1"/></SegmentTimeline>
               </SegmentTemplate><Representation id="v" height="720"/></AdaptationSet>"#,
        );
        let files = ["5-1", "15-2", "25-3", "30-4", "40-5"].map(|f| format!("https://cdn.test/v/{f}.m4s"));
        assert_eq!(resolve(&xml, "720p").unwrap().tracks, [files.to_vec()]);
    }

    #[test]
    fn segment_list() {
        let xml = vod(
            r#"<AdaptationSet mimeType="video/webm"><Representation id="v" height="720" codecs="vp9,opus"><SegmentList>
                 <Initialization sourceURL="i.webm"/><SegmentURL media="1.webm"/><SegmentURL media="2.webm"/>
               </SegmentList></Representation></AdaptationSet>
               <AdaptationSet mimeType="audio/webm"><Representation id="a"><BaseURL>a.webm</BaseURL></Representation></AdaptationSet>"#,
        );
        let source = resolve(&xml, "720p").unwrap();
        let files = ["i", "1", "2"].map(|f| format!("https://cdn.test/v/{f}.webm"));
        assert_eq!((source.tracks, source.extension), (vec![files.to_vec()], "webm"), "has its own sound");
    }

    #[test]
    fn refuses_what_it_cannot_save() {
        let video = |inside: &str| {
            format!(r#"<AdaptationSet mimeType="video/mp4"><Representation id="v" height="720">{inside}</Representation></AdaptationSet>"#)
        };
        let file = video("<BaseURL>v.mp4</BaseURL>");
        let reason = |xml: &str| match resolve(xml, "720p") {
            Err(FDownlyError::UnsupportedStream(why)) => why,
            other => panic!("{other:?}"),
        };
        assert!(resolve(&vod(&file), "720p").is_ok());
        assert!(reason(&mpd(r#"type="dynamic""#, &file)).contains("live"));
        assert!(reason(&vod(&format!("{file}</Period><Period>{file}"))).contains("parts"));
        assert!(reason(&vod(&video("<ContentProtection/><BaseURL>v.mp4</BaseURL>"))).contains("encrypted"));
        assert!(reason(&vod(&video(r#"<SegmentList><SegmentURL mediaRange="0-9"/></SegmentList>"#))).contains("format"));

        let endless = r#"<SegmentTemplate media="$Number$"><SegmentTimeline><S d="1" r="999999999999"/></SegmentTimeline></SegmentTemplate>"#;
        assert!(resolve(&vod(&video(endless)), "720p").is_err());
        assert!(parse_xml(&"<a>".repeat(100_000)).is_err());
    }
}
