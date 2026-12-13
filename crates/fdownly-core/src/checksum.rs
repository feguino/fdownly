//! Checksum verification for finished downloads.
//!
//! The user may give an expected SHA-256, SHA-1 or MD5 when adding a download
//! or later in the Download tab. When the download completes (or when a hash
//! is added to a completed download) the file is hashed and the result stored
//! with the download: Verified, Mismatch or Error. Auto-extract skips files
//! whose hash did not match.

use crate::error::FDownlyError;
use crate::FDownlyCore;
use fdownly_types::{Checksum, ChecksumAlgorithm, ChecksumStatus, CoreEvent, Download, DownloadStatus};
use sha2::Digest;
use std::io::Read;
use std::path::Path;
use tracing::{info, warn};
use uuid::Uuid;

/// Hash a file as lowercase hex. Blocking: call from `spawn_blocking`.
pub fn hash_file(path: &Path, algorithm: ChecksumAlgorithm) -> std::io::Result<String> {
    fn run<D: Digest>(mut file: std::fs::File) -> std::io::Result<String> {
        let mut hasher = D::new();
        let mut buf = vec![0u8; 1024 * 1024];
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }
    let file = std::fs::File::open(path)?;
    match algorithm {
        ChecksumAlgorithm::Sha256 => run::<sha2::Sha256>(file),
        ChecksumAlgorithm::Sha1 => run::<sha1::Sha1>(file),
        ChecksumAlgorithm::Md5 => run::<md5::Md5>(file),
    }
}

impl FDownlyCore {
    /// Set (or with `None`, clear) the expected hash of a download. A
    /// completed download is checked right away, in the background.
    pub async fn set_download_checksum(&self, id: Uuid, text: Option<String>) -> Result<Download, FDownlyError> {
        let checksum = match text.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => Some(Checksum::parse(t, None).map_err(FDownlyError::InvalidOperation)?),
            None => None,
        };
        let db = self.download_manager.db();
        db.set_checksum(id, checksum.as_ref()).await?;
        let download = self.get_download(id).await?;
        self.emit(CoreEvent::DownloadUpdated { download: download.clone() });
        if checksum.is_some() && download.status == DownloadStatus::Completed {
            let core = self.clone();
            tokio::spawn(async move {
                let _ = core.verify_download_checksum(id).await;
            });
        }
        Ok(download)
    }

    /// Hash a completed download and record the result. `None` when the
    /// download has no expected hash ("Not checked").
    pub async fn verify_download_checksum(&self, id: Uuid) -> Result<Option<ChecksumStatus>, FDownlyError> {
        let download = self.get_download(id).await?;
        let Some(mut checksum) = download.checksum.clone() else {
            return Ok(None);
        };
        if download.status != DownloadStatus::Completed {
            return Ok(Some(checksum.status));
        }
        let db = self.download_manager.db();
        checksum.status = ChecksumStatus::Verifying;
        db.set_checksum(id, Some(&checksum)).await?;
        self.emit_checksum(id).await;

        let path = download.destination.join(&download.filename);
        let algorithm = checksum.algorithm;
        let result = tokio::task::spawn_blocking(move || hash_file(&path, algorithm))
            .await
            .unwrap_or_else(|e| Err(std::io::Error::other(e.to_string())));
        match result {
            Ok(actual) => {
                checksum.status = if actual == checksum.expected {
                    ChecksumStatus::Verified
                } else {
                    ChecksumStatus::Mismatch
                };
                checksum.actual = Some(actual);
                checksum.error = None;
            }
            Err(e) => {
                checksum.status = ChecksumStatus::Error;
                checksum.error = Some(e.to_string());
            }
        }
        checksum.checked_at = Some(chrono::Utc::now());
        match checksum.status {
            ChecksumStatus::Verified => info!("Checksum verified for {}", download.filename),
            status => warn!("Checksum {:?} for {}", status, download.filename),
        }
        // The hash may have been changed or removed while hashing.
        let current = self.get_download(id).await?.checksum;
        if current.as_ref().map(|c| (&c.expected, c.algorithm)) != Some((&checksum.expected, checksum.algorithm)) {
            return Ok(current.map(|c| c.status));
        }
        db.set_checksum(id, Some(&checksum)).await?;
        self.emit_checksum(id).await;
        Ok(Some(checksum.status))
    }

    async fn emit_checksum(&self, id: Uuid) {
        if let Ok(download) = self.get_download(id).await {
            self.emit(CoreEvent::DownloadUpdated { download });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_match_known_values() {
        let dir = std::env::temp_dir().join(format!("fdownly-hash-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("abc.txt");
        std::fs::write(&path, b"abc").unwrap();
        assert_eq!(
            hash_file(&path, ChecksumAlgorithm::Sha256).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(hash_file(&path, ChecksumAlgorithm::Sha1).unwrap(), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(hash_file(&path, ChecksumAlgorithm::Md5).unwrap(), "900150983cd24fb0d6963f7d28e17f72");
        assert!(hash_file(&dir.join("missing"), ChecksumAlgorithm::Md5).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn completed_download_is_verified_or_flagged() {
        let dir = std::env::temp_dir().join(format!("fdownly-checksum-{}", Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("out")).unwrap();
        std::fs::write(dir.join("out").join("abc.txt"), b"abc").unwrap();
        let core = FDownlyCore::new(dir.join("data")).await.unwrap();
        let mut d = Download::new("https://example.com/abc.txt".into(), dir.join("out"), Uuid::new_v4());
        d.filename = "abc.txt".into();
        d.status = DownloadStatus::Completed;
        core.download_manager.db().upsert_download(&d).await.unwrap();

        assert_eq!(core.verify_download_checksum(d.id).await.unwrap(), None, "no hash: not checked");

        let good = "sha256:BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD";
        core.download_manager.db().set_checksum(d.id, Some(&Checksum::parse(good, None).unwrap())).await.unwrap();
        assert_eq!(core.verify_download_checksum(d.id).await.unwrap(), Some(ChecksumStatus::Verified));

        let bad = "900150983cd24fb0d6963f7d28e17f73";
        core.download_manager.db().set_checksum(d.id, Some(&Checksum::parse(bad, None).unwrap())).await.unwrap();
        assert_eq!(core.verify_download_checksum(d.id).await.unwrap(), Some(ChecksumStatus::Mismatch));
        let saved = core.get_download(d.id).await.unwrap().checksum.unwrap();
        assert_eq!(saved.actual.as_deref(), Some("900150983cd24fb0d6963f7d28e17f72"));

        // An upsert by the engine (stale copy without a checksum) keeps it.
        core.download_manager.db().upsert_download(&d).await.unwrap();
        assert!(core.get_download(d.id).await.unwrap().checksum.is_some());

        assert!(core.set_download_checksum(d.id, Some("nope".into())).await.is_err());
        let cleared = core.set_download_checksum(d.id, None).await.unwrap();
        assert!(cleared.checksum.is_none());
        drop(core);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
