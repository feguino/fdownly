//! Only the signature of a direct HTTPS link may change.
use crate::{FDownlyCore, FDownlyError};
use fdownly_types::{CoreEvent, DownloadStatus};
use sha2::{Digest, Sha256};
use url::Url;
use uuid::Uuid;

fn identity(url: &Url) -> Vec<(String, String)> {
    url.query_pairs()
        .filter(|(name, _)| {
            !matches!(
                name.to_ascii_lowercase().as_str(),
                "expires"
                    | "signature"
                    | "token"
                    | "sig"
                    | "se"
                    | "st"
                    | "policy"
                    | "key-pair-id"
                    | "x-amz-signature"
                    | "x-amz-date"
                    | "x-amz-expires"
                    | "x-amz-security-token"
                    | "x-amz-credential"
                    | "x-goog-signature"
                    | "x-goog-date"
                    | "x-goog-expires"
                    | "x-goog-credential"
            )
        })
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

fn direct(raw: &str) -> Option<Url> {
    let u = Url::parse(raw).ok()?;
    (u.scheme() == "https"
        && u.username().is_empty()
        && u.password().is_none()
        && u.query().is_some()
        && !crate::is_streaming_url(raw)
        && crate::share::ShareLink::parse(raw).is_none())
    .then_some(u)
}

fn matches(old: &Url, new: &Url) -> bool {
    old.origin() == new.origin()
        && old.path() == new.path()
        && old.query() != new.query()
        && identity(old) == identity(new)
}

impl FDownlyCore {
    pub async fn renewal_key(&self, id: Uuid) -> Result<String, FDownlyError> {
        let d = self.get_download(id).await?;
        let Some(u) = direct(&d.url).filter(|_| {
            d.status == DownloadStatus::Failed && d.torrent.is_none() && d.social_audio.is_none()
        }) else {
            return Err(FDownlyError::InvalidOperation(
                "Only failed direct HTTPS downloads can be renewed".into(),
            ));
        };
        Ok(format!(
            "{:x}",
            Sha256::digest(u[..url::Position::AfterPath].as_bytes())
        ))
    }

    pub async fn renew_link(&self, id: Uuid, raw: String) -> Result<(), FDownlyError> {
        let mut d = self.get_download(id).await?;
        if d.status != DownloadStatus::Failed
            || d.torrent.is_some()
            || d.social_audio.is_some()
            || !direct(&d.url)
                .zip(direct(&raw))
                .is_some_and(|(a, b)| matches(&a, &b))
        {
            return Err(FDownlyError::InvalidOperation(
                "The new link does not match this download".into(),
            ));
        }
        if d.downloaded > 0 && d.checksum.is_none() {
            let (etag, modified) = self.download_manager.db().load_validators(id).await?;
            if !etag.is_some_and(|e| !e.is_empty() && !e.starts_with("W/")) && modified.is_none() {
                return Err(FDownlyError::InvalidOperation(
                    "Cannot verify partial data. Restart this download instead.".into(),
                ));
            }
        }
        d.url = raw;
        d.final_url = None;
        d.retry_count = 0;
        d.error = None;
        self.download_manager.db().upsert_download(&d).await?;
        self.emit(CoreEvent::DownloadUpdated { download: d });
        self.resume_download(id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn renewal_keeps_file_identity() {
        let old = direct("https://files.test/a?id=1&sig=x").unwrap();
        assert!(matches(
            &old,
            &direct("https://files.test/a?id=1&sig=y").unwrap()
        ));
        for other in [
            "https://other.test/a?id=1&sig=y",
            "https://files.test/b?id=1&sig=y",
            "https://files.test/a?id=2&sig=y",
            "https://files.test/a?id=1&sig=x",
        ] {
            assert!(!matches(&old, &direct(other).unwrap()));
        }
        assert!(direct("http://files.test/a?sig=z").is_none());
    }
}
