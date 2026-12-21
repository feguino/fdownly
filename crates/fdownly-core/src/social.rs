//! YouTube / Facebook / TikTok: the video file(s) behind a page link.
//!
//! Adapted from GovarJabbar, novincode/dlman PR #21 (7698665).
//! - YouTube: the InnerTube `player` API as the Android app (then iOS) — plain
//!   googlevideo URLs, no signature deciphering, no JS.
//! - Facebook / TikTok: fetch the page like a desktop browser and read the media
//!   URL out of its inline JSON (yt-dlp's route). TikTok's file needs the
//!   `tt_chain_token` cookie its page sets, plus a Referer.
//!
//! - Other sites, subtitles and playlists: yt-dlp (`social/other.rs`).
//!
//! Anonymous on purpose: the user's own cookies are never sent, so only public
//! videos work. Every request stays on the site's own hosts.

mod other;
pub use other::{is_playlist, link_kind, playlist, LinkKind, PlaylistEntry, VideoPlaylist};

use crate::error::FDownlyError;
use crate::network::Route;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
#[cfg(not(test))]
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

/// One downloadable choice for a video.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SocialFormat {
    pub id: String,
    pub label: String,
    pub size: Option<u64>,
    #[serde(skip)]
    pub video_url: String,
    /// Separate audio track to merge with `video_url` (YouTube above 360p).
    #[serde(skip)]
    pub audio_url: Option<String>,
    /// Extension of the finished file ("mp4" / "m4a" / "mp3" / "opus").
    #[serde(skip)]
    pub ext: String,
    /// What FFmpeg makes of `video_url`'s file; see [`convert_args`].
    #[serde(skip)]
    pub convert: Option<String>,
    /// `video_url` is a stream's playlist; take the picture of this height.
    #[serde(skip)]
    pub stream_height: Option<u64>,
}

impl SocialFormat {
    pub fn needs_ffmpeg(&self) -> bool {
        self.audio_url.is_some() || self.convert.is_some()
    }

    pub fn is_subtitle(&self) -> bool {
        self.id.starts_with("sub-")
    }

    fn is_audio(&self) -> bool {
        self.label.starts_with("Audio only · ")
    }

    fn height(&self) -> Option<u64> {
        self.label.split_once('p')?.0.parse().ok()
    }
}

/// Whether a format id stands for a choice that FFmpeg has to finish.
pub fn id_needs_ffmpeg(id: &str) -> bool {
    ["yt-v", "yt-mp3-", "yt-opus", "ot-j", "ot-mp3-"]
        .iter()
        .filter_map(|p| id.strip_prefix(p))
        .any(|n| n.parse::<u32>().is_ok())
}

/// MP3 bitrates on offer, in kbps.
const MP3_KBPS: [u64; 3] = [320, 192, 128];

#[derive(Debug, Clone, Serialize)]
pub struct SocialVideo {
    pub site: String,
    pub title: String,
    pub formats: Vec<SocialFormat>,
    /// It is recorded, until it ends or is stopped.
    pub live: bool,
    /// Headers the media server wants back (TikTok).
    #[serde(skip)]
    pub referrer: Option<String>,
    #[serde(skip)]
    pub cookies: Option<String>,
}

impl SocialVideo {
    /// The format for a wish that holds for any video: "best", a height (or the
    /// nearest below, else the lowest), "m4a", "mp3-320", or a format's own id.
    pub fn pick(&self, quality: &str) -> Option<&SocialFormat> {
        let own = self.formats.iter().find(|f| f.id == quality);
        let audio = || self.formats.iter().filter(|f| f.is_audio());
        // From high to low.
        let videos = || self.formats.iter().filter(|f| !f.is_audio() && !f.is_subtitle());
        own.or_else(|| match quality {
            "best" => videos().next().or_else(|| audio().next()),
            "m4a" => audio()
                .find(|f| f.ext == "m4a")
                .or_else(|| audio().find(|f| f.convert.is_none()))
                .or_else(|| audio().next()),
            _ if quality.starts_with("mp3-") => {
                audio().find(|f| f.convert.as_deref() == Some(quality)).or_else(|| audio().find(|f| f.ext == "mp3"))
            }
            _ => {
                let limit: u64 = quality.parse().ok()?;
                videos()
                    .find(|f| f.height().is_some_and(|h| h <= limit))
                    .or_else(|| videos().last())
                    .or_else(|| audio().next())
            }
        })
    }
}

/// Whether a wish for any video ([`SocialVideo::pick`]) is one FDownly knows.
pub fn is_quality(quality: &str) -> bool {
    matches!(quality, "best" | "m4a")
        || quality.parse::<u32>().is_ok()
        || quality.strip_prefix("mp3-").and_then(|k| k.parse().ok()).is_some_and(|k| MP3_KBPS.contains(&k))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Site {
    YouTube,
    Facebook,
    TikTok,
    /// Another site of a fixed list, looked up by yt-dlp.
    Other,
}

const YT_HOSTS: &[&str] = &["youtube.com", "youtu.be", "youtube-nocookie.com"];
const FB_HOSTS: &[&str] = &["facebook.com", "fb.watch", "fb.com"];
const TT_HOSTS: &[&str] = &["tiktok.com"];

const CHROME_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36";

pub fn host_on(host: &str, domains: &[&str]) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    domains
        .iter()
        .any(|d| h == *d || h.ends_with(&format!(".{d}")))
}

pub fn site_of(url: &url::Url) -> Option<Site> {
    let host = url.host_str()?;
    if !matches!(url.scheme(), "https" | "http")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    if host_on(host, YT_HOSTS) {
        Some(Site::YouTube)
    } else if host_on(host, FB_HOSTS) {
        Some(Site::Facebook)
    } else if host_on(host, TT_HOSTS) {
        Some(Site::TikTok)
    } else {
        other::name_of(host).map(|_| Site::Other)
    }
}

fn site_hosts(site: Site) -> &'static [&'static str] {
    match site {
        Site::YouTube => YT_HOSTS,
        Site::Facebook => FB_HOSTS,
        Site::TikTok => TT_HOSTS,
        Site::Other => &[], // yt-dlp asks, not FDownly's client.
    }
}

fn media_hosts(site: Site) -> &'static [&'static str] {
    match site {
        Site::YouTube => &["googlevideo.com"],
        Site::Facebook => &["fbcdn.net"],
        Site::TikTok => &[
            "tiktok.com",
            "tiktokcdn.com",
            "tiktokcdn-us.com",
            "tiktokv.com",
        ],
        Site::Other => &[],
    }
}

fn media_ok(site: Site, u: &str) -> bool {
    if site == Site::Other {
        return other::public_https(u);
    }
    url::Url::parse(u)
        .ok()
        .filter(|u| {
            u.scheme() == "https"
                && u.username().is_empty()
                && u.password().is_none()
                && u.port().is_none()
        })
        .and_then(|u| u.host_str().map(|h| host_on(h, media_hosts(site))))
        .unwrap_or(false)
}

/// Media links live for hours; this only has to cover choosing from the menu.
const LOOKUP_TTL: Duration = Duration::from_secs(10 * 60);
type Slot = Arc<tokio::sync::Mutex<Option<(Instant, SocialVideo)>>>;
type Lookups = HashMap<String, Slot>;

#[cfg(not(test))]
fn with_lookups<T>(f: impl FnOnce(&mut Lookups) -> T) -> T {
    static LOOKUPS: LazyLock<Mutex<Lookups>> = LazyLock::new(Default::default);
    f(&mut LOOKUPS.lock().unwrap_or_else(|e| e.into_inner()))
}

// Each current-thread Tokio test owns its fixtures. An adapter change in a
// parallel test must not discard them and trigger a real network request.
#[cfg(test)]
fn with_lookups<T>(f: impl FnOnce(&mut Lookups) -> T) -> T {
    thread_local! {
        static LOOKUPS: std::cell::RefCell<Lookups> = Default::default();
    }
    LOOKUPS.with_borrow_mut(f)
}

/// One lookup per video: a second request for the same page waits for the first.
fn lookup_slot(page: &str) -> Slot {
    let key = url::Url::parse(page)
        .ok()
        .filter(|u| site_of(u) == Some(Site::YouTube))
        .and_then(|u| youtube_id(&u))
        .unwrap_or_else(|| page.to_string());
    with_lookups(|lookups| {
        // A slot that is locked or held elsewhere is in use; the rest go once stale.
        lookups.retain(|_, slot| {
            Arc::strong_count(slot) > 1
                || slot
                    .try_lock()
                    .is_ok_and(|v| v.as_ref().is_some_and(|(at, _)| at.elapsed() < LOOKUP_TTL))
        });
        lookups.entry(key).or_default().clone()
    })
}

/// Media links can be tied to the address that asked for them, which changed.
pub(crate) fn forget_lookups() {
    with_lookups(HashMap::clear);
}

/// Answer the next lookup of a page.
#[cfg(test)]
pub(crate) async fn remember(page: &str, video: SocialVideo) {
    *lookup_slot(page).lock().await = Some((Instant::now(), video));
}

/// [`resolve`], remembering the answer so that choosing a quality does not
/// look the same page up again.
pub async fn resolve_cached(page: &str, route: &Route) -> Result<SocialVideo, FDownlyError> {
    let slot = lookup_slot(page);
    let mut known = slot.lock().await;
    if let Some((at, video)) = known.as_ref() {
        if at.elapsed() < LOOKUP_TTL {
            return Ok(video.clone());
        }
    }
    let video = resolve(page, route).await?;
    *known = Some((Instant::now(), video.clone()));
    Ok(video)
}

/// The video and the chosen format for a download. The remembered answer is used
/// up, so trying again after a refused link starts from fresh ones.
pub async fn take_format(
    page: &str,
    format_id: &str,
    route: &Route,
) -> Result<(SocialVideo, SocialFormat), FDownlyError> {
    let pick = |video: SocialVideo| {
        let format = video.pick(format_id).cloned();
        format.map(|f| (video, f))
    };
    let known = lookup_slot(page).lock().await.take();
    if let Some((at, video)) = known {
        if at.elapsed() < LOOKUP_TTL {
            if let Some(found) = pick(video) {
                return Ok(found);
            }
        }
    }
    pick(resolve(page, route).await?)
        .ok_or_else(|| err("That quality is no longer offered — open the menu again"))
}

/// The formats behind `page` (a YouTube / Facebook / TikTok link).
pub async fn resolve(page: &str, route: &Route) -> Result<SocialVideo, FDownlyError> {
    let url = url::Url::parse(page).map_err(|_| FDownlyError::InvalidUrl(page.to_string()))?;
    let site = site_of(&url).ok_or_else(|| FDownlyError::InvalidUrl(page.to_string()))?;
    let client = route
        .bind(reqwest::Client::builder())?
        .timeout(Duration::from_secs(20))
        // A redirect may only stay on the site (vm.tiktok.com → www.tiktok.com).
        .redirect(reqwest::redirect::Policy::custom(move |a| {
            let ok = a.previous().len() < 10
                && a.url()
                    .host_str()
                    .map(|h| host_on(h, site_hosts(site)))
                    .unwrap_or(false);
            if ok {
                a.follow()
            } else {
                a.stop()
            }
        }))
        .build()
        .map_err(|e| FDownlyError::Unknown(e.to_string()))?;
    let mut v = match site {
        Site::YouTube => youtube(&client, &url, route).await?,
        Site::Facebook => facebook(&client, &url).await?,
        Site::TikTok => tiktok(&client, &url, route).await?,
        Site::Other => {
            let name = url.host_str().and_then(other::name_of).unwrap_or_default();
            let (link, extra) = other::lookup_link(name, &url);
            let j = run_ytdlp(&ytdlp()?, &link, &[&["--no-playlist"], extra].concat(), route).await?;
            let mut video = other::formats(name, &j)?;
            video.formats.extend(other::subtitles(&j));
            video
        }
    };
    v.formats.retain(|f| {
        // Subtitles were checked as they were read.
        f.is_subtitle()
            || media_ok(site, &f.video_url) && f.audio_url.as_deref().map_or(true, |a| media_ok(site, a))
    });
    if v.formats.iter().all(SocialFormat::is_subtitle) {
        return Err(FDownlyError::Unknown(
            "No downloadable video found (private, login-only or removed?)".into(),
        ));
    }
    Ok(v)
}

fn ytdlp() -> Result<std::path::PathBuf, FDownlyError> {
    find_tool("yt-dlp").ok_or_else(|| err("yt-dlp is needed for this site. Install it in Settings → Dependencies."))
}

fn err(msg: impl Into<String>) -> FDownlyError {
    FDownlyError::Unknown(msg.into())
}

// ---------------------------------------------------------------------------
// YouTube

/// The 11-character id in a YouTube link.
pub fn youtube_id(url: &url::Url) -> Option<String> {
    let ok = |s: &str| {
        s.len() == 11
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    let host = url.host_str()?.to_ascii_lowercase();
    let segs: Vec<&str> = url.path_segments()?.filter(|s| !s.is_empty()).collect();
    let id = if host_on(&host, &["youtu.be"]) {
        segs.first().map(|s| s.to_string())
    } else if let Some((_, v)) = url.query_pairs().find(|(k, _)| k == "v") {
        Some(v.into_owned())
    } else if segs.len() >= 2 && ["shorts", "live", "embed", "v"].contains(&segs[0]) {
        Some(segs[1].to_string())
    } else {
        None
    }?;
    ok(&id).then_some(id)
}

/// (clientName, clientVersion, user agent, X-YouTube-Client-Name, extra client fields)
const YT_CLIENTS: &[(&str, &str, &str, &str, &[(&str, &str)])] = &[
    (
        "ANDROID",
        "20.10.38",
        "com.google.android.youtube/20.10.38 (Linux; U; Android 11) gzip",
        "3",
        &[("osName", "Android"), ("osVersion", "11")],
    ),
    (
        "IOS",
        "20.10.4",
        "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
        "5",
        &[
            ("deviceMake", "Apple"),
            ("deviceModel", "iPhone16,2"),
            ("osName", "iPhone"),
            ("osVersion", "18.3.2.22D82"),
        ],
    ),
];

async fn youtube(
    client: &reqwest::Client,
    url: &url::Url,
    route: &Route,
) -> Result<SocialVideo, FDownlyError> {
    let id = youtube_id(url).ok_or_else(|| err("Not a YouTube video link"))?;
    // yt-dlp first: YouTube now cuts the Android/iOS player URLs off after the first
    // MB on longer videos (no PO token), and yt-dlp solves the web player's JS check.
    if let Some(ytdlp) = find_tool("yt-dlp") {
        return youtube_ytdlp(&ytdlp, &id, route).await;
    }
    // Without yt-dlp only short videos download fully (Tarteel's InnerTube route).
    let mut last = err("YouTube refused every client");
    for (name, version, ua, num, extra) in YT_CLIENTS {
        let mut c = serde_json::json!({
            "clientName": name, "clientVersion": version, "hl": "en", "timeZone": "UTC", "utcOffsetMinutes": 0,
        });
        for (k, v) in extra.iter() {
            c[*k] = Value::from(*v);
        }
        let body = serde_json::json!({"videoId": id, "context": {"client": c}, "contentCheckOk": true, "racyCheckOk": true});
        let res = client
            .post("https://www.youtube.com/youtubei/v1/player?prettyPrint=false")
            .header("user-agent", *ua)
            .header("origin", "https://www.youtube.com")
            .header("x-youtube-client-name", *num)
            .header("x-youtube-client-version", *version)
            .json(&body)
            .send()
            .await?;
        if !res.status().is_success() {
            last = err(format!("YouTube answered HTTP {}", res.status()));
            continue;
        }
        let j: Value = res.json().await?;
        match youtube_formats(&j) {
            Ok(v) => return Ok(v),
            Err(e) => last = e,
        }
    }
    Err(last)
}

async fn youtube_ytdlp(
    ytdlp: &std::path::Path,
    id: &str,
    route: &Route,
) -> Result<SocialVideo, FDownlyError> {
    // id is checked: [A-Za-z0-9_-]{11}
    let j = run_ytdlp(ytdlp, &format!("https://www.youtube.com/watch?v={id}"), &["--no-playlist"], route).await?;
    if other::is_live(&j) {
        return other::formats("YouTube", &j);
    }
    let mut video = youtube_formats(&ytdlp_as_player(&j))?;
    video.formats.extend(other::subtitles(&j));
    Ok(video)
}

/// `yt-dlp -J <url>`; `url` must already be a checked site link.
async fn run_ytdlp(
    ytdlp: &std::path::Path,
    url: &str,
    args: &[&str],
    route: &Route,
) -> Result<Value, FDownlyError> {
    // A GUI app's PATH lacks Homebrew's, where yt-dlp finds deno for the JS challenge.
    let path = std::env::join_paths(
        ["/opt/homebrew/bin", "/usr/local/bin"]
            .iter()
            .map(std::path::PathBuf::from)
            .chain(std::env::split_paths(
                &std::env::var_os("PATH").unwrap_or_default(),
            )),
    )
    .unwrap_or_default();
    let mut cmd = crate::dependencies::command(ytdlp);
    cmd.args(["-J", "--no-warnings", "--ignore-config"]).args(args);
    if let Some(adapter) = route.adapter()? {
        cmd.args(["--source-address", &adapter.ip.to_string()]);
    }
    cmd.arg("--")
    .arg(url)
    .env("PATH", path)
    .stdin(std::process::Stdio::null());
    let out = tokio::time::timeout(Duration::from_secs(45), cmd.output())
        .await
        .map_err(|_| err("yt-dlp took too long"))??;
    if !out.status.success() {
        let e = String::from_utf8_lossy(&out.stderr);
        let line = e
            .lines()
            .rev()
            .find(|l| l.contains("ERROR"))
            .unwrap_or("failed");
        return Err(err(format!(
            "yt-dlp: {}",
            line.trim_start_matches("ERROR: ")
                .chars()
                .take(200)
                .collect::<String>()
        )));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| err(format!("yt-dlp output: {e}")))
}

/// TikTok via yt-dlp: the plain H.264 files (play everywhere), best first, with the
/// cookies + Referer the CDN wants.
fn tiktok_from_ytdlp(j: &Value) -> Option<SocialVideo> {
    let mut fs: Vec<&Value> = j["formats"]
        .as_array()?
        .iter()
        .filter(|f| {
            f["protocol"] == "https"
                && f["vcodec"]
                    .as_str()
                    .map_or(false, |c| c.starts_with("h264"))
                && f["acodec"] != "none"
        })
        .collect();
    fs.sort_by_key(|f| {
        std::cmp::Reverse((
            f["height"].as_u64().unwrap_or(0),
            f["tbr"].as_f64().unwrap_or(0.0) as u64,
        ))
    });
    let best = *fs.first()?;
    let title = j["title"]
        .as_str()
        .or(j["description"].as_str())
        .unwrap_or("TikTok video");
    Some(SocialVideo {
        site: "TikTok".into(),
        title: title
            .chars()
            .filter(|c| !c.is_control())
            .take(120)
            .collect(),
        formats: vec![SocialFormat {
            id: "tt-play".into(),
            label: best["height"]
                .as_u64()
                .map_or("Original".into(), |h| format!("{h}p · original")),
            size: best["filesize"].as_u64(),
            video_url: best["url"].as_str()?.to_string(),
            audio_url: None,
            ext: "mp4".into(),
            convert: None,
            ..Default::default()
        }],
        referrer: Some(
            best["http_headers"]["Referer"]
                .as_str()
                .unwrap_or("https://www.tiktok.com/")
                .to_string(),
        ),
        cookies: other::cookies_of(best),
        live: false,
    })
}

/// yt-dlp's `-J` in the shape of an InnerTube `player` answer, so one picker serves both.
pub fn ytdlp_as_player(j: &Value) -> Value {
    let (mut muxed, mut adaptive) = (vec![], vec![]);
    for f in j["formats"].as_array().into_iter().flatten() {
        // Plain https files only. "140-drc" is skipped; multi-language videos name
        // tracks "140-0", "140-1"… — only the original (default) one is kept.
        let id = f["format_id"].as_str().unwrap_or("");
        let (base, suffix) = id.split_once('-').unwrap_or((id, ""));
        let Ok(itag) = base.parse::<u64>() else {
            continue;
        };
        let note = f["format_note"].as_str().unwrap_or("");
        let dubbed = !suffix.is_empty() && !note.contains("original") && !note.contains("default");
        if f["protocol"] != "https" || suffix == "drc" || dubbed {
            continue;
        }
        let (v, a) = (
            f["vcodec"].as_str().unwrap_or("none"),
            f["acodec"].as_str().unwrap_or("none"),
        );
        let kind = if v == "none" { "audio" } else { "video" };
        let codecs = [v, a]
            .iter()
            .filter(|c| **c != "none")
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        let size = f["filesize"]
            .as_u64()
            .or_else(|| f["filesize_approx"].as_u64());
        let x = serde_json::json!({
            "itag": itag,
            "url": f["url"],
            "mimeType": format!("{kind}/{}; codecs=\"{codecs}\"", f["ext"].as_str().unwrap_or("").replace("m4a", "mp4")),
            "height": f["height"],
            "contentLength": size.map(|n| n.to_string()),
            "bitrate": (f["tbr"].as_f64().unwrap_or(0.0) * 1000.0) as u64,
        });
        if v != "none" && a != "none" {
            muxed.push(x)
        } else {
            adaptive.push(x)
        }
    }
    let live = j["is_live"] == Value::Bool(true);
    serde_json::json!({
        "playabilityStatus": {"status": "OK"},
        "videoDetails": {
            "title": j["title"],
            "isLive": live,
            "lengthSeconds": j["duration"].as_f64().map(|s| s.round().to_string()),
        },
        "streamingData": {"formats": muxed, "adaptiveFormats": adaptive},
    })
}

struct YtStream<'a> {
    itag: u64,
    url: &'a str,
    mime: &'a str,
    height: u64,
    bytes: Option<u64>,
    bitrate: u64,
}

fn yt_stream(f: &Value) -> Option<YtStream<'_>> {
    // Dubbed tracks are skipped; only the original audio.
    if f["audioTrack"]["audioIsDefault"] == Value::Bool(false) {
        return None;
    }
    Some(YtStream {
        itag: f["itag"].as_u64()?,
        url: f["url"].as_str()?, // (signatureCipher-only formats are skipped)
        mime: f["mimeType"].as_str()?,
        height: f["height"].as_u64().unwrap_or(0),
        bytes: f["contentLength"].as_str().and_then(|s| s.parse().ok()),
        bitrate: f["bitrate"].as_u64().unwrap_or(0),
    })
}

/// The choices in a `player` response: each height up to 4K as MP4 video + the
/// best AAC audio (merged after download), the muxed 360p MP4, and audio only.
pub fn youtube_formats(j: &Value) -> Result<SocialVideo, FDownlyError> {
    let ps = &j["playabilityStatus"];
    if ps["status"] != "OK" {
        return Err(err(format!(
            "YouTube: {}",
            ps["reason"]
                .as_str()
                .unwrap_or(ps["status"].as_str().unwrap_or("unplayable"))
        )));
    }
    if j["videoDetails"]["isLive"] == Value::Bool(true) {
        return Err(err("yt-dlp is needed to record live streams. Install it in Settings → Dependencies."));
    }
    let title = j["videoDetails"]["title"]
        .as_str()
        .unwrap_or("YouTube video")
        .to_string();
    let sd = &j["streamingData"];
    let list = |k: &str| -> Vec<YtStream> {
        sd[k]
            .as_array()
            .map(|a| a.iter().filter_map(yt_stream).collect())
            .unwrap_or_default()
    };
    let (muxed, adaptive) = (list("formats"), list("adaptiveFormats"));

    let audio = adaptive
        .iter()
        .filter(|s| s.mime.starts_with("audio/mp4"))
        .max_by_key(|s| s.bitrate);
    let mut out = Vec::new();
    if let Some(a) = audio {
        let mut videos: Vec<&YtStream> = adaptive
            .iter()
            .filter(|s| s.mime.starts_with("video/mp4") && s.height > 0 && s.height <= 2160)
            .collect();
        // Per height: H.264 first (plays everywhere), then AV1; higher bitrate wins a tie.
        videos.sort_by_key(|s| {
            (
                std::cmp::Reverse(s.height),
                !s.mime.contains("avc1"),
                std::cmp::Reverse(s.bitrate),
            )
        });
        videos.dedup_by_key(|s| s.height);
        for v in videos {
            let codec = if v.mime.contains("avc1") {
                "H.264"
            } else if v.mime.contains("av01") {
                "AV1"
            } else {
                "MP4"
            };
            out.push(SocialFormat {
                id: format!("yt-v{}", v.itag),
                label: format!("{}p · {}", v.height, codec),
                size: v.bytes.zip(a.bytes).map(|(x, y)| x + y),
                video_url: v.url.to_string(),
                audio_url: Some(a.url.to_string()),
                ext: "mp4".into(),
                convert: None,
                ..Default::default()
            });
        }
    }
    if let Some(m) = muxed
        .iter()
        .filter(|s| s.mime.starts_with("video/mp4"))
        .max_by_key(|s| s.height)
    {
        out.push(SocialFormat {
            id: format!("yt-m{}", m.itag),
            label: format!("{}p · single file", m.height),
            size: m.bytes,
            video_url: m.url.to_string(),
            audio_url: None,
            ext: "mp4".into(),
            convert: None,
            ..Default::default()
        });
    }
    let opus = adaptive
        .iter()
        .filter(|s| s.mime.starts_with("audio/webm") && s.mime.contains("opus"))
        .max_by_key(|s| s.bitrate);
    // YouTube has no MP3: it is made from the best track there is.
    if let Some(best) = audio.into_iter().chain(opus).max_by_key(|s| s.bitrate) {
        let seconds = j["videoDetails"]["lengthSeconds"]
            .as_str()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|s| *s > 0);
        for kbps in MP3_KBPS {
            out.push(SocialFormat {
                id: format!("yt-mp3-{kbps}"),
                label: format!("Audio only · MP3 {kbps} kbps"),
                size: seconds.map(|s| s * kbps * 125),
                video_url: best.url.to_string(),
                audio_url: None,
                ext: "mp3".into(),
                convert: Some(format!("mp3-{kbps}")),
                ..Default::default()
            });
        }
    }
    if let Some(a) = audio {
        out.push(SocialFormat {
            id: format!("yt-a{}", a.itag),
            label: "Audio only · M4A".into(),
            size: a.bytes,
            video_url: a.url.to_string(),
            audio_url: None,
            ext: "m4a".into(),
            convert: None,
            ..Default::default()
        });
    }
    if let Some(o) = opus {
        out.push(SocialFormat {
            id: format!("yt-opus{}", o.itag),
            label: "Audio only · Opus".into(),
            size: o.bytes,
            video_url: o.url.to_string(),
            audio_url: None,
            ext: "opus".into(),
            convert: Some("opus".into()),
            ..Default::default()
        });
    }
    if out.is_empty() {
        return Err(err("YouTube: no plain streams in the answer"));
    }
    Ok(SocialVideo {
        site: "YouTube".into(),
        title,
        formats: out,
        referrer: None,
        cookies: None,
        live: false,
    })
}

// ---------------------------------------------------------------------------
// Facebook / TikTok page scraping

/// A page as a desktop browser asks for it (a non-HTML `accept` gets a page without the video JSON).
async fn page(
    client: &reqwest::Client,
    url: &str,
) -> Result<(String, reqwest::header::HeaderMap), FDownlyError> {
    let res = client
        .get(url)
        .header("user-agent", CHROME_UA)
        .header(
            "accept",
            "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
        )
        .header("accept-language", "en-us,en;q=0.5")
        .header("sec-fetch-mode", "navigate")
        .send()
        .await?;
    if !res.status().is_success() {
        return Err(err(format!("Page answered HTTP {}", res.status())));
    }
    let headers = res.headers().clone();
    let bytes = res.bytes().await?;
    if bytes.len() > 16 << 20 {
        return Err(err("Page too large"));
    }
    Ok((String::from_utf8_lossy(&bytes).into_owned(), headers))
}

/// The JSON string value after the first `"key":"` in `hay`, unescaped.
pub fn json_str_after(hay: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\":\"");
    let start = hay.find(&pat)? + pat.len();
    let b = hay.as_bytes();
    let mut i = start;
    while i < b.len() && i - start < 8192 {
        match b[i] {
            b'\\' => i += 2,
            b'"' => return serde_json::from_str(&format!("\"{}\"", &hay[start..i])).ok(),
            _ => i += 1,
        }
    }
    None
}

fn html_unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        rest = &rest[p..];
        let end = rest.find(';').filter(|&e| e <= 10);
        let ent = end.map(|e| &rest[1..e]);
        let ch = match ent {
            Some("amp") => Some('&'),
            Some("quot") => Some('"'),
            Some("apos") => Some('\''),
            Some("lt") => Some('<'),
            Some("gt") => Some('>'),
            Some(e) if e.starts_with("#x") => u32::from_str_radix(&e[2..], 16)
                .ok()
                .and_then(char::from_u32),
            Some(e) if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match (ch, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// og:title, without Facebook's " | 12K views · 300 reactions" parts.
fn og_title(html: &str) -> Option<String> {
    let pat = "property=\"og:title\" content=\"";
    let start = html.find(pat).map(|p| p + pat.len())?;
    let raw = &html[start..start + html[start..].find('"')?];
    html_unescape(raw)
        .split(" | ")
        .map(str::trim)
        .filter(|p| {
            !p.is_empty() && p != &"Facebook" && !p.chars().next().unwrap().is_ascii_digit()
        })
        .max_by_key(|p| p.len())
        .map(|p| p.chars().filter(|c| !c.is_control()).take(150).collect())
}

const FB_HD: &[&str] = &[
    "browser_native_hd_url",
    "playable_url_quality_hd",
    "hd_src_no_ratelimit",
    "hd_src",
];
const FB_SD: &[&str] = &[
    "browser_native_sd_url",
    "playable_url",
    "sd_src_no_ratelimit",
    "sd_src",
];

async fn facebook(client: &reqwest::Client, url: &url::Url) -> Result<SocialVideo, FDownlyError> {
    let embed = format!(
        "https://www.facebook.com/plugins/video.php?href={}&show_text=false",
        urlencoding::encode(url.as_str())
    );
    let mut last = err("Facebook: no video in the page (private or login-only?)");
    for p in [url.to_string(), embed] {
        let html = match page(client, &p).await {
            Ok((h, _)) => h,
            Err(e) => {
                last = e;
                continue;
            }
        };
        let first = |keys: &[&str]| keys.iter().find_map(|k| json_str_after(&html, k));
        let (hd, sd) = (first(FB_HD), first(FB_SD));
        let mut formats = Vec::new();
        for (id, label, u) in [("fb-hd", "HD", hd), ("fb-sd", "SD", sd)] {
            if let Some(u) = u {
                formats.push(SocialFormat {
                    id: id.into(),
                    label: label.into(),
                    size: None,
                    video_url: u,
                    audio_url: None,
                    ext: "mp4".into(),
                    convert: None,
                    ..Default::default()
                });
            }
        }
        if !formats.is_empty() {
            let title = og_title(&html).unwrap_or_else(|| "Facebook video".into());
            return Ok(SocialVideo {
                site: "Facebook".into(),
                title,
                formats,
                referrer: None,
                cookies: None,
                live: false,
            });
        }
    }
    Err(last)
}

async fn tiktok(
    client: &reqwest::Client,
    url: &url::Url,
    route: &Route,
) -> Result<SocialVideo, FDownlyError> {
    // yt-dlp first (its TikTok API route is steady; the page sometimes comes back empty).
    if let Some(ytdlp) = find_tool("yt-dlp") {
        for _ in 0..2 {
            match run_ytdlp(&ytdlp, url.as_str(), &["--no-playlist"], route).await {
                Ok(j) => {
                    if let Some(v) = tiktok_from_ytdlp(&j) {
                        return Ok(v);
                    }
                }
                Err(e) => tracing::warn!("[social] yt-dlp TikTok: {e}"),
            }
        }
    }
    // TikTok now and then answers with an empty app shell: try again, then the
    // page by id (a share link that lands elsewhere loses it) — Tarteel's steps.
    let mut got = None;
    let mut last = err("TikTok: no video in the page (private, photo post or removed?)");
    for attempt in 0..3 {
        let target = match attempt {
            2 => match url.path().split('/').skip_while(|s| *s != "video").nth(1) {
                Some(id) if id.len() >= 15 && id.bytes().all(|b| b.is_ascii_digit()) => {
                    format!("https://www.tiktok.com/@/video/{id}")
                }
                _ => continue,
            },
            _ => url.to_string(),
        };
        match page(client, &target).await {
            Ok((h, hd)) if h.contains("\"playAddr\"") => {
                got = Some((h, hd));
                break;
            }
            Ok(_) => {}
            Err(e) => last = e,
        }
    }
    let (html, headers) = got.ok_or(last)?;
    let token = headers
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find_map(|c| {
            c.strip_prefix("tt_chain_token=")
                .map(|v| v.split(';').next().unwrap_or("").to_string())
        })
        .filter(|t| !t.is_empty() && t.bytes().all(|b| b.is_ascii_graphic() && b != b';'));

    let item = universal_data(&html);
    let item = item
        .as_ref()
        .map(|d| &d["__DEFAULT_SCOPE__"]["webapp.video-detail"]["itemInfo"]["itemStruct"]);
    let play = item
        .and_then(|i| i["video"]["playAddr"].as_str().map(str::to_string))
        .filter(|s| !s.is_empty())
        .or_else(|| json_str_after(&html, "playAddr"))
        .ok_or_else(|| err("TikTok: no video in the page (private, photo post or removed?)"))?;
    let height = item.and_then(|i| {
        i["video"]["height"]
            .as_u64()
            .or_else(|| i["video"]["height"].as_str()?.parse().ok())
    });
    let size = item.and_then(|i| {
        i["video"]["PlayAddrStruct"]["DataSize"]
            .as_str()?
            .parse()
            .ok()
    });
    let title = item
        .and_then(|i| i["desc"].as_str())
        .map(|d| {
            d.chars()
                .filter(|c| !c.is_control())
                .take(120)
                .collect::<String>()
        })
        .filter(|d| !d.trim().is_empty())
        .unwrap_or_else(|| "TikTok video".into());
    Ok(SocialVideo {
        site: "TikTok".into(),
        title,
        formats: vec![SocialFormat {
            id: "tt-play".into(),
            label: height.map_or("Original".into(), |h| format!("{h}p · original")),
            size,
            video_url: play,
            audio_url: None,
            ext: "mp4".into(),
            convert: None,
            ..Default::default()
        }],
        referrer: Some("https://www.tiktok.com/".into()),
        cookies: token.map(|t| format!("tt_chain_token={t}")),
        live: false,
    })
}

fn universal_data(html: &str) -> Option<Value> {
    let tag = html.find("id=\"__UNIVERSAL_DATA_FOR_REHYDRATION__\"")?;
    let start = tag + html[tag..].find('>')? + 1;
    let end = start + html[start..].find("</script>")?;
    serde_json::from_str(&html[start..end]).ok()
}

/// `url` into `dest` in 10 MB ranges (googlevideo throttles one big request), each retried.
pub async fn fetch_ranged(
    url: &str,
    route: &Route,
    referrer: Option<&str>,
    dest: &std::path::Path,
) -> Result<(), String> {
    use tokio::io::AsyncWriteExt;
    const CHUNK: u64 = 10 << 20;
    let client = route
        .bind(reqwest::Client::builder())
        .map_err(|e| e.to_string())?
        .user_agent(CHROME_UA)
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())?;
    if let Some(dir) = dest.parent() {
        tokio::fs::create_dir_all(dir)
            .await
            .map_err(|e| e.to_string())?;
    }
    let mut file = tokio::fs::File::create(dest)
        .await
        .map_err(|e| e.to_string())?;
    let mut at = 0u64;
    let mut total: Option<u64> = None;
    loop {
        let mut tries = 0;
        let body = loop {
            let r = client
                .get(url)
                .header("range", format!("bytes={}-{}", at, at + CHUNK - 1));
            let r = match referrer {
                Some(from) => r.header("referer", from),
                None => r,
            }
            .send()
            .await;
            match r {
                Ok(r) if r.status() == 416 && total.is_some() => break None, // past the end
                // A fresh link: 403 for its first seconds (see probe_url); retried below.
                Ok(r) if r.status() == 403 && at == 0 && tries < 4 => {}
                Ok(r) if r.status() == 206 => {
                    // "bytes 0-1023/98844734": the whole size, so a short answer is caught.
                    total = total.or_else(|| {
                        r.headers()
                            .get("content-range")?
                            .to_str()
                            .ok()?
                            .rsplit('/')
                            .next()?
                            .parse()
                            .ok()
                    });
                    match r.bytes().await {
                        Ok(b) => break Some(b),
                        Err(e) if tries >= 3 => return Err(e.to_string()),
                        Err(_) => {}
                    }
                }
                // No ranges here: the whole track in one go.
                Ok(mut r) if r.status().is_success() && at == 0 => {
                    let expected = r.content_length();
                    let mut got = 0;
                    while let Some(part) = r.chunk().await.map_err(|e| e.to_string())? {
                        file.write_all(&part).await.map_err(|e| e.to_string())?;
                        got += part.len() as u64;
                    }
                    file.flush().await.map_err(|e| e.to_string())?;
                    return match expected {
                        Some(t) if t != got => Err(format!("audio cut off at {got} of {t} bytes")),
                        _ => Ok(()),
                    };
                }
                Ok(r) if r.status().is_success() => {
                    return Err(format!("server ignored the range (HTTP {})", r.status()))
                }
                Ok(r) if tries >= 3 => return Err(format!("HTTP {}", r.status())),
                Err(e) if tries >= 3 => return Err(e.to_string()),
                _ => {}
            }
            tries += 1;
            tokio::time::sleep(Duration::from_secs(2 * tries)).await;
        };
        let Some(body) = body else { break };
        if body.is_empty() {
            break;
        }
        file.write_all(&body).await.map_err(|e| e.to_string())?;
        at += body.len() as u64;
        if total.map_or(true, |t| at >= t) {
            break;
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    match total {
        Some(t) if at == t => Ok(()),
        Some(t) => Err(format!(
            "audio cut off at {at} of {t} bytes (the site refused the rest)"
        )),
        None => Err("no size from the server".into()),
    }
}

pub use crate::dependencies::find_tool;

pub(crate) async fn join_tracks(
    url: &str,
    route: &Route,
    referrer: Option<&str>,
    video: &std::path::Path,
    destination: &std::path::Path,
    stop: impl std::future::Future<Output = FDownlyError>,
) -> Result<(), FDownlyError> {
    let mut ffmpeg = ffmpeg()?;
    let audio = video.with_extension("audio.m4a");
    let output = video.with_extension("joined.mp4");
    let assemble = async {
        fetch_ranged(url, route, referrer, &audio)
            .await
            .map_err(FDownlyError::Unknown)?;
        let status = ffmpeg
            .arg(video)
            .args(["-protocol_whitelist", "file", "-i"])
            .arg(&audio)
            .args(["-map", "0:v:0", "-map", "1:a:0", "-c", "copy"])
            .arg(&output)
            .status()
            .await?;
        if !status.success() {
            return Err(FDownlyError::Unknown(
                "FFmpeg could not join audio and video".into(),
            ));
        }
        Ok(())
    };
    let result = tokio::select! {
        biased;
        reason = stop => Err(reason),
        result = assemble => result,
    };
    let _ = tokio::fs::remove_file(audio).await;
    publish(result, video, &output, destination).await
}

/// Give FFmpeg's `output` the final name and drop its `source`. After a failure
/// or a pause the source stays, so that resuming only repeats this step.
async fn publish(
    result: Result<(), FDownlyError>,
    source: &std::path::Path,
    output: &std::path::Path,
    destination: &std::path::Path,
) -> Result<(), FDownlyError> {
    let result = match result {
        Ok(()) => tokio::fs::rename(output, destination)
            .await
            .map_err(FDownlyError::from),
        Err(e) => Err(e),
    };
    if result.is_ok() {
        let _ = tokio::fs::remove_file(source).await;
    }
    let _ = tokio::fs::remove_file(output).await;
    result
}

/// FFmpeg, ready for its first input file.
fn ffmpeg() -> Result<tokio::process::Command, FDownlyError> {
    let tool = find_tool("ffmpeg").ok_or_else(|| {
        FDownlyError::Unknown("FFmpeg is required to finish this download".into())
    })?;
    let mut command = crate::dependencies::command(tool);
    command.args([
        "-nostdin",
        "-loglevel",
        "error",
        "-y",
        "-protocol_whitelist",
        "file",
        "-i",
    ]);
    Ok(command)
}

/// The extension and FFmpeg arguments for a stored conversion: "mp3-<kbps>"
/// encodes, "opus" only changes the container (no quality lost).
fn convert_args(kind: &str) -> Option<(&'static str, Vec<String>)> {
    let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect();
    if kind == "opus" {
        return Some(("opus", args(&["-c:a", "copy"])));
    }
    let kbps = kind.strip_prefix("mp3-")?.parse::<u64>().ok()?;
    MP3_KBPS.contains(&kbps).then(|| {
        (
            "mp3",
            args(&["-c:a", "libmp3lame", "-b:a", &format!("{kbps}k")]),
        )
    })
}

/// Turn the downloaded audio track into the chosen audio format.
pub(crate) async fn convert_audio(
    kind: &str,
    source: &std::path::Path,
    destination: &std::path::Path,
    stop: impl std::future::Future<Output = FDownlyError>,
) -> Result<(), FDownlyError> {
    let (ext, args) = convert_args(kind)
        .ok_or_else(|| FDownlyError::Unknown(format!("Unknown audio format: {kind}")))?;
    let mut ffmpeg = ffmpeg()?;
    let output = source.with_extension(format!("converted.{ext}"));
    let convert = async {
        let status = ffmpeg
            .arg(source)
            .args(["-map", "0:a:0", "-vn"])
            .args(args)
            .arg(&output)
            .status()
            .await?;
        if !status.success() {
            return Err(FDownlyError::Unknown(format!(
                "FFmpeg could not convert the audio to {}",
                ext.to_uppercase()
            )));
        }
        Ok(())
    };
    let result = tokio::select! {
        biased;
        reason = stop => Err(reason),
        result = convert => result,
    };
    publish(result, source, &output, destination).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adapter_changes_only_clear_the_current_tests_lookups() {
        let page = "https://youtu.be/cacheTest03";
        let slot = lookup_slot(page);
        std::thread::spawn(forget_lookups).join().unwrap();
        assert!(Arc::ptr_eq(&slot, &lookup_slot(page)));
        forget_lookups();
        assert!(!Arc::ptr_eq(&slot, &lookup_slot(page)));
    }

    fn u(s: &str) -> url::Url {
        url::Url::parse(s).unwrap()
    }

    #[test]
    fn sites_and_ids() {
        assert_eq!(
            site_of(&u("https://m.youtube.com/watch?v=dQw4w9WgXcQ")),
            Some(Site::YouTube)
        );
        assert_eq!(
            site_of(&u("https://vm.tiktok.com/ZMabc/")),
            Some(Site::TikTok)
        );
        assert_eq!(site_of(&u("https://fb.watch/abc")), Some(Site::Facebook));
        assert_eq!(
            site_of(&u("https://notyoutube.com/watch?v=dQw4w9WgXcQ")),
            None
        );
        assert_eq!(site_of(&u("https://youtube.com.evil.io/x")), None);
        for l in [
            "https://youtu.be/dQw4w9WgXcQ?t=3",
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=x",
            "https://www.youtube.com/shorts/dQw4w9WgXcQ",
            "https://www.youtube.com/embed/dQw4w9WgXcQ",
        ] {
            assert_eq!(youtube_id(&u(l)).as_deref(), Some("dQw4w9WgXcQ"), "{l}");
        }
        assert_eq!(youtube_id(&u("https://www.youtube.com/@channel")), None);
        assert!(media_ok(
            Site::YouTube,
            "https://rr1---sn-x.googlevideo.com/videoplayback?a=1"
        ));
        assert!(!media_ok(Site::YouTube, "http://rr1.googlevideo.com/x"));
        assert!(!media_ok(Site::TikTok, "https://evil.io/tiktok.com"));
    }

    /// The menu's lookup serves the download, once, without asking the site again.
    #[tokio::test]
    async fn a_lookup_is_shared_and_used_once() {
        let video = SocialVideo {
            site: "YouTube".into(),
            title: "T".into(),
            formats: vec![SocialFormat {
                id: "yt-m18".into(),
                label: "360p".into(),
                size: None,
                video_url: "https://rr1.googlevideo.com/v".into(),
                audio_url: None,
                ext: "mp4".into(),
                convert: None,
                ..Default::default()
            }],
            referrer: None,
            cookies: None,
            live: false,
        };
        let page = "https://www.youtube.com/watch?v=cacheTest01";
        *lookup_slot(page).lock().await = Some((Instant::now(), video));
        // Every link to one video shares its lookup; another video does not.
        let short = "https://youtu.be/cacheTest01?t=3";
        assert_eq!(resolve_cached(short, &Route::Any).await.unwrap().title, "T");
        assert!(lookup_slot("https://youtu.be/cacheTest02").lock().await.is_none());
        let (_, format) = take_format(page, "yt-m18", &Route::Any).await.unwrap();
        assert_eq!(format.video_url, "https://rr1.googlevideo.com/v");
        assert!(lookup_slot(page).lock().await.is_none());
    }

    #[test]
    fn scraping_helpers() {
        let h = r#"x"browser_native_hd_url":"https:\/\/video.fbcdn.net\/v.mp4?a=1&2","y":1"#;
        assert_eq!(
            json_str_after(h, "browser_native_hd_url").as_deref(),
            Some("https://video.fbcdn.net/v.mp4?a=1&2")
        );
        assert_eq!(
            json_str_after(r#""k":"a\"b""#, "k").as_deref(),
            Some("a\"b")
        );
        assert_eq!(json_str_after(r#""k":"unterminated"#, "k"), None);
        let t = r#"<meta property="og:title" content="12K views · 3 reactions | Surah Al-Mulk &amp; more | Facebook" />"#;
        assert_eq!(og_title(t).as_deref(), Some("Surah Al-Mulk & more"));
        assert_eq!(html_unescape("a &#39;b&#x27; & c"), "a 'b' & c");
    }

    #[test]
    fn tiktok_ytdlp() {
        let j = serde_json::json!({"title": "T", "formats": [
            {"format_id": "audio", "protocol": "https", "url": "https://v16m.tiktokcdn.com/a", "vcodec": "none", "acodec": "mp3"},
            {"format_id": "bytevc1_720p", "protocol": "https", "url": "https://v16.tiktok.com/h265", "vcodec": "h265", "acodec": "aac", "height": 1280},
            {"format_id": "h264_540p-0", "protocol": "https", "url": "https://v16.tiktok.com/h264", "vcodec": "h264", "acodec": "aac", "height": 1024, "filesize": 9, "tbr": 323,
             "cookies": "ttwid=1%7Cx; Domain=.tiktok.com; Path=/; Expires=1; tt_chain_token=\"abc==\"; Domain=.tiktok.com",
             "http_headers": {"Referer": "https://www.tiktok.com/@u/video/1"}}
        ]});
        let v = tiktok_from_ytdlp(&j).unwrap();
        assert_eq!(v.formats[0].video_url, "https://v16.tiktok.com/h264");
        assert_eq!(
            v.cookies.as_deref(),
            Some("ttwid=1%7Cx; tt_chain_token=abc==")
        );
        assert_eq!(
            v.referrer.as_deref(),
            Some("https://www.tiktok.com/@u/video/1")
        );
    }

    #[test]
    fn only_known_conversions_run() {
        assert_eq!(convert_args("mp3-192").unwrap().0, "mp3");
        assert_eq!(convert_args("opus").unwrap().1, ["-c:a", "copy"]);
        for bad in ["", "mp3", "mp3-999", "mp3-192k", "wav"] {
            assert!(convert_args(bad).is_none(), "{bad}");
        }
    }

    /// Runs where FFmpeg is installed; elsewhere there is nothing to check.
    #[tokio::test]
    async fn converts_audio_with_ffmpeg() {
        let Some(tool) = find_tool("ffmpeg") else {
            return;
        };
        let dir = std::env::temp_dir().join(format!("fdownly-audio-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        // Named like the engine's merge file: no extension to guess the format from.
        let source = dir.join(".fdownly-merge-test");
        let make_source = || {
            let made = std::process::Command::new(&tool)
                .args(["-loglevel", "error", "-y", "-f", "lavfi", "-i", "sine=duration=2"])
                .args(["-c:a", "libopus", "-f", "webm"])
                .arg(&source)
                .status()
                .unwrap();
            assert!(made.success());
        };
        for (kind, magic) in [("mp3-320", &b"ID3"[..]), ("opus", &b"OggS"[..])] {
            make_source();
            let out = dir.join(kind);
            convert_audio(kind, &source, &out, std::future::pending())
                .await
                .unwrap();
            let bytes = std::fs::read(&out).unwrap();
            assert!(bytes.starts_with(magic), "{kind}");
            if kind == "mp3-320" {
                assert!((78_000..86_000).contains(&bytes.len()), "{} bytes", bytes.len());
            }
            assert!(!source.exists(), "the source is removed");
        }
        // Paused: nothing is published and the source stays for the next try.
        make_source();
        let out = dir.join("paused.mp3");
        let stop = std::future::ready(FDownlyError::Cancelled);
        assert!(convert_audio("mp3-128", &source, &out, stop).await.is_err());
        assert!(source.exists() && !out.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn youtube_choices() {
        let j = serde_json::json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"title": "T", "isLive": false, "lengthSeconds": "10"},
            "streamingData": {
                "formats": [{"itag": 18, "url": "https://a.googlevideo.com/18", "mimeType": "video/mp4; codecs=\"avc1.42001E, mp4a.40.2\"", "height": 360, "contentLength": "100"}],
                "adaptiveFormats": [
                    {"itag": 399, "url": "https://a.googlevideo.com/399", "mimeType": "video/mp4; codecs=\"av01.0.08M.08\"", "height": 1080, "contentLength": "30", "bitrate": 9},
                    {"itag": 137, "url": "https://a.googlevideo.com/137", "mimeType": "video/mp4; codecs=\"avc1.640028\"", "height": 1080, "contentLength": "80", "bitrate": 5},
                    {"itag": 401, "url": "https://a.googlevideo.com/401", "mimeType": "video/mp4; codecs=\"av01.0.12M.08\"", "height": 2160, "contentLength": "240", "bitrate": 20},
                    {"itag": 248, "url": "https://a.googlevideo.com/248", "mimeType": "video/webm; codecs=\"vp9\"", "height": 1080, "bitrate": 7},
                    {"itag": 140, "url": "https://a.googlevideo.com/140", "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "contentLength": "3", "bitrate": 128},
                    {"itag": 251, "url": "https://a.googlevideo.com/251", "mimeType": "audio/webm; codecs=\"opus\"", "contentLength": "4", "bitrate": 160},
                    {"itag": 139, "url": "https://a.googlevideo.com/139", "mimeType": "audio/mp4; codecs=\"mp4a.40.5\"", "bitrate": 48},
                    {"itag": 141, "url": "https://a.googlevideo.com/141", "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 999, "audioTrack": {"audioIsDefault": false}},
                    {"itag": 136, "signatureCipher": "s=x", "mimeType": "video/mp4; codecs=\"avc1\"", "height": 720}
                ]
            }
        });
        let v = youtube_formats(&j).unwrap();
        let ids: Vec<_> = v.formats.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(
            ids,
            ["yt-v401", "yt-v137", "yt-m18", "yt-mp3-320", "yt-mp3-192", "yt-mp3-128", "yt-a140", "yt-opus251"]
        );
        // MP3 comes from the best track, its size from the length.
        assert_eq!(v.formats[3].video_url, "https://a.googlevideo.com/251");
        assert_eq!(v.formats[3].size, Some(400_000));
        assert_eq!(v.formats[3].ext, "mp3");
        for f in &v.formats {
            assert_eq!(f.needs_ffmpeg(), id_needs_ffmpeg(&f.id), "{}", f.id);
            assert!(f.convert.as_deref().map_or(true, |c| convert_args(c).is_some()));
        }
        assert_eq!(
            v.formats[1].audio_url.as_deref(),
            Some("https://a.googlevideo.com/140")
        );
        assert_eq!(v.formats[1].size, Some(83));
        assert_eq!(v.formats[1].label, "1080p · H.264");
        // yt-dlp's -J maps onto the same picker.
        let y = serde_json::json!({"title": "Y", "duration": 9.6, "formats": [
            {"format_id": "137", "protocol": "https", "url": "https://a.googlevideo.com/137", "ext": "mp4", "vcodec": "avc1.640028", "acodec": "none", "height": 1080, "filesize": 80, "tbr": 277.0},
            {"format_id": "140", "protocol": "https", "url": "https://a.googlevideo.com/140", "ext": "m4a", "vcodec": "none", "acodec": "mp4a.40.2", "filesize": 3, "tbr": 129.0},
            {"format_id": "140-drc", "protocol": "https", "url": "https://a.googlevideo.com/drc", "ext": "m4a", "vcodec": "none", "acodec": "mp4a.40.2", "tbr": 999.0},
            {"format_id": "140-1", "protocol": "https", "url": "https://a.googlevideo.com/dub", "ext": "m4a", "vcodec": "none", "acodec": "mp4a.40.2", "tbr": 500.0, "format_note": "Español, medium"},
            {"format_id": "18", "protocol": "https", "url": "https://a.googlevideo.com/18", "ext": "mp4", "vcodec": "avc1.42001E", "acodec": "mp4a.40.2", "height": 360, "filesize_approx": 100},
            {"format_id": "96", "protocol": "m3u8_native", "url": "https://a.googlevideo.com/96", "ext": "mp4", "vcodec": "avc1", "acodec": "mp4a", "height": 1080}
        ]});
        let v = youtube_formats(&ytdlp_as_player(&y)).unwrap();
        let ids: Vec<_> = v.formats.iter().map(|f| f.id.as_str()).collect();
        // No Opus track: MP3 is made from the M4A one.
        assert_eq!(
            ids,
            ["yt-v137", "yt-m18", "yt-mp3-320", "yt-mp3-192", "yt-mp3-128", "yt-a140"]
        );
        assert_eq!(v.formats[2].video_url, "https://a.googlevideo.com/140");
        assert_eq!(v.formats[2].size, Some(400_000));
        assert_eq!(
            v.formats[0].audio_url.as_deref(),
            Some("https://a.googlevideo.com/140")
        );
        let bad = serde_json::json!({"playabilityStatus": {"status": "LOGIN_REQUIRED", "reason": "Sign in to confirm you’re not a bot"}});
        assert!(youtube_formats(&bad)
            .unwrap_err()
            .to_string()
            .contains("not a bot"));
    }
}
