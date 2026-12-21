//! Managing a download's mirrors (issue #23, docs/multi-mirror.md).
//!
//! Changes are stored at once and used when the download next starts; a
//! running download keeps the sources it started with.

use crate::error::FDownlyError;
use crate::{probe_mirror, same_origin, FDownlyCore};
use fdownly_types::{CoreEvent, DownloadMirror, MirrorSet, MirrorStrategy, MirrorValidation};
use serde::Deserialize;
use uuid::Uuid;

/// Fields to change on a mirror; `None` keeps the current value.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct MirrorPatch {
    pub url: Option<String>,
    pub enabled: Option<bool>,
    pub priority: Option<i32>,
    /// `Some(None)` = back to the download's segment count.
    #[serde(default, deserialize_with = "double_option")]
    pub max_connections: Option<Option<u32>>,
}

fn double_option<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<u32>>, D::Error> {
    Option::<u32>::deserialize(d).map(Some)
}

/// A mirror URL must be http(s) and serve the file itself, which a link to
/// a file-sharing site does not; returns it trimmed.
pub fn normalize_mirror_url(text: &str) -> Result<String, FDownlyError> {
    let text = text.trim();
    if crate::share::ShareLink::parse(text).is_some() {
        return Err(FDownlyError::InvalidOperation("links to file-sharing sites cannot be used as mirrors".into()));
    }
    match url::Url::parse(text) {
        Ok(u) if matches!(u.scheme(), "http" | "https") && u.host_str().is_some() => Ok(text.to_string()),
        _ => Err(FDownlyError::InvalidUrl(text.to_string())),
    }
}

impl FDownlyCore {
    pub async fn get_mirrors(&self, download_id: Uuid) -> Result<MirrorSet, FDownlyError> {
        self.download_manager.db().load_mirror_set(download_id).await
    }

    async fn mirrors_changed(&self, download_id: Uuid) -> Result<MirrorSet, FDownlyError> {
        let set = self.get_mirrors(download_id).await?;
        self.emit(CoreEvent::MirrorsChanged { download_id, set: set.clone() });
        Ok(set)
    }

    /// Add mirror URLs (blank lines, duplicates and the primary URL are
    /// skipped) and test them in the background.
    pub async fn add_mirrors(&self, download_id: Uuid, urls: Vec<String>) -> Result<MirrorSet, FDownlyError> {
        let download = self.get_download(download_id).await?;
        let db = self.download_manager.db();
        let existing = db.load_mirror_set(download_id).await?;
        let mut known: Vec<String> = existing.mirrors.iter().map(|m| m.url.clone()).collect();
        known.push(download.url.clone());
        known.extend(download.final_url.clone());
        let mut priority = existing.mirrors.iter().map(|m| m.priority).max().map_or(0, |p| p + 1);
        let mut added = 0;
        for text in urls.iter().map(|u| u.trim()).filter(|u| !u.is_empty()) {
            let url = normalize_mirror_url(text)?;
            if known.contains(&url) {
                continue;
            }
            known.push(url.clone());
            db.save_mirror(&DownloadMirror {
                id: Uuid::new_v4(),
                download_id,
                url,
                enabled: true,
                priority,
                max_connections: None,
                validation: MirrorValidation::Pending,
                size: None,
                last_error: None,
                checked_at: None,
                created_at: chrono::Utc::now(),
            })
            .await?;
            priority += 1;
            added += 1;
        }
        let set = self.mirrors_changed(download_id).await?;
        if added > 0 {
            let core = self.clone();
            tokio::spawn(async move {
                let _ = core.test_mirrors(download_id, None).await;
            });
        }
        Ok(set)
    }

    pub async fn update_mirror(&self, mirror_id: Uuid, patch: MirrorPatch) -> Result<MirrorSet, FDownlyError> {
        let db = self.download_manager.db();
        let mut m = db.load_mirror(mirror_id).await?.ok_or(FDownlyError::NotFound(mirror_id))?;
        let mut retest = false;
        if let Some(url) = patch.url {
            let url = normalize_mirror_url(&url)?;
            if url != m.url {
                m.url = url;
                m.validation = MirrorValidation::Pending;
                m.size = None;
                m.last_error = None;
                m.checked_at = None;
                retest = true;
            }
        }
        if let Some(enabled) = patch.enabled {
            m.enabled = enabled;
        }
        if let Some(priority) = patch.priority {
            m.priority = priority;
        }
        if let Some(max) = patch.max_connections {
            m.max_connections = max.filter(|&n| n > 0);
        }
        db.save_mirror(&m).await?;
        let set = self.mirrors_changed(m.download_id).await?;
        if retest {
            let core = self.clone();
            tokio::spawn(async move {
                let _ = core.test_mirrors(m.download_id, Some(mirror_id)).await;
            });
        }
        Ok(set)
    }

    pub async fn remove_mirror(&self, mirror_id: Uuid) -> Result<MirrorSet, FDownlyError> {
        let db = self.download_manager.db();
        let m = db.load_mirror(mirror_id).await?.ok_or(FDownlyError::NotFound(mirror_id))?;
        db.delete_mirror(mirror_id).await?;
        self.mirrors_changed(m.download_id).await
    }

    pub async fn set_mirror_strategy(&self, download_id: Uuid, strategy: MirrorStrategy) -> Result<MirrorSet, FDownlyError> {
        self.download_manager.db().set_mirror_strategy(download_id, strategy).await?;
        self.mirrors_changed(download_id).await
    }

    /// Test one mirror, or all of them, against the download's size.
    /// Cookies are sent only to a mirror on the primary URL's origin.
    pub async fn test_mirrors(&self, download_id: Uuid, mirror_id: Option<Uuid>) -> Result<MirrorSet, FDownlyError> {
        let download = self.get_download(download_id).await?;
        let db = self.download_manager.db();
        let set = db.load_mirror_set(download_id).await?;
        let targets: Vec<DownloadMirror> =
            set.mirrors.into_iter().filter(|m| mirror_id.is_none_or(|id| id == m.id)).collect();
        let client = self.download_manager.client()?.for_site(&download.url);
        let probes = targets.iter().map(|m| {
            let cookies = download.cookies.clone().filter(|_| same_origin(&download.url, &m.url));
            let client = client.clone();
            async move { probe_mirror(&client, &m.url, download.size, cookies.as_deref(), None).await }
        });
        for (m, p) in targets.iter().zip(futures::future::join_all(probes).await) {
            db.set_mirror_validation(m.id, p.validation, p.size, p.error.as_deref()).await?;
        }
        self.mirrors_changed(download_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fdownly_types::{Download, DownloadStatus};

    #[test]
    fn mirror_urls_must_be_http() {
        assert!(normalize_mirror_url(" https://a.example/f ").is_ok());
        assert!(normalize_mirror_url("https://mega.nz/file/AbCdEfGh#key").is_err());
        for bad in ["ftp://a/f", "file:///etc/passwd", "javascript:alert(1)", "nope", "http://"] {
            assert!(normalize_mirror_url(bad).is_err(), "{bad}");
        }
    }

    #[tokio::test]
    async fn add_update_remove() {
        let dir = std::env::temp_dir().join(format!("fdownly-mirror-api-{}", Uuid::new_v4()));
        let core = FDownlyCore::new(dir.join("data")).await.unwrap();
        let mut d = Download::new("https://a.example/f.iso".into(), dir.clone(), Uuid::new_v4());
        d.status = DownloadStatus::Paused;
        core.download_manager.db().upsert_download(&d).await.unwrap();

        let set = core
            .add_mirrors(d.id, vec!["https://b.example/f.iso".into(), "".into(), "https://a.example/f.iso".into(), "https://b.example/f.iso".into()])
            .await
            .unwrap();
        assert_eq!(set.mirrors.len(), 1, "blank, primary and duplicate skipped");
        assert!(core.add_mirrors(d.id, vec!["ftp://x/y".into()]).await.is_err());

        let id = set.mirrors[0].id;
        let patch = MirrorPatch { enabled: Some(false), max_connections: Some(Some(2)), ..Default::default() };
        let set = core.update_mirror(id, patch).await.unwrap();
        assert!(!set.mirrors[0].enabled);
        assert_eq!(set.mirrors[0].max_connections, Some(2));

        let set = core.set_mirror_strategy(d.id, MirrorStrategy::Failover).await.unwrap();
        assert_eq!(set.strategy, MirrorStrategy::Failover);
        assert!(core.remove_mirror(id).await.unwrap().mirrors.is_empty());
        drop(core);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
