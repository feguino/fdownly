//! Dropbox share links. `dl=1` gives the file, or a folder as a ZIP file.

use super::{direct, rebase, Answer, SharedFile};
use crate::error::FDownlyError;

pub(super) const NAME: &str = "Dropbox";

pub struct DropboxLink {
    url: String,
}

impl DropboxLink {
    pub(super) fn parse(url: &url::Url) -> Option<Result<Self, FDownlyError>> {
        let path: Vec<&str> = url.path_segments()?.collect();
        if !matches!(path.as_slice(), ["s" | "sh", _, ..] | ["scl", "fi" | "fo", _, ..]) {
            return None;
        }
        let others: Vec<_> = url.query_pairs().filter(|(k, _)| k != "dl" && k != "raw").map(|(k, v)| (k.into_owned(), v.into_owned())).collect();
        let mut url = url.clone();
        url.set_fragment(None);
        url.query_pairs_mut().clear().extend_pairs(others).append_pair("dl", "1");
        Some(Ok(Self { url: url.into() }))
    }

    pub async fn fetch(&self, client: &reqwest::Client, base: Option<&str>) -> Result<SharedFile, FDownlyError> {
        match direct(client, &rebase(&self.url, base)).await? {
            Answer::File(file) => Ok(file),
            Answer::Page { status, .. } => Err(FDownlyError::Share(
                NAME,
                match status {
                    404 | 410 => "the file does not exist, or its link was removed",
                    _ => "it did not offer the file. Open the link in a browser to see why: it can need a password",
                }
                .into(),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::ShareLink;

    #[test]
    fn links() {
        for (url, expected) in [
            ("https://www.dropbox.com/scl/fi/abc/a.zip?rlkey=k&st=s&dl=0", "https://www.dropbox.com/scl/fi/abc/a.zip?rlkey=k&st=s&dl=1"),
            ("https://dropbox.com/s/abc/a%20b.zip", "https://dropbox.com/s/abc/a%20b.zip?dl=1"),
            ("https://www.dropbox.com/scl/fo/abc/h?rlkey=k&raw=1#x", "https://www.dropbox.com/scl/fo/abc/h?rlkey=k&dl=1"),
        ] {
            match ShareLink::parse(url) {
                Some(Ok(ShareLink::Dropbox(link))) => assert_eq!(link.url, expected),
                _ => panic!("{url}"),
            }
        }
        assert!(ShareLink::parse("https://www.dropbox.com/install").is_none());
        assert!(ShareLink::parse("https://dl.dropboxusercontent.com/s/abc/a.zip").is_none());
    }
}
