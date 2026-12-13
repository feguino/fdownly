//! What a streaming (HLS) download was started with: the chosen quality and
//! the page it came from. Resume and retry need both, or they would continue
//! in another quality or be refused by the server.
//!
//! Kept in `downloads.stream`, which `upsert_download` never writes.

use super::DownloadDatabase;
use crate::error::FDownlyError;
use fdownly_types::MediaVariant;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamChoice {
    pub variant: MediaVariant,
    pub referrer: Option<String>,
}

impl StreamChoice {
    /// The chosen quality in a playlist fetched again. Its URL may carry a new
    /// token, so after an exact match the same path, then the same resolution
    /// and bandwidth count.
    pub fn find<'a>(&self, variants: &'a [MediaVariant]) -> Option<&'a MediaVariant> {
        let path = |url: &str| url.split(['?', '#']).next().unwrap_or("").to_string();
        let want = &self.variant;
        let same_quality = |v: &&MediaVariant| (v.width, v.height, v.bandwidth) == (want.width, want.height, want.bandwidth);
        variants
            .iter()
            .find(|v| v.url == want.url)
            .or_else(|| variants.iter().filter(same_quality).find(|v| path(&v.url) == path(&want.url)))
            .or_else(|| variants.iter().find(same_quality))
    }
}

pub(crate) async fn create_stream_column(pool: &SqlitePool) {
    sqlx::query("ALTER TABLE downloads ADD COLUMN stream TEXT").execute(pool).await.ok(); // already there
}

impl DownloadDatabase {
    pub async fn set_stream_choice(&self, id: Uuid, choice: &StreamChoice) -> Result<(), FDownlyError> {
        let json = serde_json::to_string(choice).map_err(|e| FDownlyError::Serialization(e.to_string()))?;
        sqlx::query("UPDATE downloads SET stream = ? WHERE id = ?")
            .bind(json)
            .bind(id.to_string())
            .execute(self.pool())
            .await?;
        Ok(())
    }

    /// `None` for downloads added by versions that did not save it.
    pub async fn load_stream_choice(&self, id: Uuid) -> Result<Option<StreamChoice>, FDownlyError> {
        let json: Option<Option<String>> = sqlx::query_scalar("SELECT stream FROM downloads WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(self.pool())
            .await?;
        Ok(json.flatten().and_then(|j| serde_json::from_str(&j).ok()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variant(url: &str, height: u32, bandwidth: u64) -> MediaVariant {
        MediaVariant {
            url: url.into(),
            label: format!("{height}p"),
            width: None,
            height: Some(height),
            bandwidth: Some(bandwidth),
            codecs: None,
            audio_only: false,
            estimated_size: None,
            audio_url: None,
        }
    }

    #[test]
    fn finds_the_same_quality_again() {
        let choice = StreamChoice { variant: variant("https://a.test/lo.m3u8?t=1", 360, 500), referrer: None };
        let url = |v: &[MediaVariant]| choice.find(v).map(|v| v.url.clone());

        // New token, and a twin with the same quality at another path first.
        let list = [variant("https://a.test/hi.m3u8?t=2", 1080, 5000), variant("https://a.test/alt.m3u8", 360, 500), variant("https://a.test/lo.m3u8?t=2", 360, 500)];
        assert_eq!(url(&list).as_deref(), Some("https://a.test/lo.m3u8?t=2"));
        // Moved to another server.
        let list = [variant("https://a.test/hi.m3u8", 1080, 5000), variant("https://b.test/x.m3u8", 360, 500)];
        assert_eq!(url(&list).as_deref(), Some("https://b.test/x.m3u8"));
        // Gone: never another quality.
        assert_eq!(url(&[variant("https://a.test/hi.m3u8", 1080, 5000)]), None);
    }
}
