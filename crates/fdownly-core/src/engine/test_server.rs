//! A tiny HTTP/1.1 server for engine tests.
//!
//! It misbehaves on purpose: ignore `Range`, lie about `Content-Length`, cut
//! the connection mid-body, answer 503 with `Retry-After`, or change the file
//! between requests. Every request is logged so tests can check what the
//! engine asked for.

use std::sync::{Arc, Mutex};
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[derive(Clone, Debug)]
pub struct ServerConfig {
    pub body: Vec<u8>,
    /// Send `Accept-Ranges: bytes`.
    pub advertise_ranges: bool,
    /// Answer `Range` with 206. When false, every GET gets 200 + full body.
    pub honor_ranges: bool,
    /// Claim this `Content-Length` (HEAD and GET) whatever is sent.
    pub claimed_length: Option<u64>,
    /// Cut the connection after this many body bytes, for the first
    /// `cut_times` GETs that carry a body.
    pub cut_after: Option<u64>,
    pub cut_times: usize,
    /// Answer the first GETs with these statuses (e.g. 503), then normally.
    pub fail_statuses: Vec<u16>,
    pub retry_after_secs: Option<u64>,
    /// Answer every HEAD with this status.
    pub head_status: Option<u16>,
    /// Answer every POST with this JSON, `URL` standing for the file's address.
    pub post_answers: Vec<String>,
    /// Answer a GET whose address contains the first text with the second, as
    /// a web page (`URL` as above).
    pub pages: Vec<(&'static str, String)>,
    /// Without this cookie every request gets a sign-in page.
    pub login_cookie: Option<&'static str>,
    /// Answer every HEAD with a web page.
    pub head_page: bool,
    /// Wait before answering HEAD.
    pub head_delay_ms: u64,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    /// Pause between body chunks, to keep a transfer in flight.
    pub chunk_delay_ms: u64,
    /// Send every request to this address.
    pub redirect: Option<String>,
}

impl ServerConfig {
    pub fn new(body: Vec<u8>) -> Self {
        Self {
            body,
            advertise_ranges: true,
            honor_ranges: true,
            claimed_length: None,
            cut_after: None,
            cut_times: 0,
            fail_statuses: Vec::new(),
            retry_after_secs: None,
            head_status: None,
            post_answers: Vec::new(),
            pages: Vec::new(),
            login_cookie: None,
            head_page: false,
            head_delay_ms: 0,
            etag: None,
            last_modified: None,
            chunk_delay_ms: 0,
            redirect: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct LoggedRequest {
    pub method: String,
    pub path: String,
    pub range: Option<String>,
    pub if_range: Option<String>,
    pub at: Instant,
    pub host: String,
    pub authorization: Option<String>,
    pub proxy_authorization: Option<String>,
    pub cookie: Option<String>,
    pub referer: Option<String>,
    pub user_agent: Option<String>,
    pub x_key: Option<String>,
}

#[derive(Clone)]
pub struct TestServer {
    pub url: String,
    pub config: Arc<Mutex<ServerConfig>>,
    pub log: Arc<Mutex<Vec<LoggedRequest>>>,
    /// Most connections open at once, to check per-host limits.
    pub peak_connections: Arc<Mutex<(usize, usize)>>,
}

impl TestServer {
    pub async fn start(config: ServerConfig) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = Self {
            url: format!("http://127.0.0.1:{}/file.bin", addr.port()),
            config: Arc::new(Mutex::new(config)),
            log: Arc::new(Mutex::new(Vec::new())),
            peak_connections: Arc::new(Mutex::new((0, 0))),
        };
        let s = server.clone();
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else { break };
                let s = s.clone();
                tokio::spawn(async move {
                    {
                        let mut p = s.peak_connections.lock().unwrap();
                        p.0 += 1;
                        p.1 = p.1.max(p.0);
                    }
                    let _ = s.handle(stream).await;
                    s.peak_connections.lock().unwrap().0 -= 1;
                });
            }
        });
        server
    }

    pub fn requests(&self) -> Vec<LoggedRequest> {
        self.log.lock().unwrap().clone()
    }

    pub fn gets(&self) -> Vec<LoggedRequest> {
        self.requests().into_iter().filter(|r| r.method == "GET").collect()
    }

    async fn handle(&self, mut stream: TcpStream) -> std::io::Result<()> {
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            if stream.read(&mut byte).await? == 0 {
                return Ok(());
            }
            head.push(byte[0]);
            if head.len() > 64 * 1024 {
                return Ok(());
            }
        }
        let text = String::from_utf8_lossy(&head).to_string();
        let mut lines = text.split("\r\n");
        let mut first = lines.next().unwrap_or("").split(' ');
        let method = first.next().unwrap_or("").to_string();
        let path = first.next().unwrap_or("").to_string();
        let header = |name: &str| {
            text.split("\r\n").skip(1).find_map(|l| {
                let (k, v) = l.split_once(':')?;
                k.trim().eq_ignore_ascii_case(name).then(|| v.trim().to_string())
            })
        };
        let range = header("range");
        let if_range = header("if-range");
        self.log.lock().unwrap().push(LoggedRequest {
            method: method.clone(),
            path: path.clone(),
            range: range.clone(),
            if_range: if_range.clone(),
            at: Instant::now(),
            host: header("host").unwrap_or_default(),
            authorization: header("authorization"),
            proxy_authorization: header("proxy-authorization"),
            cookie: header("cookie"),
            referer: header("referer"),
            user_agent: header("user-agent"),
            x_key: header("x-key"),
        });

        let mut cfg = self.config.lock().unwrap().clone();
        let total = cfg.body.len() as u64;

        if let Some(target) = &cfg.redirect {
            let resp = format!("HTTP/1.1 302 Found\r\nLocation: {target}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            return stream.write_all(resp.as_bytes()).await;
        }

        let signed_out = cfg.login_cookie.is_some_and(|c| header("cookie").as_deref() != Some(c));
        if signed_out || (cfg.head_page && method == "HEAD") {
            let page = "<html>Sign in</html>";
            let mut resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                page.len()
            );
            if method != "HEAD" {
                resp.push_str(page);
            }
            return stream.write_all(resp.as_bytes()).await;
        }

        let page = cfg.pages.iter().find(|(part, _)| method == "GET" && path.contains(part));
        if let Some((_, page)) = page {
            let page = page.replace("URL", &self.url);
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                page.len()
            );
            return stream.write_all(resp.as_bytes()).await;
        }
        if method == "POST" {
            let mut sent = vec![0u8; header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0)];
            stream.read_exact(&mut sent).await?;
            // The last answer is repeated.
            let mut shared = self.config.lock().unwrap().post_answers.clone();
            let answer = shared.remove(0).replace("URL", &self.url);
            if !shared.is_empty() {
                self.config.lock().unwrap().post_answers = shared;
            }
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                answer.len()
            );
            return stream.write_all(resp.as_bytes()).await;
        }

        if method == "GET" && !cfg.fail_statuses.is_empty() {
            let status = self.config.lock().unwrap().fail_statuses.remove(0);
            let mut resp = format!("HTTP/1.1 {status} Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n");
            if let Some(secs) = cfg.retry_after_secs {
                resp.push_str(&format!("Retry-After: {secs}\r\n"));
            }
            resp.push_str("\r\n");
            stream.write_all(resp.as_bytes()).await?;
            return Ok(());
        }

        if method == "HEAD" {
            tokio::time::sleep(std::time::Duration::from_millis(cfg.head_delay_ms)).await;
        }
        if let Some(status) = cfg.head_status.filter(|_| method == "HEAD") {
            let resp = format!("HTTP/1.1 {status} Refused\r\nContent-Type: text/html\r\nContent-Length: 99\r\nConnection: close\r\n\r\n");
            return stream.write_all(resp.as_bytes()).await;
        }

        let mut validators = String::new();
        if let Some(etag) = &cfg.etag {
            validators.push_str(&format!("ETag: {etag}\r\n"));
        }
        if let Some(lm) = &cfg.last_modified {
            validators.push_str(&format!("Last-Modified: {lm}\r\n"));
        }
        let accept = if cfg.advertise_ranges { "Accept-Ranges: bytes\r\n" } else { "" };

        // If-Range: serve the range only if the validator still matches.
        let validator_ok = match &if_range {
            None => true,
            Some(v) => Some(v) == cfg.etag.as_ref() || Some(v) == cfg.last_modified.as_ref(),
        };

        let parsed = range.as_deref().and_then(|r| parse_range(r, total));
        let (status, slice, content_range) = match parsed {
            Some((start, end)) if cfg.honor_ranges && validator_ok => {
                if start >= total {
                    let resp = format!(
                        "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    );
                    stream.write_all(resp.as_bytes()).await?;
                    return Ok(());
                }
                (206, (start, end), Some(format!("bytes {start}-{end}/{total}")))
            }
            _ => (200, (0, total.saturating_sub(1)), None),
        };
        let body: &[u8] = if total == 0 { &[] } else { &cfg.body[slice.0 as usize..=slice.1 as usize] };
        let length = cfg.claimed_length.unwrap_or(body.len() as u64);

        let mut resp = format!(
            "HTTP/1.1 {status} {}\r\nContent-Length: {length}\r\n{accept}{validators}Connection: close\r\n",
            if status == 206 { "Partial Content" } else { "OK" }
        );
        if let Some(cr) = content_range {
            resp.push_str(&format!("Content-Range: {cr}\r\n"));
        }
        resp.push_str("\r\n");
        stream.write_all(resp.as_bytes()).await?;
        if method == "HEAD" {
            return Ok(());
        }

        let mut limit = body.len();
        if let Some(cut) = cfg.cut_after {
            if cfg.cut_times > 0 {
                let mut shared = self.config.lock().unwrap();
                shared.cut_times = shared.cut_times.saturating_sub(1);
                cfg.cut_times = 0;
                limit = limit.min(cut as usize);
            }
        }
        for (i, chunk) in body[..limit].chunks(16 * 1024).enumerate() {
            // Between chunks only: after the last one the client is done and may
            // open its next connection, so this one must not still be counted.
            if i > 0 && cfg.chunk_delay_ms > 0 {
                tokio::time::sleep(std::time::Duration::from_millis(cfg.chunk_delay_ms)).await;
            }
            stream.write_all(chunk).await?;
        }
        stream.flush().await?;
        Ok(())
    }
}

/// `bytes=a-b`, `bytes=a-` or `bytes=-n` → inclusive (start, end).
fn parse_range(header: &str, total: u64) -> Option<(u64, u64)> {
    let spec = header.strip_prefix("bytes=")?;
    let (a, b) = spec.split_once('-')?;
    if a.is_empty() {
        let n: u64 = b.parse().ok()?;
        return Some((total.saturating_sub(n), total.saturating_sub(1)));
    }
    let start: u64 = a.parse().ok()?;
    let end = if b.is_empty() { total.saturating_sub(1) } else { b.parse::<u64>().ok()?.min(total.saturating_sub(1)) };
    Some((start, end))
}

/// Deterministic, non-repeating test content.
pub fn pattern(len: usize) -> Vec<u8> {
    let mut x: u32 = 0x9E37_79B9;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect()
}
