//! Testing a mirror with a ranged GET (docs/multi-mirror.md §2).

use super::segment_worker::parse_content_range;
use fdownly_types::MirrorValidation;
use super::SiteClient;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirrorProbe {
    pub validation: MirrorValidation,
    pub size: Option<u64>,
    pub error: Option<String>,
}

impl MirrorProbe {
    fn new(validation: MirrorValidation, size: Option<u64>, error: Option<String>) -> Self {
        Self { validation, size, error }
    }
}

/// Ask for the first byte. `expected_size` is the download's size when
/// known; `cookies`/`credentials` only when the mirror shares the primary's
/// origin (the caller decides).
pub async fn probe_mirror(
    client: &SiteClient,
    url: &str,
    expected_size: Option<u64>,
    cookies: Option<&str>,
    credentials: Option<&(String, String)>,
) -> MirrorProbe {
    match url::Url::parse(url) {
        Ok(u) if matches!(u.scheme(), "http" | "https") => {}
        _ => return MirrorProbe::new(MirrorValidation::Failed, None, Some("not an http(s) URL".into())),
    }
    let mut request = client
        .get(url)
        .header(reqwest::header::RANGE, "bytes=0-0")
        .header(reqwest::header::ACCEPT_ENCODING, "identity");
    if let Some(c) = cookies {
        request = request.header(reqwest::header::COOKIE, c);
    }
    if let Some((user, pass)) = credentials {
        request = request.basic_auth(user, Some(pass));
    }
    let response = match tokio::time::timeout(std::time::Duration::from_secs(20), request.send()).await {
        Ok(Ok(r)) => r,
        Ok(Err(e)) => return MirrorProbe::new(MirrorValidation::Unreachable, None, Some(e.to_string())),
        Err(_) => return MirrorProbe::new(MirrorValidation::Unreachable, None, Some("timed out".into())),
    };
    let status = response.status().as_u16();
    let header = |name| response.headers().get(name).and_then(|v: &reqwest::header::HeaderValue| v.to_str().ok());
    let mismatch = |size: u64| {
        expected_size
            .filter(|&e| e != size)
            .map(|e| format!("size is {size} bytes, the download's is {e}"))
    };
    match status {
        206 => {
            let range = header(reqwest::header::CONTENT_RANGE).unwrap_or("").to_string();
            match parse_content_range(&range) {
                Some((0, _, Some(total))) => match mismatch(total) {
                    Some(why) => MirrorProbe::new(MirrorValidation::Incompatible, Some(total), Some(why)),
                    None => MirrorProbe::new(MirrorValidation::Compatible, Some(total), None),
                },
                // No total: ranges work but the size cannot be compared.
                Some((0, _, None)) if expected_size.is_none() => {
                    MirrorProbe::new(MirrorValidation::Compatible, None, None)
                }
                _ => MirrorProbe::new(
                    MirrorValidation::Incompatible,
                    None,
                    Some(format!("unexpected Content-Range {range:?}")),
                ),
            }
        }
        200 => {
            let length = header(reqwest::header::CONTENT_LENGTH).and_then(|v| v.parse::<u64>().ok());
            match length.and_then(mismatch) {
                Some(why) => MirrorProbe::new(MirrorValidation::Incompatible, length, Some(why)),
                None => MirrorProbe::new(
                    MirrorValidation::NoRanges,
                    length,
                    Some("the server ignores byte ranges".into()),
                ),
            }
        }
        408 | 429 => MirrorProbe::new(MirrorValidation::Unreachable, None, Some(format!("HTTP {status}"))),
        s if s >= 500 => MirrorProbe::new(MirrorValidation::Unreachable, None, Some(format!("HTTP {status}"))),
        _ => MirrorProbe::new(MirrorValidation::Failed, None, Some(format!("HTTP {status}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_server::{pattern, ServerConfig, TestServer};

    async fn probe(cfg: ServerConfig, expected: Option<u64>) -> MirrorProbe {
        let server = TestServer::start(cfg).await;
        probe_mirror(&reqwest::Client::new().into(), &server.url, expected, None, None).await
    }

    #[tokio::test]
    async fn classifies_mirrors() {
        let body = pattern(5000);
        let ok = probe(ServerConfig::new(body.clone()), Some(5000)).await;
        assert_eq!((ok.validation, ok.size), (MirrorValidation::Compatible, Some(5000)));

        let other = probe(ServerConfig::new(pattern(4000)), Some(5000)).await;
        assert_eq!(other.validation, MirrorValidation::Incompatible);

        let mut no_ranges = ServerConfig::new(body.clone());
        no_ranges.honor_ranges = false;
        assert_eq!(probe(no_ranges, Some(5000)).await.validation, MirrorValidation::NoRanges);

        let mut busy = ServerConfig::new(body.clone());
        busy.fail_statuses = vec![503];
        assert_eq!(probe(busy, Some(5000)).await.validation, MirrorValidation::Unreachable);

        let mut gone = ServerConfig::new(body);
        gone.fail_statuses = vec![404];
        assert_eq!(probe(gone, Some(5000)).await.validation, MirrorValidation::Failed);

        let bad = probe_mirror(&reqwest::Client::new().into(), "ftp://x/y", None, None, None).await;
        assert_eq!(bad.validation, MirrorValidation::Failed);
    }
}
