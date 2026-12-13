//! Metalink import (DL-019, docs/multi-mirror.md §6).
//!
//! Reads Metalink 4 (`.meta4`, RFC 5854) and Metalink 3 (`.metalink`):
//! for each `<file>`, its name, size, the strongest whole-file hash and its
//! http(s) URLs in preference order. Piece hashes, signatures, torrents and
//! other `<metaurl>`s are ignored.

use crate::error::FDownlyError;
use crate::FDownlyCore;
use fdownly_types::{Checksum, ChecksumAlgorithm, Download};
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use std::path::PathBuf;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetalinkFile {
    /// Sanitized file name (no directories).
    pub name: String,
    pub size: Option<u64>,
    pub checksum: Option<Checksum>,
    /// http(s) only, best first.
    pub urls: Vec<String>,
}

#[derive(Default)]
struct FileDraft {
    name: String,
    size: Option<u64>,
    hashes: Vec<(ChecksumAlgorithm, String)>,
    /// (url, rank): lower rank is better.
    urls: Vec<(String, i64)>,
}

fn local(name: &str) -> &str {
    name.rsplit_once(':').map_or(name, |(_, local)| local)
}

/// The text an entity such as `&amp;` or `&#38;` stands for.
pub(crate) fn entity_text(entity: &BytesRef) -> Option<String> {
    if let Ok(Some(c)) = entity.resolve_char_ref() {
        return Some(c.to_string());
    }
    resolve_predefined_entity(entity).map(str::to_string)
}

fn attr(e: &BytesStart, key: &str) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| local(a.key.as_ref()) == key)
        .and_then(|a| a.normalized_value(XmlVersion::Implicit1_0).ok().map(|v| v.trim().to_string()))
}

/// Parse a Metalink 3 or 4 document. Files without a usable URL or name are
/// skipped; an empty result is an error.
pub fn parse_metalink(xml: &str) -> Result<Vec<MetalinkFile>, FDownlyError> {
    let mut reader = Reader::from_str(xml);
    // Some lists have a plain "&" in their links.
    reader.config_mut().allow_dangling_amp = true;

    let mut stack: Vec<String> = Vec::new();
    let mut draft: Option<FileDraft> = None;
    // Pending element whose text we want: (kind, attribute).
    let mut hash_type: Option<String> = None;
    let mut url_rank: Option<i64> = None;
    // Text of the open element: an entity such as "&amp;" splits it in parts.
    let mut text = String::new();
    let mut files = Vec::new();
    let mut is_v3 = false;

    loop {
        let event = reader
            .read_event()
            .map_err(|e| FDownlyError::Serialization(format!("not a valid Metalink file: {e}")))?;
        match event {
            Event::Eof => break,
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(event, Event::Empty(_));
                let name = local(e.name().as_ref()).to_string();
                text.clear();
                match name.as_str() {
                    "metalink" => is_v3 = attr(e, "version").is_some_and(|v| v.starts_with('3')),
                    "file" => {
                        draft = Some(FileDraft { name: attr(e, "name").unwrap_or_default(), ..Default::default() })
                    }
                    // Whole-file hashes only: not inside <pieces>.
                    "hash" if !stack.iter().any(|n| n == "pieces") => hash_type = attr(e, "type"),
                    // v3 lists torrents and ftp as <url type="…">: only http(s).
                    "url" if is_v3 && attr(e, "type").is_some_and(|t| !matches!(t.as_str(), "http" | "https")) => {}
                    "url" => {
                        // meta4: priority 1 is best; v3: preference 100 is best.
                        url_rank = Some(if is_v3 {
                            -attr(e, "preference").and_then(|p| p.parse::<i64>().ok()).unwrap_or(0)
                        } else {
                            attr(e, "priority").and_then(|p| p.parse::<i64>().ok()).unwrap_or(999_999)
                        });
                    }
                    _ => {}
                }
                if !empty {
                    stack.push(name);
                } else {
                    hash_type = None;
                    url_rank = None;
                }
            }
            Event::Text(ref t) => text.push_str(&t.xml10_content()),
            Event::CData(ref t) => text.push_str(&t.xml10_content()),
            Event::GeneralRef(ref r) => match entity_text(r) {
                Some(t) => text.push_str(&t),
                // Not an entity: a link such as "?a=1&b;2".
                None => text.push_str(&format!("&{};", r.as_ref())),
            },
            Event::End(_) => {
                let name = stack.pop().unwrap_or_default();
                let value = std::mem::take(&mut text).trim().to_string();
                match (name.as_str(), draft.as_mut()) {
                    ("size", Some(d)) => d.size = value.parse().ok(),
                    ("hash", Some(d)) => {
                        if let Some(alg) = hash_type.take().as_deref().and_then(ChecksumAlgorithm::from_name) {
                            d.hashes.push((alg, value));
                        }
                    }
                    ("url", Some(d)) => {
                        if let Some(rank) = url_rank.take() {
                            d.urls.push((value, rank));
                        }
                    }
                    ("file", _) => files.extend(draft.take().and_then(finish)),
                    _ => {}
                }
                hash_type = None;
                url_rank = None;
            }
            _ => {}
        }
    }
    if files.is_empty() {
        return Err(FDownlyError::InvalidOperation("the Metalink file lists no downloadable file".into()));
    }
    Ok(files)
}

fn finish(mut d: FileDraft) -> Option<MetalinkFile> {
    let name = crate::filename::sanitize_filename(&d.name)?;
    d.urls.retain(|(u, _)| {
        url::Url::parse(u).is_ok_and(|p| matches!(p.scheme(), "http" | "https") && p.host_str().is_some())
    });
    d.urls.sort_by_key(|(_, rank)| *rank); // stable: document order breaks ties
    let mut urls: Vec<String> = Vec::new();
    for (u, _) in d.urls {
        if !urls.contains(&u) {
            urls.push(u);
        }
    }
    if urls.is_empty() {
        return None;
    }
    // Strongest valid hash.
    let checksum = [ChecksumAlgorithm::Sha256, ChecksumAlgorithm::Sha1, ChecksumAlgorithm::Md5]
        .into_iter()
        .find_map(|alg| {
            d.hashes
                .iter()
                .filter(|(a, _)| *a == alg)
                .find_map(|(_, hex)| Checksum::parse(hex, Some(alg)).ok())
        });
    Some(MetalinkFile { name, size: d.size, checksum, urls })
}

impl FDownlyCore {
    /// Add one download per file in a Metalink document: the best URL is
    /// the primary, the others are mirrors, the hash is the checksum.
    pub async fn import_metalink(
        &self,
        xml: &str,
        destination: PathBuf,
        queue_id: Uuid,
        start: bool,
    ) -> Result<Vec<Download>, FDownlyError> {
        let files = parse_metalink(xml)?;
        let db = self.download_manager.db();
        let mut added = Vec::with_capacity(files.len());
        for f in files {
            let mut download = self.add_download(&f.urls[0], destination.clone(), queue_id, None, None, false).await?;
            download.filename = self.unique_filename(&download.destination, &f.name, Some(download.id)).await;
            download.size = f.size;
            db.upsert_download(&download).await?;
            if let Some(checksum) = &f.checksum {
                db.set_checksum(download.id, Some(checksum)).await?;
                download.checksum = Some(checksum.clone());
            }
            self.emit(fdownly_types::CoreEvent::DownloadUpdated { download: download.clone() });
            if f.urls.len() > 1 {
                self.add_mirrors(download.id, f.urls[1..].to_vec()).await?;
            }
            if start {
                self.resume_download(download.id).await?;
            }
            added.push(download);
        }
        Ok(added)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    #[test]
    fn entities_in_links() {
        let xml = r#"<metalink><file name="a.bin">
            <url priority="1"> https://a.example/f?a=1&amp;b=2&#38;c=3 </url>
            <url priority="2"><![CDATA[https://b.example/f?a=1&b=2]]></url>
            <url priority="3">https://c.example/f?a=1&b=2</url>
        </file></metalink>"#;
        assert_eq!(
            parse_metalink(xml).unwrap()[0].urls,
            ["https://a.example/f?a=1&b=2&c=3", "https://b.example/f?a=1&b=2", "https://c.example/f?a=1&b=2"]
        );
    }

    #[test]
    fn metalink_4() {
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<metalink xmlns="urn:ietf:params:xml:ns:metalink">
  <file name="example.iso">
    <size>14471447</size>
    <hash type="md5">d41d8cd98f00b204e9800998ecf8427e</hash>
    <hash type="sha-256">{SHA256}</hash>
    <pieces length="262144" type="sha-1"><hash>da39a3ee5e6b4b0d3255bfef95601890afd80709</hash></pieces>
    <url location="de" priority="2">https://b.example/example.iso</url>
    <url location="us" priority="1">http://a.example/example.iso</url>
    <url priority="3">ftp://c.example/example.iso</url>
    <metaurl mediatype="torrent" priority="1">https://a.example/example.torrent</metaurl>
  </file>
  <file name="../../evil.sh">
    <url>https://a.example/evil.sh</url>
  </file>
  <file name="no-urls.bin"><url>ftp://only.example/x</url></file>
</metalink>"#
        );
        let files = parse_metalink(&xml).unwrap();
        assert_eq!(files.len(), 2);
        let f = &files[0];
        assert_eq!(f.name, "example.iso");
        assert_eq!(f.size, Some(14471447));
        assert_eq!(f.urls, vec!["http://a.example/example.iso", "https://b.example/example.iso"]);
        let c = f.checksum.as_ref().unwrap();
        assert_eq!((c.algorithm, c.expected.as_str()), (ChecksumAlgorithm::Sha256, SHA256));
        assert_eq!(files[1].name, "evil.sh", "no directories");
        assert!(files[1].checksum.is_none());
    }

    #[test]
    fn metalink_3() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<metalink version="3.0" xmlns="http://www.metalinker.org/">
  <files>
    <file name="tool.zip">
      <size>1000</size>
      <verification>
        <hash type="sha1">da39a3ee5e6b4b0d3255bfef95601890afd80709</hash>
        <pieces length="100" type="sha1"><hash piece="0">0000000000000000000000000000000000000000</hash></pieces>
      </verification>
      <resources>
        <url type="http" preference="10">http://slow.example/tool.zip</url>
        <url type="bittorrent" preference="100">http://t.example/tool.torrent.not-http-type</url>
        <url type="https" preference="90">https://fast.example/tool.zip</url>
      </resources>
    </file>
  </files>
</metalink>"#;
        let files = parse_metalink(xml).unwrap();
        let f = &files[0];
        assert_eq!(f.urls, vec!["https://fast.example/tool.zip", "http://slow.example/tool.zip"], "by preference, no torrent");
        assert_eq!(f.checksum.as_ref().unwrap().algorithm, ChecksumAlgorithm::Sha1);
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_metalink("not xml at all <<<").is_err());
        assert!(parse_metalink("<metalink/>").is_err());
        assert!(parse_metalink(r#"<metalink><file name="x"><hash type="sha-256">zz</hash><url>https://a/x</url></file></metalink>"#)
            .unwrap()[0]
            .checksum
            .is_none());
    }

    #[tokio::test]
    async fn import_creates_verified_download_with_mirrors() {
        let dir = std::env::temp_dir().join(format!("fdownly-metalink-{}", Uuid::new_v4()));
        let core = FDownlyCore::new(dir.join("data")).await.unwrap();
        let xml = format!(
            r#"<metalink xmlns="urn:ietf:params:xml:ns:metalink"><file name="disk.img">
<size>1234</size><hash type="sha-256">{SHA256}</hash>
<url priority="1">https://a.example/disk.img</url><url priority="2">https://b.example/disk.img</url>
</file></metalink>"#
        );
        let added = core.import_metalink(&xml, dir.join("out"), Uuid::nil(), false).await.unwrap();
        assert_eq!(added.len(), 1);
        let d = core.get_download(added[0].id).await.unwrap();
        assert_eq!((d.filename.as_str(), d.size, d.url.as_str()), ("disk.img", Some(1234), "https://a.example/disk.img"));
        assert_eq!(d.checksum.unwrap().expected, SHA256);
        let set = core.get_mirrors(d.id).await.unwrap();
        assert_eq!(set.mirrors.iter().map(|m| m.url.as_str()).collect::<Vec<_>>(), vec!["https://b.example/disk.img"]);
        drop(core);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
