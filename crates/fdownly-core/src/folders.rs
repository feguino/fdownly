//! Every file behind one link: an "Index of" page, a GitHub release or a
//! Hugging Face repository.

use crate::filename::sanitize_filename;
use crate::packages::sanitize_folder_name;
use crate::{FDownlyCore, FDownlyError, SiteClient};
use fdownly_types::{Checksum, CoreEvent, Download, DownloadStatus, PackageOptions};
use futures::StreamExt;
use reqwest::{Response, StatusCode};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;
use url::Url;
use uuid::Uuid;

const MAX_FILES: usize = 2000;
/// "Index of" pages read for one listing.
const MAX_FOLDERS: usize = 300;
const MAX_DEPTH: usize = 10;
/// Pages read at once: somebody's server answers them.
const AT_ONCE: usize = 4;
const MAX_PAGE_BYTES: usize = 8 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(20);

const GITHUB: &str = "GitHub";
const HUGGING_FACE: &str = "Hugging Face";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderFile {
    pub url: String,
    /// Below the folder, with "/" between names.
    pub path: String,
    #[serde(default)]
    pub size: Option<u64>,
    /// `size` was read off a page that rounds it.
    #[serde(default)]
    pub rounded: bool,
    /// "sha256:…", when the site gives one.
    #[serde(default)]
    pub checksum: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FolderListing {
    pub title: String,
    pub files: Vec<FolderFile>,
    /// It has folders that were not looked into.
    pub subfolders: bool,
    /// There are more files than listed.
    pub more: bool,
    /// The files are usually wanted one at a time, like a release's.
    pub alternatives: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum Place {
    GitHub { repo: String, tag: Option<String> },
    HuggingFace { kind: &'static str, repo: String, revision: String, path: String },
    /// Only the page itself tells whether it is one.
    Index(Url),
}

/// First path parts on huggingface.co that are not a user or organization.
const HF_PAGES: [&str; 24] = [
    "api", "blog", "chat", "collections", "docs", "enterprise", "inference", "join", "joincompany", "jobs", "learn",
    "login", "logout", "new", "notifications", "organizations", "papers", "posts", "pricing", "search", "settings",
    "storage", "support", "tasks",
];

fn decode(part: &str) -> String {
    urlencoding::decode(part).map_or_else(|_| part.to_string(), |s| s.into_owned())
}

fn encode_path(path: &str) -> String {
    path.split('/').map(|p| urlencoding::encode(p).into_owned()).collect::<Vec<_>>().join("/")
}

fn place_of(link: &str) -> Option<Place> {
    let url = Url::parse(link.trim()).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.trim_start_matches("www.").to_string();
    let parts: Vec<String> = url.path_segments()?.filter(|p| !p.is_empty()).map(decode).collect();
    let part = |i: usize| parts.get(i).map(String::as_str);
    if host == "github.com" {
        let tag = match (part(2)?, part(3), part(4)) {
            ("releases", None, _) | ("releases", Some("latest"), None) => None,
            // A tag can hold slashes.
            ("releases", Some("tag"), Some(_)) => Some(parts[4..].join("/")),
            _ => return None,
        };
        return Some(Place::GitHub { repo: format!("{}/{}", parts[0], parts[1]), tag });
    }
    if matches!(host.as_str(), "huggingface.co" | "hf.co") {
        let (kind, rest) = match part(0)? {
            "datasets" => ("datasets", &parts[1..]),
            "spaces" => ("spaces", &parts[1..]),
            _ => ("models", &parts[..]),
        };
        let [owner, name, rest @ ..] = rest else { return None };
        if HF_PAGES.contains(&owner.as_str()) {
            return None;
        }
        let (revision, path) = match rest {
            [] => ("main".to_string(), String::new()),
            [tree, revision, path @ ..] if tree == "tree" => (revision.clone(), path.join("/")),
            _ => return None,
        };
        return Some(Place::HuggingFace { kind, repo: format!("{owner}/{name}"), revision, path });
    }
    // Without the slash it can be a file.
    (url.path().ends_with('/') && url.query().is_none()).then_some(Place::Index(url))
}

// ---------------------------------------------------------------------------
// "Index of" pages
// ---------------------------------------------------------------------------

fn unescape(text: &str) -> String {
    text.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&#43;", "+")
        .replace("&#x2B;", "+")
        .replace("&amp;", "&")
}

/// Text between the first `open` (as in "<title") tag and `close`.
fn tag_text<'a>(page: &'a str, lower: &str, open: &str, close: &str) -> Option<&'a str> {
    let start = lower.find(open)?;
    let start = start + lower[start..].find('>')? + 1;
    let end = start + lower[start..].find(close)?;
    page.get(start..end)
}

fn strip_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => {
                inside = false;
                out.push(' ');
            }
            c if !inside => out.push(c),
            _ => {}
        }
    }
    unescape(&out)
}

/// Whether a server made this page to list a folder.
fn is_index(page: &str, lower: &str, url: &Url) -> bool {
    let title = tag_text(page, lower, "<title", "</title>").map(strip_tags).unwrap_or_default();
    let title = title.trim().to_lowercase();
    ["index of", "directory listing", "directory: ", "directory of"].iter().any(|t| title.starts_with(t))
        || lower.contains("<h1>index of")
        || lower.contains("[to parent directory]") // IIS
        // Caddy: the title is the path.
        || (lower.contains("folder") && !title.is_empty() && title == decode(url.path()).to_lowercase())
}

/// "1.2M", "244272" → bytes. The second value: it is rounded.
fn size_in(text: &str) -> Option<(u64, bool)> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let is_time = |t: &str| t.contains(':') && t.chars().all(|c| c.is_ascii_digit() || c == ':');
    // A bare number is a size only after the date.
    let after_time = tokens.iter().rposition(|t| is_time(t)).map_or(usize::MAX, |i| i + 1);
    for (i, token) in tokens.iter().enumerate() {
        let digits = token.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(token.len());
        let Ok(number) = token[..digits].parse::<f64>() else { continue };
        let whole = digits == token.len();
        let unit = if whole { tokens.get(i + 1).copied().unwrap_or("") } else { &token[digits..] };
        let power = match unit.to_ascii_uppercase().as_str() {
            "B" => 0,
            "K" | "KB" | "KIB" => 1,
            "M" | "MB" | "MIB" => 2,
            "G" | "GB" | "GIB" => 3,
            "T" | "TB" | "TIB" => 4,
            _ if whole && i >= after_time => return Some((number as u64, false)),
            _ => continue,
        };
        return Some(((number * 1024f64.powi(power)) as u64, power > 0));
    }
    None
}

/// The files and folders right below `base`, whatever else the page links to.
fn read_index(page: &str, base: &Url) -> (Vec<FolderFile>, Vec<Url>) {
    let lower = page.to_ascii_lowercase();
    let (mut files, mut folders) = (Vec::new(), Vec::new());
    // Where each one is in `files`: some pages link the icon first, then the name.
    let mut seen: HashMap<String, Option<usize>> = HashMap::new();
    let starts: Vec<usize> = lower.match_indices("<a ").map(|(i, _)| i).collect();
    for (n, &start) in starts.iter().enumerate() {
        let end = starts.get(n + 1).copied().unwrap_or(page.len());
        let Some(len) = lower[start..end].find('>') else { continue };
        let Some(at) = lower[start..start + len].find("href=") else { continue };
        let value = &page[start + at + 5..start + len];
        let href = match value.chars().next() {
            Some(q @ ('"' | '\'')) => value[1..].split(q).next(),
            _ => value.split_whitespace().next(),
        };
        let Some(url) = href.and_then(|h| base.join(&unescape(h)).ok()) else { continue };
        if url.host() != base.host() || url.query().is_some() || url.fragment().is_some() {
            continue;
        }
        let Some(rest) = url.path().strip_prefix(base.path()) else { continue };
        let bare = rest.trim_end_matches('/');
        if bare.is_empty() || bare.contains('/') {
            continue;
        }
        if rest.ends_with('/') {
            if seen.insert(url.path().to_string(), None).is_none() {
                folders.push(url);
            }
            continue;
        }
        // What the page says about it, up to the end of its line or row.
        let about = lower[start..end].find("</a>").map_or("", |i| &page[start + i..end]);
        let row = about.to_ascii_lowercase().find("</tr>").or_else(|| about.find('\n')).unwrap_or(about.len());
        let size = size_in(&strip_tags(&about[..row]));
        let known = *seen.entry(url.path().to_string()).or_insert(Some(files.len()));
        let mut file = FolderFile {
            path: decode(bare),
            url: url.to_string(),
            size: size.map(|s| s.0),
            rounded: size.is_some_and(|s| s.1),
            checksum: None,
        };
        match known.and_then(|i| files.get_mut(i)) {
            Some(listed) => {
                let listed: &mut FolderFile = listed;
                if listed.size.is_none() {
                    std::mem::swap(listed, &mut file);
                }
            }
            None => files.push(file),
        }
    }
    (files, folders)
}

/// A page, up to a size no listing has.
async fn read_page(mut response: Response) -> Result<String, FDownlyError> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_PAGE_BYTES {
            return Err(FDownlyError::InvalidOperation("The page is too large to be a file list".into()));
        }
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

impl FDownlyCore {
    /// `None`: a page, but not of files.
    async fn index_page(&self, client: &SiteClient, url: &Url) -> Result<Option<(String, Url)>, FDownlyError> {
        let mut request = client.get(url.as_str()).timeout(TIMEOUT);
        if let Some((user, password)) = self.find_credentials_for_download(url.as_str()).await {
            request = request.basic_auth(&user, Some(&password));
        }
        let response = request.send().await?;
        if !response.status().is_success() {
            return Err(FDownlyError::ServerError {
                status: response.status().as_u16(),
                message: format!("{url} could not be opened"),
            });
        }
        let kind = response.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok());
        if !kind.is_some_and(|t| t.to_ascii_lowercase().contains("html")) {
            return Ok(None);
        }
        let base = response.url().clone();
        let page = read_page(response).await?;
        Ok(is_index(&page, &page.to_ascii_lowercase(), &base).then_some((page, base)))
    }

    /// Whether this link names many files. Asks the server only when the
    /// address looks like a folder's.
    pub async fn is_folder_link(&self, link: &str) -> bool {
        match place_of(link) {
            Some(Place::Index(url)) => {
                let Ok(client) = self.download_manager.client() else { return false };
                matches!(self.index_page(&client, &url).await, Ok(Some(_)))
            }
            other => other.is_some(),
        }
    }

    /// The files behind a link; `deep` includes an "Index of" page's folders.
    pub async fn look_up_folder(&self, link: &str, deep: bool) -> Result<FolderListing, FDownlyError> {
        let client = self.download_manager.client()?;
        let mut listing = match place_of(link) {
            Some(Place::GitHub { repo, tag }) => github(&client, &repo, tag.as_deref()).await?,
            Some(Place::HuggingFace { kind, repo, revision, path }) => {
                hugging_face(&client, kind, &repo, &revision, &path).await?
            }
            Some(Place::Index(url)) => self.crawl(&client, url, deep).await?,
            None => return Err(FDownlyError::InvalidUrl(link.into())),
        };
        listing.more |= listing.files.len() > MAX_FILES;
        listing.files.truncate(MAX_FILES);
        Ok(listing)
    }

    async fn crawl(&self, client: &SiteClient, root: Url, deep: bool) -> Result<FolderListing, FDownlyError> {
        let Some((page, base)) = self.index_page(client, &root).await? else {
            return Err(FDownlyError::InvalidOperation("This page is not a list of files".into()));
        };
        let last = base.path_segments().and_then(|s| s.filter(|p| !p.is_empty()).next_back().map(decode));
        let title = last.unwrap_or_else(|| base.host_str().unwrap_or("files").to_string());
        let (mut files, mut folders) = read_index(&page, &base);
        let subfolders = !folders.is_empty() && !deep;
        let mut more = false;
        let mut read = HashSet::from([base.path().to_string()]);
        for depth in 1.. {
            folders.retain(|f| read.insert(f.path().to_string()));
            if folders.is_empty() || !deep {
                break;
            }
            let room = (MAX_FOLDERS + folders.len()).saturating_sub(read.len() - 1);
            if depth > MAX_DEPTH || files.len() >= MAX_FILES || room == 0 {
                more = true;
                break;
            }
            more |= folders.len() > room;
            folders.truncate(room);
            let pages: Vec<_> = futures::stream::iter(std::mem::take(&mut folders))
                .map(|url| async move { (self.index_page(client, &url).await, url) })
                .buffered(AT_ONCE)
                .collect()
                .await;
            for (page, url) in pages {
                let (page, at) = match page {
                    // It stays below the folder that was asked for.
                    Ok(Some((page, at))) if at.path().starts_with(base.path()) && at.host() == base.host() => (page, at),
                    Ok(_) => continue,
                    Err(e) => {
                        tracing::warn!("Folder {url} skipped: {e}");
                        more = true;
                        continue;
                    }
                };
                let parent = decode(&at.path()[base.path().len()..]);
                let (found, below) = read_index(&page, &at);
                files.extend(found.into_iter().map(|f| FolderFile { path: format!("{parent}{}", f.path), ..f }));
                folders.extend(below);
            }
        }
        Ok(FolderListing { title, files, subfolders, more, alternatives: false })
    }

    /// Download files of a listing into a folder named after it, grouped as a
    /// package. One file alone goes straight to `destination`.
    pub async fn add_folder(
        &self,
        title: &str,
        files: &[FolderFile],
        destination: PathBuf,
        queue_id: Uuid,
        start: bool,
    ) -> Result<Vec<Download>, FDownlyError> {
        if files.is_empty() || files.len() > MAX_FILES {
            return Err(FDownlyError::InvalidOperation("Choose the files to download".into()));
        }
        for file in files {
            if !Url::parse(&file.url).is_ok_and(|u| matches!(u.scheme(), "http" | "https")) {
                return Err(FDownlyError::InvalidUrl(file.url.clone()));
            }
        }
        let folder = sanitize_folder_name(title).unwrap_or_else(|| "files".into());
        let together = files.len() > 1;
        let root = if together { destination.join(&folder) } else { destination.clone() };

        // Names in use, by folder. Some disks take "A" and "a" for the same.
        let mut taken: HashMap<PathBuf, HashSet<String>> = HashMap::new();
        for d in self.get_all_downloads().await? {
            taken.entry(d.destination).or_default().insert(d.filename.to_lowercase());
        }
        let db = self.download_manager.db();
        let mut added = Vec::with_capacity(files.len());
        for file in files {
            // Every part is made a plain name: none can lead out of the folder.
            let mut parts: Vec<String> = file.path.split('/').filter_map(sanitize_filename).collect();
            let name = parts.pop().unwrap_or_else(|| crate::filename::DEFAULT_FILENAME.into());
            let mut dir = root.clone();
            if together {
                dir.extend(parts);
            }
            let names = taken.entry(dir.clone()).or_default();
            let name = Self::free_name(&name, |n| names.contains(&n.to_lowercase()) || dir.join(n).exists());
            names.insert(name.to_lowercase());

            let mut d = Download::new(file.url.clone(), dir, queue_id);
            d.filename = name;
            d.size = file.size.filter(|_| !file.rounded);
            d.status = DownloadStatus::Queued;
            d.checksum = file.checksum.as_deref().and_then(|c| Checksum::parse(c, None).ok());
            db.upsert_download(&d).await?;
            if d.checksum.is_some() {
                db.set_checksum(d.id, d.checksum.as_ref()).await?;
            }
            added.push(d);
        }
        if together {
            let options = PackageOptions {
                name: Some(title.chars().take(80).collect()),
                parent_path: Some(Some(destination)),
                create_subfolder: Some(true),
                folder_name: Some(folder),
                default_queue_id: None,
            };
            if let Err(e) = self.create_package(options, added.iter().map(|d| d.id).collect()).await {
                tracing::warn!("The folder's files are not grouped: {e}");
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
}

// ---------------------------------------------------------------------------
// GitHub releases
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
    digest: Option<String>,
}

fn release_files(repo: &str, release: Release) -> FolderListing {
    let name = repo.rsplit('/').next().unwrap_or(repo);
    let tag = &release.tag_name;
    let assets = release.assets.into_iter().map(|a| FolderFile {
        url: a.browser_download_url,
        path: a.name,
        size: Some(a.size),
        rounded: false,
        checksum: a.digest,
    });
    // The source code is part of every release, but not of its assets.
    let source = ["zip", "tar.gz"].map(|ext| FolderFile {
        url: format!("https://github.com/{repo}/archive/refs/tags/{}.{ext}", encode_path(tag)),
        path: format!("{name}-{}-source.{ext}", tag.replace('/', "-")),
        size: None,
        rounded: false,
        checksum: None,
    });
    let files = assets.chain(source).collect();
    FolderListing { title: format!("{name} {tag}"), files, subfolders: false, more: false, alternatives: true }
}

fn github_refused(status: StatusCode) -> FDownlyError {
    let why = match status {
        StatusCode::NOT_FOUND => "this release does not exist, or is private".into(),
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => {
            "too many requests from this network; try again in an hour".into()
        }
        _ => format!("the release could not be read (HTTP {status})"),
    };
    FDownlyError::Share(GITHUB, why)
}

async fn github(client: &SiteClient, repo: &str, tag: Option<&str>) -> Result<FolderListing, FDownlyError> {
    let api = format!("https://api.github.com/repos/{}/releases", encode_path(repo));
    let get = |url: String| client.get(&url).header("Accept", "application/vnd.github+json").timeout(TIMEOUT).send();
    let response = match tag {
        Some(tag) => get(format!("{api}/tags/{}", encode_path(tag))).await?,
        None => get(format!("{api}/latest")).await?,
    };
    if response.status().is_success() {
        return Ok(release_files(repo, response.json().await?));
    }
    if response.status() != StatusCode::NOT_FOUND || tag.is_some() {
        return Err(github_refused(response.status()));
    }
    // Only pre-releases: the newest one.
    let response = get(format!("{api}?per_page=1")).await?;
    if !response.status().is_success() {
        return Err(github_refused(response.status()));
    }
    let newest = response.json::<Vec<Release>>().await?.into_iter().next();
    newest.map(|r| release_files(repo, r)).ok_or_else(|| github_refused(StatusCode::NOT_FOUND))
}

// ---------------------------------------------------------------------------
// Hugging Face
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct TreeEntry {
    r#type: String,
    path: String,
    #[serde(default)]
    size: u64,
    lfs: Option<Lfs>,
}

#[derive(Deserialize)]
struct Lfs {
    oid: String,
}

fn tree_files(kind: &str, repo: &str, revision: &str, entries: Vec<TreeEntry>) -> Vec<FolderFile> {
    let kind = if kind == "models" { String::new() } else { format!("{kind}/") };
    let base = format!("https://huggingface.co/{kind}{}/resolve/{}", encode_path(repo), urlencoding::encode(revision));
    let files = entries.into_iter().filter(|e| e.r#type == "file");
    files
        .map(|e| FolderFile {
            url: format!("{base}/{}", encode_path(&e.path)),
            path: e.path,
            size: Some(e.size),
            rounded: false,
            checksum: e.lfs.map(|l| format!("sha256:{}", l.oid)),
        })
        .collect()
}

/// The address of the next page, from a `Link` header.
fn next_page(link: &str) -> Option<String> {
    let entry = link.split(',').find(|e| e.contains("rel=\"next\""))?;
    let url = Url::parse(entry.split_once('<')?.1.split_once('>')?.0).ok()?;
    (url.scheme() == "https" && url.host_str() == Some("huggingface.co")).then(|| url.to_string())
}

async fn hugging_face(
    client: &SiteClient,
    kind: &str,
    repo: &str,
    revision: &str,
    path: &str,
) -> Result<FolderListing, FDownlyError> {
    let below = if path.is_empty() { String::new() } else { format!("/{}", encode_path(path)) };
    let mut next = Some(format!(
        "https://huggingface.co/api/{kind}/{}/tree/{}{below}?recursive=true",
        encode_path(repo),
        urlencoding::encode(revision)
    ));
    let mut files = Vec::new();
    while let Some(url) = next.take_if(|_| files.len() <= MAX_FILES) {
        let response = client.get(&url).timeout(TIMEOUT).send().await?;
        let status = response.status();
        if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
            let why = "this repository does not exist, or needs a sign-in. If you have access, add a site rule for \
                       huggingface.co with the header Authorization: Bearer and your token";
            return Err(FDownlyError::Share(HUGGING_FACE, why.into()));
        }
        if !status.is_success() {
            return Err(FDownlyError::Share(HUGGING_FACE, format!("the files could not be read (HTTP {status})")));
        }
        next = response.headers().get(reqwest::header::LINK).and_then(|v| v.to_str().ok()).and_then(next_page);
        files.extend(tree_files(kind, repo, revision, response.json().await?));
    }
    let title = repo.rsplit('/').next().unwrap_or(repo).to_string();
    Ok(FolderListing { title, files, subfolders: false, more: next.is_some(), alternatives: false })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_server::{pattern, ServerConfig, TestServer};
    use crate::secrets::MemoryStore;
    use std::sync::Arc;

    #[test]
    fn links_are_told_apart() {
        let gh = |tag: Option<&str>| Some(Place::GitHub { repo: "o/r".into(), tag: tag.map(Into::into) });
        assert_eq!(place_of("https://github.com/o/r/releases"), gh(None));
        assert_eq!(place_of("https://github.com/o/r/releases/latest"), gh(None));
        assert_eq!(place_of("https://github.com/o/r/releases/tag/v1.0"), gh(Some("v1.0")));
        assert_eq!(place_of("https://github.com/o/r/releases/tag/pkg%2Fv1"), gh(Some("pkg/v1")));
        assert_eq!(place_of("https://github.com/o/r/releases/download/v1/a.zip"), None);
        assert_eq!(place_of("https://github.com/o/r"), None);

        let hf = |kind: &'static str, revision: &str, path: &str| {
            Some(Place::HuggingFace { kind, repo: "o/m".into(), revision: revision.into(), path: path.into() })
        };
        assert_eq!(place_of("https://huggingface.co/o/m"), hf("models", "main", ""));
        assert_eq!(place_of("https://huggingface.co/o/m/tree/refs%2Fpr%2F1/sub/dir"), hf("models", "refs/pr/1", "sub/dir"));
        assert_eq!(place_of("https://huggingface.co/datasets/o/m/tree/main"), hf("datasets", "main", ""));
        assert_eq!(place_of("https://huggingface.co/o/m/resolve/main/a.bin"), None);
        assert_eq!(place_of("https://huggingface.co/docs/hub/"), None);
        assert_eq!(place_of("https://huggingface.co/o"), None);

        assert!(matches!(place_of("http://x.test/pub/"), Some(Place::Index(_))));
        for no in ["http://x.test/pub", "http://x.test/a.zip", "http://x.test/?q=1", "ftp://x.test/pub/", "x"] {
            assert_eq!(place_of(no), None, "{no}");
        }
    }

    #[test]
    fn sizes_are_read_off_the_page() {
        let mb = 1024 * 1024;
        assert_eq!(size_in("  21-Dec-2004 12:25     244272"), Some((244272, false)));
        assert_eq!(size_in("2009-01-02 02:31  2.0K  "), Some((2048, true)));
        assert_eq!(size_in("1.5 MiB 2024-01-02"), Some((mb * 3 / 2, true)));
        assert_eq!(size_in("2026-01-01 10:00 - "), None);
        assert_eq!(size_in("2004 build"), None);
        assert_eq!(size_in(""), None);
    }

    #[test]
    fn an_index_page_gives_only_what_is_below_it() {
        let base = Url::parse("http://x.test/pub/my%20files/").unwrap();
        let page = r#"<html><head><title>Index of /pub/my files</title></head>
            <a href="?C=N;O=D">Name</a> <a href="/pub/">Parent Directory</a> <a href="../">../</a>
            <A HREF="a%20b.zip">a b.zip</A>  21-Dec-2004 12:25  100
            <a href='/pub/my%20files/c&amp;d.iso'>c&amp;d.iso</a>  21-Dec-2004 12:25  1.0G
            <a href="sub/">sub/</a> <a href="deep/er/x.zip">x</a>
            <a href="a%20b.zip">again</a>
            <tr><td><a href="i.iso"><img></a></td><td><a href="i.iso">i.iso</a></td><td>2026-11-21 12:49</td><td>7K</td></tr> <a href="https://else.test/pub/my%20files/z.zip">z</a>"#;
        assert!(is_index(page, &page.to_ascii_lowercase(), &base));
        let (files, folders) = read_index(page, &base);
        let names: Vec<_> = files.iter().map(|f| (f.path.as_str(), f.size, f.rounded)).collect();
        assert_eq!(names, [("a b.zip", Some(100), false), ("c&d.iso", Some(1 << 30), true), ("i.iso", Some(7168), true)]);
        assert_eq!(files[1].url, "http://x.test/pub/my%20files/c&d.iso");
        assert_eq!(folders.iter().map(Url::path).collect::<Vec<_>>(), ["/pub/my%20files/sub/"]);

        let shop = "<html><title>My shop</title><a href='a.zip'>a</a></html>";
        assert!(!is_index(shop, shop, &base));
    }

    #[test]
    fn releases_and_repositories_become_files() {
        let json = r#"{"tag_name":"v1/x","assets":[
            {"name":"a.exe","size":5,"digest":"sha256:00","browser_download_url":"https://github.com/a"},
            {"name":"b","size":1,"digest":null,"browser_download_url":"https://github.com/b"}]}"#;
        let listing = release_files("o/r", serde_json::from_str(json).unwrap());
        assert_eq!(listing.title, "r v1/x");
        assert!(listing.alternatives);
        assert_eq!(listing.files[0].checksum.as_deref(), Some("sha256:00"));
        assert_eq!(listing.files[2].url, "https://github.com/o/r/archive/refs/tags/v1/x.zip");
        assert_eq!(listing.files[2].path, "r-v1-x-source.zip");

        let entries = || {
            serde_json::from_str(
                r#"[{"type":"directory","path":"q","size":0},
                {"type":"file","path":"q/m 1.gguf","size":9,"lfs":{"oid":"ab"}},
                {"type":"file","path":"c.json","size":2}]"#,
            )
            .unwrap()
        };
        let files = tree_files("models", "o/m", "refs/pr/1", entries());
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].url, "https://huggingface.co/o/m/resolve/refs%2Fpr%2F1/q/m%201.gguf");
        assert_eq!(files[0].checksum.as_deref(), Some("sha256:ab"));
        let files = tree_files("datasets", "o/m", "main", entries());
        assert_eq!(files[1].url, "https://huggingface.co/datasets/o/m/resolve/main/c.json");

        let next = r#"<https://huggingface.co/api/x?cursor=a>; rel="next""#;
        assert_eq!(next_page(next).as_deref(), Some("https://huggingface.co/api/x?cursor=a"));
        assert_eq!(next_page(r#"<https://evil.test/x>; rel="next""#), None);
    }

    #[tokio::test]
    async fn a_folder_is_read_and_downloaded_with_its_subfolders() {
        let mut config = ServerConfig::new(pattern(3000));
        let page = |body: &str| format!("<title>Index of /</title>{body}");
        config.pages = vec![
            ("/pub/sub/", page(r#"<a href="../">..</a><a href="a.txt">a</a>"#)),
            ("/pub/loop/", page(r#"<a href="/pub/sub/">x</a><a href="/pub/">x</a>"#)),
            ("/pub/", page(r#"<a href="a.txt">a</a> <a href="A.txt">A</a> <a href="sub/">s</a> <a href="loop/">l</a>"#)),
            ("/shop/", "<title>Shop</title><a href='a.zip'>a</a>".into()),
        ];
        let server = TestServer::start(config).await;
        let site = server.url.replace("/file.bin", "");
        let dir = std::env::temp_dir().join(format!("fdownly-folders-{}", Uuid::new_v4()));
        let core = FDownlyCore::with_secret_store(dir.clone(), Arc::new(MemoryStore::new())).await.unwrap();

        assert!(core.is_folder_link(&format!("{site}/pub/")).await);
        assert!(!core.is_folder_link(&format!("{site}/shop/")).await);
        let link = format!("{site}/pub/");
        let flat = core.look_up_folder(&link, false).await.unwrap();
        assert_eq!((flat.title.as_str(), flat.files.len(), flat.subfolders), ("pub", 2, true));
        let deep = core.look_up_folder(&link, true).await.unwrap();
        let paths: Vec<_> = deep.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["a.txt", "A.txt", "sub/a.txt"]);
        assert!(!deep.subfolders && !deep.more);
        assert!(core.look_up_folder(&format!("{site}/shop/"), false).await.is_err());

        let file = |path: &str| FolderFile {
            url: server.url.clone(),
            path: path.into(),
            size: Some(3000),
            rounded: false,
            checksum: Some(format!("sha256:{}", "a".repeat(64))),
        };
        let out = dir.join("out");
        let files = [file("a.txt"), file("A.txt"), file("../../sub/a.txt")];
        let added = core.add_folder("My: files", &files, out.clone(), Uuid::nil(), true).await.unwrap();
        assert_eq!(added[1].filename, "A (1).txt");
        for _ in 0..200 {
            let all = core.get_all_downloads().await.unwrap();
            if all.iter().all(|d| d.status == DownloadStatus::Completed) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        let folder = core.get_packages().await.unwrap().remove(0);
        assert_eq!(folder.member_ids.len(), 3);
        assert!(out.join(&folder.folder_name).join("sub").join("a.txt").exists());
        assert!(core.get_download(added[0].id).await.unwrap().checksum.is_some());

        let alone = core.add_folder("x", &files[2..], out.clone(), Uuid::nil(), false).await.unwrap();
        assert_eq!(alone[0].destination, out);
        let _ = std::fs::remove_dir_all(dir);
    }
}
