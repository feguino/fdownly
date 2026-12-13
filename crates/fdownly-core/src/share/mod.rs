//! Links to file-sharing sites that open a web page instead of the file.
//!
//! The site is asked for the file's name, size and address each time the
//! download starts, because the address works for a while only. The link is
//! what is saved. Everything after that is an ordinary download.

mod browser_only;
mod dropbox;
mod google;
mod mediafire;
mod mega;
mod pixeldrain;

#[cfg(test)]
pub(crate) use mega::encrypt_for_test;
pub(crate) use mega::{quota_error, Cipher, QUOTA_STATUS};

use crate::error::FDownlyError;
use dropbox::DropboxLink;
use google::GoogleLink;
use mediafire::MediafireLink;
use mega::MegaLink;
use pixeldrain::PixeldrainLink;
use reqwest::header;
use std::path::Path;
use std::time::Duration;

/// For requests that only ask about a file.
const TIMEOUT: Duration = Duration::from_secs(45);

/// What the site says about a file.
#[derive(Debug)]
pub struct SharedFile {
    pub name: Option<String>,
    pub size: Option<u64>,
    pub content_type: Option<String>,
    pub sha256: Option<String>,
    /// Serves the file. Stops working after a while.
    pub url: String,
    /// It accepts byte ranges.
    pub resumable: bool,
}

/// What an address that should give a file answered.
enum Answer {
    File(SharedFile),
    /// A web page or an error. `url` is where redirects led.
    Page { status: u16, url: String, text: String },
}

/// Ask an address that gives the file itself for its name and size.
async fn direct(client: &reqwest::Client, url: &str) -> Result<Answer, FDownlyError> {
    let response = client.get(url).header(header::RANGE, "bytes=0-0").timeout(TIMEOUT).send().await?;
    let status = response.status();
    let text = |name| response.headers().get(name).and_then(|v: &header::HeaderValue| v.to_str().ok());
    let (disposition, content_type) = (text(header::CONTENT_DISPOSITION), text(header::CONTENT_TYPE));
    let is_page = disposition.is_none() && content_type.is_some_and(|t| t.starts_with("text/html"));
    if !status.is_success() || is_page {
        return Ok(Answer::Page { status: status.as_u16(), url: response.url().to_string(), text: response.text().await? });
    }
    let resumable = status == reqwest::StatusCode::PARTIAL_CONTENT;
    let size = if resumable {
        text(header::CONTENT_RANGE).and_then(crate::engine::parse_content_range).and_then(|(_, _, total)| total)
    } else {
        text(header::CONTENT_LENGTH).and_then(|v| v.parse().ok())
    };
    Ok(Answer::File(SharedFile {
        name: Some(crate::filename::resolve_filename(response.url(), disposition, content_type)),
        size,
        content_type: content_type.map(str::to_string),
        sha256: None,
        url: url.to_string(),
        resumable,
    }))
}

/// `url` on the server at `base` instead, in tests.
fn rebase(url: &str, base: Option<&str>) -> String {
    match (base, url::Url::parse(url)) {
        (Some(base), Ok(url)) => format!("{base}{}", &url[url::Position::BeforePath..]),
        _ => url.to_string(),
    }
}

/// Names and values of the hidden fields in an HTML form.
fn inputs(form: &str) -> Vec<(String, String)> {
    let form = form.split("</form>").next().unwrap_or(form);
    let attribute = |tag: &str, name: &str| {
        let value = tag.split_once(&format!(r#" {name}=""#))?.1.split('"').next()?;
        Some(value.replace("&amp;", "&"))
    };
    form.split("<input")
        .skip(1)
        .filter_map(|rest| rest.split('>').next())
        .filter(|tag| attribute(tag, "type").as_deref() == Some("hidden"))
        .filter_map(|tag| Some((attribute(tag, "name")?, attribute(tag, "value")?)))
        .collect()
}

pub enum ShareLink {
    Mega(MegaLink),
    Mediafire(MediafireLink),
    Google(GoogleLink),
    Dropbox(DropboxLink),
    Pixeldrain(PixeldrainLink),
}

impl ShareLink {
    /// `None` for any other address; an error for a link to one of these
    /// sites that cannot be downloaded.
    pub fn parse(url: &str) -> Option<Result<Self, FDownlyError>> {
        let url = url::Url::parse(url.trim()).ok().filter(|u| matches!(u.scheme(), "http" | "https"))?;
        match url.host_str()?.trim_start_matches("www.") {
            "mega.nz" | "mega.co.nz" => Some(MegaLink::parse(&url)?.map(Self::Mega)),
            "mediafire.com" => Some(MediafireLink::parse(&url)?.map(Self::Mediafire)),
            "drive.google.com" | "docs.google.com" => Some(GoogleLink::parse(&url)?.map(Self::Google)),
            "dropbox.com" => Some(DropboxLink::parse(&url)?.map(Self::Dropbox)),
            "pixeldrain.com" => Some(PixeldrainLink::parse(&url)?.map(Self::Pixeldrain)),
            _ => browser_only::reason(&url).map(|(site, why)| {
                Err(FDownlyError::Share(
                    site,
                    format!("{why}. Open the link in your browser and start the download there: FDownly's extension passes it to the app"),
                ))
            }),
        }
    }

    /// Ask the site, or in tests the server at `base`, for the file.
    pub async fn fetch(&self, client: &reqwest::Client, base: Option<&str>) -> Result<SharedFile, FDownlyError> {
        match self {
            Self::Mega(link) => link.fetch(client, base.unwrap_or(mega::API)).await,
            Self::Mediafire(link) => link.fetch(client, base.unwrap_or(mediafire::SITE)).await,
            Self::Google(link) => link.fetch(client, base).await,
            Self::Dropbox(link) => link.fetch(client, base).await,
            Self::Pixeldrain(link) => link.fetch(client, base).await,
        }
    }

    /// The name to use when the site gives none.
    pub fn fallback_name(&self) -> &str {
        match self {
            Self::Mega(link) => link.handle(),
            Self::Mediafire(link) => link.key(),
            Self::Pixeldrain(link) => link.id(),
            Self::Google(_) | Self::Dropbox(_) => crate::filename::DEFAULT_FILENAME,
        }
    }

    /// Set when the server sends the file encrypted.
    pub fn cipher(&self) -> Option<Cipher> {
        match self {
            Self::Mega(link) => Some(link.cipher()),
            _ => None,
        }
    }

    fn site(&self) -> &'static str {
        match self {
            Self::Mega(_) => mega::SITE,
            Self::Mediafire(_) => mediafire::NAME,
            Self::Google(_) => google::NAME,
            Self::Dropbox(_) => dropbox::NAME,
            Self::Pixeldrain(_) => pixeldrain::NAME,
        }
    }

    /// Check the finished file against the site's checksum. `sha256` is the
    /// one it gave with the address, if it did.
    pub async fn verify(&self, path: &Path, sha256: Option<&str>) -> Result<(), FDownlyError> {
        let intact = match (self, sha256) {
            (Self::Mega(link), _) => link.matches(path).await?,
            (_, Some(expected)) => {
                let path = path.to_path_buf();
                let found = tokio::task::spawn_blocking(move || {
                    crate::checksum::hash_file(&path, fdownly_types::ChecksumAlgorithm::Sha256)
                })
                .await
                .map_err(|e| FDownlyError::Unknown(e.to_string()))??;
                found.eq_ignore_ascii_case(expected)
            }
            (_, None) => return Ok(()),
        };
        if intact {
            return Ok(());
        }
        Err(FDownlyError::Share(
            self.site(),
            "the downloaded file is damaged: it does not match the site's checksum. Retry to download it again".into(),
        ))
    }
}
