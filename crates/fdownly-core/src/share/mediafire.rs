//! MediaFire file links (`https://www.mediafire.com/file/<key>/<name>/file`).
//!
//! The public API gives the name, size and SHA-256. The address of the file is
//! only on the web page, in its download button.

use super::SharedFile;
use crate::error::FDownlyError;

pub(super) const NAME: &str = "MediaFire";
pub(super) const SITE: &str = "https://www.mediafire.com";

fn error(message: impl Into<String>) -> FDownlyError {
    FDownlyError::Share(NAME, message.into())
}

/// A link to one file.
pub struct MediafireLink {
    key: String,
}

impl MediafireLink {
    /// `url` is on mediafire.com. `None` when it is another kind of page.
    pub(super) fn parse(url: &url::Url) -> Option<Result<Self, FDownlyError>> {
        let mut path = url.path_segments()?.filter(|s| !s.is_empty());
        let key = match (path.next(), path.next()) {
            (Some("folder"), _) => {
                return Some(Err(error(
                    "folder links are not supported yet. Open the folder in a browser and copy the links of its files",
                )))
            }
            (Some("file" | "file_premium" | "download" | "view"), Some(key)) => key,
            // An old form: `/?key`.
            (None, _) => url.query()?,
            _ => return None,
        };
        let valid = (11..=20).contains(&key.len()) && key.bytes().all(|b| b.is_ascii_alphanumeric());
        valid.then(|| Ok(Self { key: key.to_string() }))
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    pub async fn fetch(&self, client: &reqwest::Client, site: &str) -> Result<SharedFile, FDownlyError> {
        let api = format!("{site}/api/1.5/file/get_info.php?quick_key={}&response_format=json", self.key);
        // It answers an unknown file with an error status and JSON.
        let answer: serde_json::Value = client.get(api).timeout(super::TIMEOUT).send().await?.json().await.unwrap_or_default();
        let answer = &answer["response"];
        if answer["error"].as_i64() == Some(110) {
            return Err(error("the file does not exist, or its link was removed"));
        }
        let info = &answer["file_info"];
        if info["password_protected"] == "yes" {
            return Err(error("the file is protected by a password. Download it in a browser"));
        }
        let text = |name: &str| info[name].as_str().filter(|v| !v.is_empty()).map(str::to_string);

        let response = client.get(format!("{site}/file/{}", self.key)).timeout(super::TIMEOUT).send().await?;
        let status = response.status();
        let page = if status.is_success() { response.text().await? } else { String::new() };
        let url = download_address(&page).ok_or_else(|| {
            error(match status.as_u16() {
                404 | 410 => "the file does not exist, or its link was removed",
                _ => "its page did not offer the file. Open the link in a browser to see why",
            })
        })?;
        Ok(SharedFile {
            name: text("filename").as_deref().and_then(crate::filename::sanitize_filename),
            size: text("size").and_then(|v| v.parse().ok()),
            content_type: text("mimetype"),
            sha256: text("hash").filter(|h| h.len() == 64),
            url,
            resumable: true,
        })
    }
}

/// The `href` of the page's download button.
fn download_address(page: &str) -> Option<String> {
    let id = page.find(r#"id="downloadButton""#)?;
    let start = page[..id].rfind("<a ")?;
    let tag = &page[start..start + page[start..].find('>')?];
    let href = tag.split_once(r#" href=""#)?.1.split('"').next()?.replace("&amp;", "&");
    let href = if href.starts_with("//") { format!("https:{href}") } else { href };
    href.starts_with("http").then_some(href)
}

#[cfg(test)]
mod tests {
    use super::super::ShareLink;
    use super::download_address;

    #[test]
    fn links() {
        for url in [
            "https://www.mediafire.com/file/abcdefghijk1234/a.zip/file",
            "http://mediafire.com/file/abcdefghijk1234",
            "https://www.mediafire.com/file_premium/abcdefghijk1234/a.zip/file",
            "https://www.mediafire.com/download/abcdefghijk1234/a.zip",
            "https://www.mediafire.com/?abcdefghijk1234",
        ] {
            match ShareLink::parse(url) {
                Some(Ok(ShareLink::Mediafire(link))) => assert_eq!(link.key, "abcdefghijk1234", "{url}"),
                _ => panic!("{url}"),
            }
        }
        for url in [
            "https://download1.mediafire.com/x/abcdefghijk1234/a.zip",
            "https://www.mediafire.com/",
            "https://www.mediafire.com/about/",
            "https://www.mediafire.com/file/../x",
            "https://example.com/file/abcdefghijk1234",
        ] {
            assert!(ShareLink::parse(url).is_none(), "{url}");
        }
        let folder = ShareLink::parse("https://www.mediafire.com/folder/abcdefghijk12/x").unwrap().err().unwrap();
        assert!(folder.to_string().starts_with("MediaFire: folder links"));
    }

    #[test]
    fn the_button_is_found_on_the_page() {
        let page = r#"<a href="https://ads.test/">Ad</a>
            <a class="input popsok" aria-label="Download file" href="https://download1.mediafire.com/t/k/a.zip?x=1&amp;y=2" id="downloadButton" rel="nofollow">
            <a href="https://ads.test/2">Ad</a> getElementById('downloadButton')"#;
        assert_eq!(download_address(page).as_deref(), Some("https://download1.mediafire.com/t/k/a.zip?x=1&y=2"));
        assert_eq!(download_address(r#"<a href="javascript:void(0)" id="downloadButton">"#), None);
        assert_eq!(download_address(r#"<a href="https://ads.test/">"#), None);
        assert_eq!(download_address(r#"id="downloadButton""#), None);
        assert_eq!(download_address(""), None);
    }
}
