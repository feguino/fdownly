//! Google Drive files, and Docs, Sheets and Slides as Office files.

use super::{direct, inputs, rebase, Answer, SharedFile};
use crate::error::FDownlyError;

pub(super) const NAME: &str = "Google Drive";

fn error(message: &str) -> FDownlyError {
    FDownlyError::Share(NAME, message.into())
}

/// A link to one file: the address that serves it.
pub struct GoogleLink {
    url: String,
}

impl GoogleLink {
    pub(super) fn parse(url: &url::Url) -> Option<Result<Self, FDownlyError>> {
        let path: Vec<&str> = url.path_segments()?.filter(|s| !s.is_empty() && *s != "u" && s.parse::<u8>().is_err()).collect();
        let query = |name: &str| url.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned());
        let docs = url.host_str() == Some("docs.google.com");
        let (kind, id) = match path.as_slice() {
            ["drive", "folders", ..] | ["folderview", ..] => {
                return Some(Err(error(
                    "folder links are not supported yet. Open the folder in a browser and copy the links of its files",
                )))
            }
            ["file", "d", id, ..] => ("file", id.to_string()),
            ["open" | "uc"] => ("file", query("id")?),
            // Published pages (`/d/e/…`) have no file.
            [_, "d", "e", ..] => return None,
            // Already an address that gives a file.
            [_, "d", _, "export", ..] => return None,
            [kind @ ("document" | "spreadsheets" | "presentation"), "d", id, ..] if docs => (*kind, id.to_string()),
            _ => return None,
        };
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) {
            return None;
        }
        let mut url = match kind {
            "document" => format!("https://docs.google.com/document/d/{id}/export?format=docx"),
            "spreadsheets" => format!("https://docs.google.com/spreadsheets/d/{id}/export?format=xlsx"),
            "presentation" => format!("https://docs.google.com/presentation/d/{id}/export/pptx?"),
            _ => format!("https://drive.usercontent.google.com/download?id={id}&export=download"),
        };
        // Older links need this too.
        if let Some(key) = query("resourcekey").filter(|k| k.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))) {
            url.push_str(&format!("&resourcekey={key}"));
        }
        Some(Ok(Self { url }))
    }

    pub async fn fetch(&self, client: &reqwest::Client, base: Option<&str>) -> Result<SharedFile, FDownlyError> {
        let mut url = rebase(&self.url, base);
        // The second time, after the page that says the file is too large to
        // be checked for viruses: what its "Download anyway" button does.
        for _ in 0..2 {
            let (status, at, page) = match direct(client, &url).await? {
                Answer::File(file) => return Ok(file),
                Answer::Page { status, url, text } => (status, url, text),
            };
            if at.contains("accounts.google.com") || matches!(status, 401 | 403) {
                return Err(error("the file is not shared with everyone. Sign in and download it in a browser"));
            }
            if matches!(status, 404 | 410) {
                return Err(error("the file does not exist, or is not shared with everyone"));
            }
            if page.contains("Quota exceeded") {
                return Err(error("too many people downloaded this file lately. Try again later"));
            }
            let Some(form) = page.find(r#"id="download-form""#).map(|i| &page[i..]) else { break };
            let mut next = url::Url::parse(&url).map_err(|e| FDownlyError::InvalidUrl(e.to_string()))?;
            next.query_pairs_mut().clear().extend_pairs(inputs(form));
            url = next.into();
        }
        Err(error("it did not offer the file. Open the link in a browser to see why"))
    }
}

#[cfg(test)]
mod tests {
    use super::super::ShareLink;

    fn address(url: &str) -> Option<String> {
        match ShareLink::parse(url)?.unwrap() {
            ShareLink::Google(link) => Some(link.url),
            _ => panic!("{url}"),
        }
    }

    #[test]
    fn links() {
        let file = "https://drive.usercontent.google.com/download?id=1aB-_c&export=download";
        for url in [
            "https://drive.google.com/file/d/1aB-_c/view?usp=sharing",
            "https://drive.google.com/file/u/1/d/1aB-_c/edit",
            "https://drive.google.com/open?id=1aB-_c",
            "https://drive.google.com/uc?export=download&id=1aB-_c",
        ] {
            assert_eq!(address(url).as_deref(), Some(file), "{url}");
        }
        assert_eq!(address("https://drive.google.com/file/d/x/view?resourcekey=0-k").unwrap(), "https://drive.usercontent.google.com/download?id=x&export=download&resourcekey=0-k");
        assert!(address("https://docs.google.com/document/d/x/edit").unwrap().ends_with("/document/d/x/export?format=docx"));
        assert!(address("https://docs.google.com/spreadsheets/d/x/edit#gid=0").unwrap().ends_with("/x/export?format=xlsx"));
        for url in [
            "https://drive.google.com/drive/my-drive",
            "https://docs.google.com/spreadsheets/d/x/export?format=csv",
            "https://docs.google.com/document/d/e/2PACX/pub",
            "https://docs.google.com/forms/d/x/viewform",
            "https://drive.usercontent.google.com/download?id=x",
        ] {
            assert!(address(url).is_none(), "{url}");
        }
        assert!(ShareLink::parse("https://drive.google.com/drive/folders/x").unwrap().is_err());
    }
}
