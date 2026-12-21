//! What yt-dlp adds to the built-in lookups: more sites, subtitles and playlists.

use super::{err, host_on, site_of, Site, SocialFormat, SocialVideo, MP3_KBPS};
use crate::error::FDownlyError;
use crate::network::Route;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// The only other sites whose links are handed to yt-dlp, with the name shown.
/// The extension keeps the same list (`lib/social-links.ts`).
const SITES: &[(&str, &[&str])] = &[
    ("Vimeo", &["vimeo.com"]),
    ("Dailymotion", &["dailymotion.com", "dai.ly"]),
    ("X", &["x.com", "twitter.com"]),
    ("Instagram", &["instagram.com"]),
    ("Twitch", &["twitch.tv"]),
    ("SoundCloud", &["soundcloud.com"]),
    ("Streamable", &["streamable.com"]),
    ("Rumble", &["rumble.com"]),
    ("Bilibili", &["bilibili.com", "b23.tv"]),
    ("TED", &["ted.com"]),
];

pub(super) fn name_of(host: &str) -> Option<&'static str> {
    SITES.iter().find(|(_, hosts)| host_on(host, hosts)).map(|(name, _)| *name)
}

/// What yt-dlp is asked for. Vimeo's own pages want a sign-in from it, the
/// player that other sites embed does not.
pub(super) fn lookup_link(name: &str, page: &url::Url) -> (String, &'static [&'static str]) {
    if name == "Vimeo" {
        let parts: Vec<&str> = page.path_segments().into_iter().flatten().filter(|s| !s.is_empty()).collect();
        if let Some(i) = parts.iter().rposition(|p| p.bytes().all(|b| b.is_ascii_digit())) {
            // An unlisted video has a second part.
            let hash = parts.get(i + 1).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit())).map(|h| format!("?h={h}"));
            let link = format!("https://player.vimeo.com/video/{}{}", parts[i], hash.unwrap_or_default());
            return (link, &["--referer", "https://vimeo.com/"]);
        }
    }
    (page.to_string(), &[])
}

/// Media of these sites is on servers of all kinds of names. Never one inside
/// the user's own network, whatever a page says.
pub(super) fn public_https(link: &str) -> bool {
    let Ok(u) = url::Url::parse(link) else { return false };
    let named = matches!(u.host(), Some(url::Host::Domain(h)) if {
        let h = h.trim_end_matches('.');
        h.contains('.') && ![".local", ".localhost", ".internal", ".lan", ".home.arpa"].iter().any(|s| h.ends_with(s))
    });
    u.scheme() == "https" && u.username().is_empty() && u.password().is_none() && u.port().is_none() && named
}

fn text<'a>(f: &'a Value, key: &str) -> &'a str {
    f[key].as_str().unwrap_or_default()
}

fn size_of(f: &Value) -> Option<u64> {
    f["filesize"].as_u64().or_else(|| f["filesize_approx"].as_u64())
}

fn rate(f: &Value) -> u64 {
    f["tbr"].as_f64().or_else(|| f["abr"].as_f64()).unwrap_or(0.0) as u64
}

/// yt-dlp's cookie string is a Set-Cookie dump: keep name=value pairs.
pub(super) fn cookies_of(format: &Value) -> Option<String> {
    let attrs = ["domain", "path", "expires", "max-age", "secure", "httponly", "samesite"];
    let cookies = text(format, "cookies")
        .split(';')
        .filter_map(|p| p.trim().split_once('='))
        .filter(|(k, v)| !attrs.contains(&k.to_ascii_lowercase().as_str()) && !k.is_empty() && !v.is_empty())
        // Set-Cookie quotes some values ("QVqx…=="); the CDN 403s on the quoted form.
        .map(|(k, v)| format!("{}={}", k.trim(), v.trim().trim_matches('"')))
        .collect::<Vec<_>>()
        .join("; ");
    (!cookies.is_empty()).then_some(cookies)
}

fn format(id: String, label: String, url: &str, ext: &str) -> SocialFormat {
    SocialFormat { id, label, ext: ext.into(), video_url: url.into(), ..Default::default() }
}

pub(super) fn is_live(j: &Value) -> bool {
    j["is_live"] == Value::Bool(true) || text(j, "live_status") == "is_live"
}

/// The choices in what `yt-dlp -J` says about a page: per height one file with
/// sound, else a video and an audio track to join, else a stream; then audio.
pub(super) fn formats(site: &str, j: &Value) -> Result<SocialVideo, FDownlyError> {
    // A post with several videos: the first one.
    let j = match j["entries"].as_array() {
        Some(entries) => entries
            .iter()
            .find(|e| e["formats"].is_array())
            .ok_or_else(|| err("No downloadable video found (private, login-only or removed?)"))?,
        None => j,
    };
    if text(j, "live_status") == "is_upcoming" {
        return Err(err(format!("{site}: this live stream has not started yet")));
    }
    let live = is_live(j);
    let all: Vec<&Value> = j["formats"].as_array().into_iter().flatten().collect();
    let usable = || all.iter().copied().filter(|f| f["has_drm"] != Value::Bool(true) && f["url"].is_string());
    let has = |f: &Value, codec: &str| f[codec] != "none";
    // Of a live stream only its playlist grows with it.
    let file = |f: &Value| text(f, "protocol") == "https" && !live;
    let height = |f: &Value| f["height"].as_u64().filter(|h| *h > 0);
    // Dubs come with a lower preference than the original sound.
    let preference = |f: &Value| (f["language_preference"].as_i64().unwrap_or(-1), rate(f));

    let audio: Vec<&Value> = usable().filter(|f| file(f) && !has(f, "vcodec") && has(f, "acodec")).collect();
    let m4a = audio.iter().copied().filter(|f| text(f, "ext") == "m4a").max_by_key(|f| preference(f));

    // Said of every file, so this is not only its picture: there is no sound.
    let silent = usable().all(|f| !has(f, "acodec"));

    // One choice per height, the simplest kind to download.
    let mut videos: BTreeMap<u64, (u8, u64, SocialFormat)> = BTreeMap::new();
    let mut offer = |h: u64, kind: u8, rate: u64, f: SocialFormat| {
        let better = videos.get(&h).is_none_or(|(k, r, _)| (kind, std::cmp::Reverse(rate)) < (*k, std::cmp::Reverse(*r)));
        if better {
            videos.insert(h, (kind, rate, f));
        }
    };
    for f in usable().filter(|f| has(f, "vcodec")) {
        let h = height(f).unwrap_or(0);
        let label = if h > 0 { format!("{h}p") } else { "Original".into() };
        let url = text(f, "url");
        if file(f) && (silent || has(f, "acodec")) {
            let ext = Some(text(f, "ext")).filter(|e| !e.is_empty()).unwrap_or("mp4");
            offer(h, 0, rate(f), SocialFormat { size: size_of(f), ..format(format!("ot-d{h}"), label, url, ext) });
        } else if file(f) && text(f, "ext") == "mp4" {
            let Some(sound) = m4a else { continue };
            offer(h, 1, rate(f), SocialFormat {
                size: size_of(f).zip(size_of(sound)).map(|(a, b)| a + b),
                audio_url: Some(text(sound, "url").into()),
                ..format(format!("ot-j{h}"), label, url, "mp4")
            });
        } else if text(f, "protocol").starts_with("m3u8") {
            // Without sound of its own, the whole playlist, which has it as a
            // track. Dailymotion serves that one to its player only.
            let complete = f["acodec"].is_string() && has(f, "acodec") && crate::is_streaming_url(url);
            let master = Some(text(f, "manifest_url")).filter(|u| !u.is_empty() && !complete).unwrap_or(url);
            if crate::is_streaming_url(master) {
                offer(h, 2, rate(f), SocialFormat {
                    stream_height: Some(h),
                    ..format(format!("ot-h{h}"), label, master, "mp4")
                });
            }
        }
    }
    let mut out: Vec<SocialFormat> = videos.into_values().rev().map(|(_, _, f)| f).collect();

    // MP3 is made from the best sound there is, if need be out of a video.
    let best = audio.iter().copied().max_by_key(|f| preference(f));
    let seconds = j["duration"].as_f64().map(|s| s.ceil() as u64).filter(|s| *s > 0);
    let source = best.or_else(|| {
        usable()
            .filter(|f| file(f) && has(f, "vcodec") && f["acodec"].is_string() && has(f, "acodec"))
            .min_by_key(|f| (height(f), rate(f)))
    });
    if let Some(source) = source {
        if text(source, "ext") != "mp3" {
            for kbps in MP3_KBPS {
                out.push(SocialFormat {
                    size: seconds.map(|s| s * kbps * 125),
                    convert: Some(format!("mp3-{kbps}")),
                    ..format(format!("ot-mp3-{kbps}"), format!("Audio only · MP3 {kbps} kbps"), text(source, "url"), "mp3")
                });
            }
        }
    }
    for (ext, name) in [("mp3", "MP3"), ("m4a", "M4A")] {
        if let Some(a) = audio.iter().copied().filter(|f| text(f, "ext") == ext).max_by_key(|f| preference(f)) {
            out.push(SocialFormat {
                size: size_of(a),
                ..format(format!("ot-a-{ext}"), format!("Audio only · {name}"), text(a, "url"), ext)
            });
        }
    }
    // Sound that comes only as a stream.
    if out.iter().all(|f| f.stream_height.is_some()) {
        let track = usable()
            .filter(|f| !has(f, "vcodec") && f["acodec"].is_string() && has(f, "acodec"))
            .filter(|f| text(f, "ext") == "m4a" && crate::is_streaming_url(text(f, "url")))
            .max_by_key(|f| preference(f));
        if let Some(a) = track {
            out.push(SocialFormat {
                stream_height: Some(0),
                ..format("ot-ah-m4a".into(), "Audio only · M4A".into(), text(a, "url"), "m4a")
            });
        }
    }
    let first = all.iter().find(|f| f["http_headers"].is_object());
    let title = Some(text(j, "title")).filter(|t| !t.is_empty()).or(j["description"].as_str()).unwrap_or(site);
    Ok(SocialVideo {
        site: site.into(),
        title: title.chars().filter(|c| !c.is_control()).take(120).collect(),
        formats: out,
        referrer: first.and_then(|f| f["http_headers"]["Referer"].as_str()).map(Into::into),
        cookies: all.iter().find_map(|f| cookies_of(f)),
        live,
    })
}

/// Subtitles as formats of their own: those people wrote in every language, and
/// the automatic ones in the language spoken only (the rest are translations).
pub(super) fn subtitles(j: &Value) -> Vec<SocialFormat> {
    let pick = |id: String, lang: &str, tracks: &Value| {
        let tracks = tracks.as_array()?;
        let track = ["srt", "vtt"].iter().find_map(|ext| {
            tracks.iter().find(|t| {
                t["ext"] == *ext
                    && t["url"].as_str().is_some_and(|u| public_https(u) && !crate::is_streaming_url(u))
            })
        })?;
        let name = Some(text(track, "name")).filter(|n| !n.is_empty()).unwrap_or(lang);
        Some(format(id, name.into(), text(track, "url"), text(track, "ext")))
    };
    let safe = |lang: &str| !lang.is_empty() && lang.len() <= 40 && lang.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    let written = j["subtitles"].as_object();
    let mut out: Vec<SocialFormat> = written
        .into_iter()
        .flatten()
        .filter(|(lang, _)| safe(lang) && *lang != "live_chat")
        .filter_map(|(lang, tracks)| pick(format!("sub-{lang}"), lang, tracks))
        .collect();
    out.sort_by_key(|f| f.label.to_lowercase());
    let spoken = text(j, "language");
    if let Some(automatic) = j["automatic_captions"].as_object() {
        let original = automatic
            .iter()
            .find(|(lang, _)| lang.ends_with("-orig"))
            .or_else(|| automatic.iter().find(|(lang, _)| !spoken.is_empty() && *lang == spoken));
        if let Some((lang, tracks)) = original.filter(|(lang, _)| safe(lang)) {
            let lang = lang.trim_end_matches("-orig");
            out.extend(pick(format!("sub-auto-{lang}"), lang, tracks));
        }
    }
    out
}

/// A playlist as its page lists it. The videos are looked up as they start.
#[derive(Debug, Clone, Serialize)]
pub struct VideoPlaylist {
    pub site: String,
    pub title: String,
    pub entries: Vec<PlaylistEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaylistEntry {
    pub page: String,
    pub title: String,
    #[serde(default)]
    pub duration: Option<u64>,
}

/// The most videos read from one playlist.
const MOST_ENTRIES: &str = "500";

/// Whether a link stands for a list of videos, or a video within one.
pub fn is_playlist(url: &url::Url) -> bool {
    let path = url.path();
    let within = |parts: &[&str]| parts.iter().any(|p| path.contains(p));
    match site_of(url) {
        Some(Site::YouTube) => url.query_pairs().any(|(k, v)| k == "list" && !v.is_empty()),
        Some(Site::Other) => within(&["/showcase/", "/album/", "/playlist/", "/sets/", "/collections/"]),
        _ => false,
    }
}

/// What a pasted link leads to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkKind {
    Video,
    /// A list of videos, and perhaps one of them.
    Playlist,
}

/// A channel's page shows its live stream.
fn is_twitch_channel(parts: &[&str]) -> bool {
    const PAGES: [&str; 11] = [
        "directory", "downloads", "drops", "inventory", "jobs", "login", "p", "search", "settings", "store", "subscriptions",
    ];
    matches!(parts, [name] if name.len() >= 3 && !PAGES.contains(name))
}

/// Whether this is the page of a video or playlist, by its address: not any
/// page of the site.
pub fn link_kind(link: &str) -> Option<LinkKind> {
    let url = url::Url::parse(link.trim()).ok()?;
    let site = site_of(&url)?;
    if is_playlist(&url) {
        return Some(LinkKind::Playlist);
    }
    let host = url.host_str()?;
    let parts: Vec<&str> = url.path_segments()?.filter(|s| !s.is_empty()).collect();
    let on = |hosts: &[&str]| host_on(host, hosts);
    // A part followed by another one, as in /video/123.
    let after = |names: &[&str]| parts.iter().rev().skip(1).any(|p| names.contains(p));
    let number = |s: &&str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let video = match site {
        Site::YouTube => super::youtube_id(&url).is_some(),
        Site::Facebook => {
            on(&["fb.watch"]) && !parts.is_empty()
                || after(&["videos", "reel", "reels", "share"])
                || parts.first() == Some(&"watch") && url.query_pairs().any(|(k, _)| k == "v")
        }
        Site::TikTok => after(&["video"]) || (on(&["vm.tiktok.com", "vt.tiktok.com"]) && !parts.is_empty()),
        Site::Other => match name_of(host)? {
            "Vimeo" => parts.last().is_some_and(number) || parts.first().is_some_and(number),
            "Dailymotion" => after(&["video"]) || on(&["dai.ly"]) && !parts.is_empty(),
            "X" => after(&["status"]),
            "Instagram" => after(&["reel", "reels", "p", "tv"]),
            "Twitch" => after(&["videos", "clip"]) || is_twitch_channel(&parts) || on(&["clips.twitch.tv"]) && !parts.is_empty(),
            "SoundCloud" => parts.len() == 2 && !["discover", "you", "search", "charts"].contains(&parts[0]),
            "Streamable" => parts.len() == 1 && parts[0].len() >= 5,
            "Rumble" => parts.len() == 1 && parts[0].starts_with('v') && parts[0].ends_with(".html"),
            "Bilibili" => after(&["video"]) || on(&["b23.tv"]) && !parts.is_empty(),
            "TED" => after(&["talks"]),
            _ => false,
        },
    };
    video.then_some(LinkKind::Video)
}

pub async fn playlist(page: &str, route: &Route) -> Result<VideoPlaylist, FDownlyError> {
    let mut url = url::Url::parse(page).map_err(|_| FDownlyError::InvalidUrl(page.into()))?;
    if !is_playlist(&url) {
        return Err(FDownlyError::InvalidUrl(page.into()));
    }
    // A video opened from a playlist: the playlist. Mixes exist only next to
    // their video.
    if site_of(&url) == Some(Site::YouTube) {
        let list = url.query_pairs().find(|(k, _)| k == "list").map(|(_, v)| v.into_owned()).unwrap_or_default();
        if !list.starts_with("RD") {
            url = url::Url::parse_with_params("https://www.youtube.com/playlist", [("list", list)])
                .map_err(|_| FDownlyError::InvalidUrl(page.into()))?;
        }
    }
    let args = ["--flat-playlist", "--yes-playlist", "--playlist-end", MOST_ENTRIES];
    let j = super::run_ytdlp(&super::ytdlp()?, url.as_str(), &args, route).await?;
    read_playlist(&j)
}

fn read_playlist(j: &Value) -> Result<VideoPlaylist, FDownlyError> {
    let entries: Vec<PlaylistEntry> = j["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let page = e["webpage_url"].as_str().or(e["url"].as_str())?;
            site_of(&url::Url::parse(page).ok()?)?;
            let title = text(e, "title");
            // Still listed, nothing to download.
            if matches!(title, "[Private video]" | "[Deleted video]") {
                return None;
            }
            let from_link = || page.trim_end_matches('/').rsplit('/').next().unwrap_or(page);
            Some(PlaylistEntry {
                page: page.into(),
                title: if title.is_empty() { from_link() } else { title }.chars().take(200).collect(),
                duration: e["duration"].as_f64().map(|d| d as u64),
            })
        })
        .collect();
    if entries.is_empty() {
        return Err(err("No downloadable video found in this playlist"));
    }
    let site = site_of(&url::Url::parse(&entries[0].page).map_err(|_| err("bad link"))?);
    Ok(VideoPlaylist {
        site: match site {
            Some(Site::YouTube) => "YouTube".into(),
            _ => url::Url::parse(&entries[0].page).ok().and_then(|u| name_of(u.host_str()?)).unwrap_or_default().into(),
        },
        title: Some(text(j, "title")).filter(|t| !t.is_empty()).unwrap_or("Playlist").chars().take(120).collect(),
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ids(v: &SocialVideo) -> Vec<&str> {
        v.formats.iter().map(|f| f.id.as_str()).collect()
    }

    #[test]
    fn media_is_never_fetched_from_the_users_own_network() {
        assert!(public_https("https://vod.cdn.example.net/a.mp4?x=1"));
        for bad in [
            "http://cdn.example.net/a.mp4",
            "https://127.0.0.1/a.mp4",
            "https://192.168.0.1/a.mp4",
            "https://[::1]/a.mp4",
            "https://router/a.mp4",
            "https://nas.local/a.mp4",
            "https://nas.local./a.mp4",
            "https://cdn.example.net:8443/a.mp4",
            "https://u:p@cdn.example.net/a.mp4",
            "file:///etc/passwd",
        ] {
            assert!(!public_https(bad), "{bad}");
        }
    }

    #[test]
    fn one_choice_per_height_and_the_simplest_kind() {
        let j = json!({"title": "A\nB", "duration": 10.2, "formats": [
            {"protocol": "https", "url": "https://c.test/a", "ext": "m4a", "vcodec": "none", "acodec": "mp4a", "filesize": 3, "tbr": 128},
            {"protocol": "https", "url": "https://c.test/dub", "ext": "m4a", "vcodec": "none", "acodec": "mp4a", "tbr": 999, "language_preference": -10},
            {"protocol": "https", "url": "https://c.test/v1080", "ext": "mp4", "vcodec": "avc1", "acodec": "none", "height": 1080, "filesize": 80},
            {"protocol": "https", "url": "https://c.test/d720", "ext": "mp4", "vcodec": "avc1", "height": 720, "tbr": 900},
            {"protocol": "https", "url": "https://c.test/d720lo", "ext": "mp4", "vcodec": "avc1", "height": 720, "tbr": 300},
            {"protocol": "https", "url": "https://c.test/v720", "ext": "mp4", "vcodec": "avc1", "acodec": "none", "height": 720},
            {"protocol": "m3u8_native", "url": "https://c.test/2160/x.m3u8", "manifest_url": "https://c.test/master.m3u8?t=1", "ext": "mp4", "vcodec": "avc1", "acodec": "none", "height": 2160},
            {"protocol": "https", "url": "https://c.test/drm", "ext": "mp4", "vcodec": "avc1", "height": 480, "has_drm": true},
            {"protocol": "mhtml", "url": "https://c.test/storyboard", "ext": "mhtml", "vcodec": "none", "acodec": "none"}
        ]});
        let v = formats("Vimeo", &j).unwrap();
        assert_eq!(ids(&v), ["ot-h2160", "ot-j1080", "ot-d720", "ot-mp3-320", "ot-mp3-192", "ot-mp3-128", "ot-a-m4a"]);
        assert_eq!(v.title, "AB");
        assert_eq!((v.formats[0].video_url.as_str(), v.formats[0].stream_height), ("https://c.test/master.m3u8?t=1", Some(2160)));
        assert_eq!((v.formats[1].audio_url.as_deref(), v.formats[1].size), (Some("https://c.test/a"), Some(83)));
        assert_eq!(v.formats[2].video_url, "https://c.test/d720");
        assert_eq!(v.formats[6].video_url, "https://c.test/a", "the original sound, not a dub");
        for f in &v.formats {
            assert_eq!(f.needs_ffmpeg(), super::super::id_needs_ffmpeg(&f.id), "{}", f.id);
        }
    }

    #[test]
    fn audio_sites_posts_with_several_videos_and_live_streams() {
        let song = json!({"title": "Song", "formats": [
            {"protocol": "https", "url": "https://c.test/s.mp3", "ext": "mp3", "vcodec": "none", "acodec": "mp3"}
        ]});
        assert_eq!(ids(&formats("SoundCloud", &song).unwrap()), ["ot-a-mp3"]);
        let post = json!({"_type": "playlist", "entries": [{"title": "photo"}, {"title": "First", "formats": [
            {"protocol": "https", "url": "https://c.test/v.mp4", "ext": "mp4", "vcodec": "avc1", "acodec": "mp4a"}
        ]}]});
        let v = formats("X", &post).unwrap();
        assert_eq!((v.title.as_str(), v.formats[0].label.as_str()), ("First", "Original"));
        // MP3 out of the video, as there is no sound on its own.
        assert_eq!(v.formats[1].video_url, "https://c.test/v.mp4");
        let soon = json!({"live_status": "is_upcoming", "formats": []});
        assert!(formats("YouTube", &soon).unwrap_err().to_string().contains("not started yet"));
        let live = json!({"is_live": true, "formats": [
            {"protocol": "m3u8_native", "url": "https://c.test/720.m3u8", "height": 720, "vcodec": "avc1", "acodec": "mp4a"},
            {"protocol": "https", "url": "https://c.test/now.mp4", "ext": "mp4", "height": 720, "vcodec": "avc1", "acodec": "mp4a"}
        ]});
        let v = formats("Twitch", &live).unwrap();
        assert!(v.live);
        assert_eq!(ids(&v), ["ot-h720"], "only what grows with the stream");
    }

    #[test]
    fn silent_videos_and_sound_that_is_only_streamed() {
        let silent = json!({"formats": [
            {"protocol": "https", "url": "https://c.test/0", "ext": "mp4", "acodec": "none"},
            {"protocol": "https", "url": "https://c.test/1", "ext": "mp4", "vcodec": "avc1", "acodec": "none", "height": 640}
        ]});
        assert_eq!(ids(&formats("Instagram", &silent).unwrap()), ["ot-d640", "ot-d0"]);
        // Only its picture: never offered as if that were all.
        let picture = json!({"formats": [
            {"protocol": "https", "url": "https://c.test/1", "ext": "mp4", "vcodec": "avc1", "acodec": "none", "height": 640},
            {"protocol": "https", "url": "https://c.test/a", "ext": "webm", "vcodec": "none", "acodec": "opus"}
        ]});
        assert_eq!(ids(&formats("Instagram", &picture).unwrap()), ["ot-mp3-320", "ot-mp3-192", "ot-mp3-128"]);
        let song = json!({"formats": [
            {"protocol": "m3u8_native", "url": "https://c.test/96.m3u8?p=1", "ext": "m4a", "vcodec": "none", "acodec": "mp4a.40.2", "tbr": 96},
            {"protocol": "m3u8_native", "url": "https://c.test/160.m3u8?p=1", "ext": "m4a", "vcodec": "none", "acodec": "mp4a.40.2", "tbr": 160}
        ]});
        let v = formats("SoundCloud", &song).unwrap();
        assert_eq!(ids(&v), ["ot-ah-m4a"]);
        assert_eq!((v.formats[0].video_url.as_str(), v.formats[0].stream_height), ("https://c.test/160.m3u8?p=1", Some(0)));
        assert_eq!(v.pick("best").map(|f| f.id.as_str()), Some("ot-ah-m4a"));
        assert!(v.pick("m4a").is_some());
    }

    #[test]
    fn vimeo_is_asked_through_its_player() {
        let ask = |page: &str| lookup_link("Vimeo", &page.parse().unwrap()).0;
        assert_eq!(ask("https://vimeo.com/76979871"), "https://player.vimeo.com/video/76979871");
        assert_eq!(ask("https://vimeo.com/76979871/abc123?x=1"), "https://player.vimeo.com/video/76979871?h=abc123");
        assert_eq!(ask("https://vimeo.com/channels/a/76979871"), "https://player.vimeo.com/video/76979871");
        assert_eq!(lookup_link("TED", &"https://www.ted.com/talks/1".parse().unwrap()).0, "https://www.ted.com/talks/1");
    }

    #[test]
    fn subtitles_in_every_written_language_and_the_spoken_one() {
        let track = |ext: &str, name: &str| json!({"ext": ext, "url": format!("https://www.youtube.com/api/timedtext?fmt={ext}"), "name": name});
        let j = json!({
            "language": "en",
            "subtitles": {
                "fr": [track("json3", "French"), track("vtt", "French"), track("srt", "French")],
                "de": [track("vtt", "German")],
                "live_chat": [track("json", "x")],
                "../x": [track("vtt", "Bad")],
                "xx": [{"ext": "vtt", "url": "https://127.0.0.1/x.vtt"}]
            },
            "automatic_captions": {"en-orig": [track("vtt", "English (Original)")], "en": [track("vtt", "English")], "ja": [track("vtt", "Japanese")]}
        });
        let s: Vec<_> = subtitles(&j).into_iter().map(|f| (f.id, f.label, f.ext)).collect();
        let s: Vec<_> = s.iter().map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str())).collect();
        assert_eq!(s, [
            ("sub-fr", "French", "srt"),
            ("sub-de", "German", "vtt"),
            ("sub-auto-en", "English (Original)", "vtt"),
        ]);
        assert!(subtitles(&json!({})).is_empty());
    }

    #[test]
    fn only_the_pages_of_videos_count_as_videos() {
        for video in [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://youtu.be/dQw4w9WgXcQ",
            "https://www.facebook.com/watch/?v=123",
            "https://www.tiktok.com/@a/video/123",
            "https://vimeo.com/76979871",
            "https://vimeo.com/76979871/abc",
            "https://www.dailymotion.com/video/x8abc",
            "https://x.com/a/status/1/video/1",
            "https://www.instagram.com/reel/abc/",
            "https://www.twitch.tv/videos/1",
            "https://clips.twitch.tv/Abc",
            "https://www.twitch.tv/somebody",
            "https://soundcloud.com/artist/song",
            "https://rumble.com/v1abc-title.html",
            "https://www.ted.com/talks/a_b",
        ] {
            assert_eq!(link_kind(video), Some(LinkKind::Video), "{video}");
        }
        for other in [
            "https://www.youtube.com/@channel",
            "https://x.com/home",
            "https://www.twitch.tv/directory",
            "https://soundcloud.com/discover",
            "https://vimeo.com/",
            "https://example.com/video/1",
            "magnet:?xt=urn:btih:a",
        ] {
            assert_eq!(link_kind(other), None, "{other}");
        }
        assert_eq!(link_kind("https://youtu.be/dQw4w9WgXcQ?list=PL1"), Some(LinkKind::Playlist));
    }

    #[test]
    fn playlists_are_recognised_and_read() {
        let is = |s: &str| is_playlist(&url::Url::parse(s).unwrap());
        assert!(is("https://www.youtube.com/playlist?list=PL1"));
        assert!(is("https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PL1"));
        assert!(is("https://soundcloud.com/a/sets/b"));
        assert!(!is("https://www.youtube.com/watch?v=dQw4w9WgXcQ"));
        assert!(!is("https://example.com/playlist/1"));
        let j = json!({"title": "Course", "entries": [
            {"url": "https://www.youtube.com/watch?v=aaaaaaaaaaa", "title": "One", "duration": 61.0},
            {"url": "https://www.youtube.com/watch?v=bbbbbbbbbbb", "title": "[Private video]"},
            {"url": "https://evil.test/x", "title": "Elsewhere"},
            {"url": "https://www.youtube.com/watch?v=ccccccccccc", "title": null}
        ]});
        let p = read_playlist(&j).unwrap();
        assert_eq!((p.site.as_str(), p.title.as_str(), p.entries.len()), ("YouTube", "Course", 2));
        assert_eq!((p.entries[0].title.as_str(), p.entries[0].duration), ("One", Some(61)));
        assert!(read_playlist(&json!({"entries": []})).is_err());
    }
}
