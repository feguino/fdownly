//! Pixeldrain file links (`https://pixeldrain.com/u/<id>`), by its public API.

use super::SharedFile;
use crate::error::FDownlyError;

pub(super) const NAME: &str = "Pixeldrain";
const SITE: &str = "https://pixeldrain.com";

fn error(message: &str) -> FDownlyError {
    FDownlyError::Share(NAME, message.into())
}

pub struct PixeldrainLink {
    id: String,
}

impl PixeldrainLink {
    pub(super) fn parse(url: &url::Url) -> Option<Result<Self, FDownlyError>> {
        let mut path = url.path_segments()?;
        match (path.next()?, path.next()?) {
            ("u", id) if !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric()) => Some(Ok(Self { id: id.into() })),
            ("l", _) => Some(Err(error("album links are not supported yet. Open the album in a browser and copy the links of its files"))),
            _ => None,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub async fn fetch(&self, client: &reqwest::Client, base: Option<&str>) -> Result<SharedFile, FDownlyError> {
        let url = format!("{}/api/file/{}", base.unwrap_or(SITE), self.id);
        let response = client.get(format!("{url}/info")).timeout(super::TIMEOUT).send().await?;
        let info: serde_json::Value = response.json().await.unwrap_or_default();
        if info["value"] == "not_found" {
            return Err(error("the file does not exist, or was removed"));
        }
        let availability = info["availability"].as_str().unwrap_or("");
        if !availability.is_empty() || info["can_download"] == false {
            return Err(error(if availability.contains("captcha") {
                "it wants to check that a person downloads this file. Download it in a browser"
            } else {
                "the file cannot be downloaded now. Open the link in a browser to see why"
            }));
        }
        let Some(size) = info["size"].as_u64() else {
            return Err(error("it did not offer the file. Open the link in a browser to see why"));
        };
        let text = |name: &str| info[name].as_str().filter(|v| !v.is_empty()).map(str::to_string);
        Ok(SharedFile {
            name: text("name").as_deref().and_then(crate::filename::sanitize_filename),
            size: Some(size),
            content_type: text("mime_type"),
            sha256: text("hash_sha256").filter(|h| h.len() == 64),
            url,
            resumable: true,
        })
    }
}
