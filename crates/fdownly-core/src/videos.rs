//! Videos from a page link: one now, or a playlist whose videos are looked up
//! as each one starts, because the links behind a page expire within hours.

use crate::engine::StreamChoice;
use crate::social::{self, PlaylistEntry, SocialFormat, SocialVideo};
use crate::{FDownlyCore, FDownlyError};
use fdownly_types::{CoreEvent, DetectedMedia, Download, DownloadStatus, MediaVariant, PackageOptions, VideoRequest};
use std::path::PathBuf;
use uuid::Uuid;

/// What a wish ends in, as far as it can be known before the lookup.
fn extension_of(quality: &str) -> &'static str {
    match quality {
        "m4a" => "m4a",
        q if q.starts_with("mp3-") => "mp3",
        _ => "mp4",
    }
}

/// The server no longer accepts the media link it gave.
fn link_refused(error: Option<&str>) -> bool {
    error.is_some_and(|e| ["403", "404", "410"].iter().any(|code| e.contains(code)))
}

impl FDownlyCore {
    /// What a video page offers.
    pub async fn look_up_video(&self, page: &str) -> Result<SocialVideo, FDownlyError> {
        // Not without the chosen adapter, nor past an unusable proxy.
        self.download_manager.client()?;
        social::resolve_cached(page, &self.download_manager.route()).await
    }

    pub async fn look_up_playlist(&self, page: &str) -> Result<social::VideoPlaylist, FDownlyError> {
        self.download_manager.client()?;
        social::playlist(page, &self.download_manager.route()).await
    }

    /// A video as one finished file, and its subtitles as others: `picks` are
    /// ids of the page's formats. The page is looked up again only when the
    /// menu's answer is gone. A video and an audio track are both downloaded,
    /// then joined with ffmpeg (`-c copy`), and the list keeps one entry; MP3
    /// and Opus are made from the audio track the same way.
    pub async fn add_video(
        &self,
        page: &str,
        picks: &[String],
        destination: PathBuf,
        queue_id: Uuid,
        start: bool,
    ) -> Result<Vec<Download>, FDownlyError> {
        self.download_manager.client()?;
        let first = picks.first().ok_or_else(|| FDownlyError::InvalidOperation("Choose a quality".into()))?;
        let (video, format) = social::take_format(page, first, &self.download_manager.route()).await?;
        let mut formats = vec![format];
        // Automatic subtitles come and go: one that is missing keeps nothing else back.
        formats.extend(picks[1..].iter().filter_map(|id| video.pick(id).cloned()));
        for format in &formats {
            check_ffmpeg(format)?;
        }
        let stem = crate::filename::sanitize_filename(&video.title).unwrap_or_else(|| "video".into());
        let mut added = Vec::new();
        for format in formats {
            let name = match format.id.strip_prefix("sub-") {
                Some(lang) => format!("{stem}.{}.{}", lang.trim_start_matches("auto-"), format.ext),
                None => format!("{stem}.{}", format.ext),
            };
            let mut d = Download::new(page.to_string(), destination.clone(), queue_id);
            d.filename = self.unique_filename(&destination, &name, None).await;
            d.status = DownloadStatus::Queued;
            d.social_request = Some(VideoRequest { page: page.to_string(), quality: format.id.clone() });
            let stream = self.use_format(&mut d, &video, &format).await?;
            self.save_video(&d, stream).await?;
            self.emit(CoreEvent::DownloadAdded { download: d.clone() });
            added.push(d);
        }
        if start {
            self.start_soon(added.iter().map(|d| d.id).collect());
        }
        Ok(added)
    }

    /// Queue the videos of a playlist, as a package named after it.
    pub async fn add_playlist(
        &self,
        title: &str,
        entries: &[PlaylistEntry],
        quality: &str,
        destination: PathBuf,
        queue_id: Uuid,
        start: bool,
    ) -> Result<Vec<Download>, FDownlyError> {
        if !social::is_quality(quality) {
            return Err(FDownlyError::InvalidOperation(format!("Unknown quality: {quality}")));
        }
        for entry in entries {
            let url = url::Url::parse(&entry.page).ok();
            if url.and_then(|u| social::site_of(&u)).is_none() {
                return Err(FDownlyError::InvalidUrl(entry.page.clone()));
            }
        }
        let mut added = Vec::new();
        for entry in entries {
            let stem = crate::filename::sanitize_filename(&entry.title).unwrap_or_else(|| "video".into());
            let mut d = Download::new(entry.page.clone(), destination.clone(), queue_id);
            d.filename = self.unique_filename(&destination, &format!("{stem}.{}", extension_of(quality)), None).await;
            d.status = DownloadStatus::Queued;
            d.social_request = Some(VideoRequest { page: entry.page.clone(), quality: quality.into() });
            self.download_manager.db().upsert_download(&d).await?;
            added.push(d);
        }
        if added.len() > 1 {
            // Its folder is the one chosen for the videos.
            let options = PackageOptions {
                name: Some(title.chars().take(80).collect()),
                parent_path: Some(Some(destination)),
                create_subfolder: Some(false),
                folder_name: None,
                default_queue_id: None,
            };
            if let Err(e) = self.create_package(options, added.iter().map(|d| d.id).collect()).await {
                tracing::warn!("The playlist's videos are not grouped: {e}");
            }
        }
        for d in &added {
            self.emit(CoreEvent::DownloadAdded { download: d.clone() });
        }
        if start {
            self.start_soon(added.iter().map(|d| d.id).collect());
        }
        Ok(added)
    }

    pub(crate) fn start_soon(&self, ids: Vec<Uuid>) {
        let core = self.clone();
        tokio::spawn(async move {
            for id in ids {
                // One after another: those without a free slot wait in this order.
                if let Err(e) = core.resume_download(id).await {
                    tracing::warn!("Failed to start download {id}: {e}");
                    // Nobody waits for this answer: show it on the download.
                    let _ = core.update_download_status(id, DownloadStatus::Failed, Some(e.to_string())).await;
                }
            }
        });
    }

    /// Whether this download still stands for a page, not for a media link.
    pub(crate) fn needs_lookup(download: &Download) -> bool {
        download.social_request.as_ref().is_some_and(|r| r.page == download.url)
    }

    /// Fill in the media links of a video that is about to start. A failure
    /// shows on the download, since nobody may be waiting for the answer.
    pub(crate) async fn look_up_before_start(&self, id: Uuid) -> Result<Download, FDownlyError> {
        let mut d = self.get_download(id).await?;
        let Some(request) = d.social_request.clone().filter(|_| Self::needs_lookup(&d)) else { return Ok(d) };
        let found = async {
            self.download_manager.client()?;
            let route = self.download_manager.route();
            let (video, format) = social::take_format(&request.page, &request.quality, &route).await?;
            check_ffmpeg(&format)?;
            let stream = self.use_format(&mut d, &video, &format).await?;
            let stem = std::path::Path::new(&d.filename).file_stem().map(|s| s.to_string_lossy().into_owned());
            if let Some(stem) = stem.filter(|_| !d.filename.ends_with(&format!(".{}", format.ext))) {
                d.filename = self.unique_filename(&d.destination, &format!("{stem}.{}", format.ext), Some(d.id)).await;
            }
            self.save_video(&d, stream).await
        };
        if let Err(e) = found.await {
            self.update_download_status(id, DownloadStatus::Failed, Some(e.to_string())).await?;
            return Err(e);
        }
        self.emit(CoreEvent::DownloadUpdated { download: d.clone() });
        Ok(d)
    }

    /// A failed video whose links were refused starts over from its page.
    pub(crate) fn forget_media_links(download: &mut Download) {
        let Some(request) = &download.social_request else { return };
        if !link_refused(download.error.as_deref()) {
            return;
        }
        download.url = request.page.clone();
        download.final_url = None;
        download.social_audio = None;
        download.segments.clear();
        download.downloaded = 0;
        download.size = None;
    }

    pub(crate) async fn save_video(&self, d: &Download, stream: Option<StreamChoice>) -> Result<(), FDownlyError> {
        let db = self.download_manager.db();
        db.upsert_download(d).await?;
        if let Some(choice) = stream {
            db.set_stream_choice(d.id, &choice).await?;
        }
        Ok(())
    }

    pub(crate) fn stream_of(d: &Download) -> DetectedMedia {
        DetectedMedia {
            id: d.id.to_string(),
            page_url: String::new(),
            page_title: None,
            master_url: d.url.clone(),
            protocol: crate::streaming_protocol(&d.url),
            variants: vec![],
            mime_type: None,
            filename: None,
            duration: None,
            thumbnail: None,
            cookies: d.cookies.clone(),
            referrer: d.referrer.clone(),
        }
    }

    /// Point the download at the chosen format. Returns the quality to take
    /// when that is a stream.
    pub(crate) async fn use_format(
        &self,
        d: &mut Download,
        video: &SocialVideo,
        format: &SocialFormat,
    ) -> Result<Option<StreamChoice>, FDownlyError> {
        d.url = format.video_url.clone();
        d.social_audio = format.audio_url.clone();
        d.audio_convert = format.convert.clone();
        d.referrer = video.referrer.clone();
        d.live = video.live && format.stream_height.is_some();
        // Subtitles are public files; what the video's server set is not for theirs.
        d.cookies = video.cookies.clone().filter(|_| !format.is_subtitle());
        let Some(height) = format.stream_height else { return Ok(None) };
        let media = Self::stream_of(d);
        let client = self.download_manager.client()?.for_site(&d.url);
        let variants = crate::media::MediaResolver::new(client).resolve(&media).await?;
        let variant = nearest(&variants, height)
            .ok_or_else(|| FDownlyError::InvalidOperation("No variants found in the stream".into()))?;
        Ok(Some(StreamChoice { variant: variant.clone(), referrer: d.referrer.clone() }))
    }
}

/// The best variant of a height, else of the nearest one.
fn nearest(variants: &[MediaVariant], height: u64) -> Option<&MediaVariant> {
    variants.iter().filter(|v| !v.audio_only || height == 0).min_by_key(|v| {
        let away = v.height.map_or(u64::MAX, |h| u64::from(h).abs_diff(height));
        (if height == 0 { 0 } else { away }, std::cmp::Reverse(v.bandwidth))
    })
}

fn check_ffmpeg(format: &SocialFormat) -> Result<(), FDownlyError> {
    if format.needs_ffmpeg() && social::find_tool("ffmpeg").is_none() {
        return Err(FDownlyError::Unknown("Install FFmpeg, or choose M4A or a single-file quality.".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_server::{pattern, ServerConfig, TestServer};
    use crate::secrets::MemoryStore;
    use std::sync::Arc;
    use std::time::Duration;

    async fn core() -> (PathBuf, FDownlyCore) {
        let dir = std::env::temp_dir().join(format!("fdownly-videos-{}", Uuid::new_v4()));
        let core = FDownlyCore::with_secret_store(dir.clone(), Arc::new(MemoryStore::new())).await.unwrap();
        (dir, core)
    }

    fn format(id: &str, label: &str, url: &str, ext: &str) -> SocialFormat {
        SocialFormat { id: id.into(), label: label.into(), video_url: url.into(), ext: ext.into(), ..Default::default() }
    }

    fn video(url: &str) -> SocialVideo {
        SocialVideo {
            site: "YouTube".into(),
            title: "A: title".into(),
            formats: vec![
                format("yt-m1080", "1080p · single file", url, "mp4"),
                format("yt-m360", "360p · single file", url, "mp4"),
                format("yt-a140", "Audio only · M4A", url, "m4a"),
                format("sub-fr", "French", url, "srt"),
            ],
            referrer: None,
            cookies: Some("a=b".into()),
            live: false,
        }
    }

    #[test]
    fn a_wish_fits_any_video() {
        let v = video("https://x.test/v");
        let pick = |q: &str| v.pick(q).map(|f| f.id.as_str());
        assert_eq!(pick("best"), Some("yt-m1080"));
        assert_eq!(pick("1080"), Some("yt-m1080"));
        assert_eq!(pick("720"), Some("yt-m360"));
        assert_eq!(pick("144"), Some("yt-m360"), "nothing lower: the lowest");
        assert_eq!(pick("m4a"), Some("yt-a140"));
        assert_eq!(pick("sub-fr"), Some("sub-fr"));
        assert_eq!(pick("sub-de"), None);
        assert_eq!(pick("yt-v137"), None);
        for good in ["best", "m4a", "1080", "mp3-320"] {
            assert!(social::is_quality(good));
        }
        for bad in ["", "mp3-999", "--exec", "yt-v1"] {
            assert!(!social::is_quality(bad));
        }
    }

    #[test]
    fn the_stream_nearest_to_the_height_is_taken() {
        let variant = |h: Option<u32>, bandwidth: u64, audio_only: bool| MediaVariant {
            url: String::new(),
            label: String::new(),
            width: None,
            height: h,
            bandwidth: Some(bandwidth),
            codecs: None,
            audio_only,
            estimated_size: None,
            audio_url: None,
        };
        let all = [variant(None, 1, true), variant(Some(1080), 5, false), variant(Some(720), 2, false), variant(Some(720), 3, false)];
        assert_eq!(nearest(&all, 720).unwrap().bandwidth, Some(3));
        assert_eq!(nearest(&all, 1440).unwrap().height, Some(1080));
        assert_eq!(nearest(&all, 0).unwrap().bandwidth, Some(5));
        assert!(nearest(&[], 720).is_none());
    }

    #[tokio::test]
    async fn a_video_and_its_subtitles_become_files_side_by_side() {
        let body = pattern(3000);
        let server = TestServer::start(ServerConfig::new(body.clone())).await;
        let (dir, core) = core().await;
        let page = "https://www.youtube.com/watch?v=videosTst01";
        social::remember(page, video(&server.url)).await;
        let picks = ["yt-m360".to_string(), "sub-fr".into(), "sub-gone".into()];
        let added = core.add_video(page, &picks, dir.join("out"), Uuid::nil(), true).await.unwrap();
        assert_eq!(added.len(), 2);
        assert!(added[0].cookies.is_some() && added[1].cookies.is_none());
        for d in &added {
            wait(&core, d.id, DownloadStatus::Completed).await;
            assert!(std::fs::read(dir.join("out").join(&d.filename)).unwrap() == body);
        }
        assert!(added[0].filename.ends_with(".mp4") && added[1].filename.ends_with(".fr.srt"), "{added:?}");
        // The statistics name the site, not the server with the file.
        let sites = core.get_statistics(None).await.unwrap().sites;
        assert_eq!(sites.iter().map(|s| s.site.as_str()).collect::<Vec<_>>(), ["youtube.com"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    async fn wait(core: &FDownlyCore, id: Uuid, wanted: DownloadStatus) {
        for _ in 0..1000 {
            if core.get_download(id).await.unwrap().status == wanted {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("{:?}, not {wanted:?}", core.get_download(id).await.unwrap());
    }

    #[tokio::test]
    async fn playlist_videos_are_looked_up_when_they_start_and_again_when_refused() {
        let body = pattern(3000);
        let server = TestServer::start(ServerConfig::new(body.clone())).await;
        let (dir, core) = core().await;
        let entry = |n: u32| PlaylistEntry {
            page: format!("https://www.youtube.com/watch?v=playlstTst{n}"),
            title: format!("Part {n}/2"),
            duration: None,
        };
        let entries = [entry(1), entry(2)];
        let bad = PlaylistEntry { page: "https://evil.test/x".into(), ..entry(3) };
        assert!(core.add_playlist("L", &[bad], "best", dir.join("out"), Uuid::nil(), false).await.is_err());
        assert!(core.add_playlist("L", &entries, "--exec", dir.join("out"), Uuid::nil(), false).await.is_err());

        let added = core.add_playlist("L", &entries, "m4a", dir.join("out"), Uuid::nil(), false).await.unwrap();
        assert!(added.iter().all(|d| d.filename.ends_with(".m4a") && FDownlyCore::needs_lookup(d)));
        let packages = core.get_packages().await.unwrap();
        assert_eq!((packages[0].name.as_str(), packages[0].member_ids.len()), ("L", 2));

        let page = &entries[0].page;
        social::remember(page, video(&server.url)).await;
        core.resume_download(added[0].id).await.unwrap();
        wait(&core, added[0].id, DownloadStatus::Completed).await;
        let d = core.get_download(added[0].id).await.unwrap();
        assert!(std::fs::read(dir.join("out").join(&d.filename)).unwrap() == body);
        assert_eq!(d.url, server.url);

        // Hours later: the server refuses the link it gave.
        let id = added[1].id;
        let mut d = core.get_download(id).await.unwrap();
        d.url = format!("{}/expired", server.url);
        d.status = DownloadStatus::Failed;
        d.error = Some("Server error: 403 - Forbidden".into());
        core.download_manager.db().upsert_download(&d).await.unwrap();
        social::remember(&entries[1].page, video(&server.url)).await;
        core.retry_download(id).await.unwrap();
        wait(&core, id, DownloadStatus::Completed).await;
        assert_eq!(core.get_download(id).await.unwrap().url, server.url);
        let _ = std::fs::remove_dir_all(dir);
    }
}
