//! Opt-in clipboard monitoring (DL-011).
//!
//! When the user turns it on, a background thread reads the clipboard text
//! about once a second. Only http(s)/ftp links whose path ends in a file name
//! leave this module, as a `clipboard-links` event to the Link Collector.
//! Nothing else is kept, logged or sent anywhere; text already on the
//! clipboard when watching starts is ignored.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const POLL: Duration = Duration::from_millis(1000);
/// Larger clipboard texts are skipped (not links someone copied).
const MAX_TEXT: usize = 64 * 1024;
const MAX_LINKS: usize = 100;
const MAX_URL: usize = 4096;

#[derive(Default)]
pub struct ClipboardWatch {
    enabled: AtomicBool,
    /// Hash of the last text seen, so a change is reported once.
    last: Mutex<Option<u64>>,
    started: AtomicBool,
}

fn hash(text: &str) -> u64 {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

fn read_text() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

impl ClipboardWatch {
    /// Turn watching on or off. Turning it on remembers what is on the
    /// clipboard now, so only later copies count.
    pub fn set_enabled(self: &Arc<Self>, app: &AppHandle, on: bool) {
        if on {
            *self.last.lock().unwrap_or_else(|e| e.into_inner()) = read_text().map(|t| hash(&t));
        }
        self.enabled.store(on, Ordering::SeqCst);
        if on && !self.started.swap(true, Ordering::SeqCst) {
            let watch = self.clone();
            let app = app.clone();
            std::thread::Builder::new()
                .name("clipboard-watch".into())
                .spawn(move || watch.run(app))
                .ok();
        }
    }

    fn run(&self, app: AppHandle) {
        loop {
            std::thread::sleep(POLL);
            if !self.enabled.load(Ordering::SeqCst) {
                continue;
            }
            let Some(text) = read_text() else { continue };
            let h = hash(&text);
            {
                let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
                if *last == Some(h) {
                    continue;
                }
                *last = Some(h);
            }
            let links = file_links(&text);
            if !links.is_empty() {
                let _ = app.emit("clipboard-links", links);
            }
        }
    }
}

/// Web pages and scripts, not files to download.
const PAGE_EXTENSIONS: &[&str] = &["html", "htm", "xhtml", "shtml", "php", "asp", "aspx", "jsp", "cgi", "pl"];

/// http(s)/ftp links in `text` whose last path segment looks like a file
/// name (`name.ext`, extension 1–8 letters or digits, not a page).
pub fn file_links(text: &str) -> Vec<String> {
    if text.len() > MAX_TEXT {
        return Vec::new();
    }
    let mut out: Vec<String> = Vec::new();
    for word in text.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>')) {
        let candidate = word.trim_end_matches(|c: char| matches!(c, ')' | ',' | '.' | ';' | ':' | '!' | '?' | ']'));
        let lower = candidate.to_ascii_lowercase();
        if !(lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("ftp://")) {
            continue;
        }
        if candidate.len() > MAX_URL {
            continue;
        }
        let Ok(url) = url::Url::parse(candidate) else { continue };
        if url.host_str().is_none() {
            continue;
        }
        let last = url.path_segments().and_then(|mut s| s.next_back()).unwrap_or("");
        let Some((stem, ext)) = last.rsplit_once('.') else { continue };
        let ext = ext.to_ascii_lowercase();
        let looks_like_file = !stem.is_empty()
            && (1..=8).contains(&ext.len())
            && ext.chars().all(|c| c.is_ascii_alphanumeric())
            && !PAGE_EXTENSIONS.contains(&ext.as_str());
        if looks_like_file && !out.iter().any(|u| u == candidate) {
            out.push(candidate.to_string());
            if out.len() >= MAX_LINKS {
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_file_links_are_picked() {
        let text = "See https://example.com/ and https://example.com/page.html,\n\
                    get https://cdn.example.com/files/app-1.2.zip. Also ftp://mirror.example/pub/disk.iso\n\
                    and https://example.com/download?id=5 or https://example.com/v1.2/ and mailto:a@b.c\n\
                    dup https://cdn.example.com/files/app-1.2.zip";
        assert_eq!(
            file_links(text),
            vec!["https://cdn.example.com/files/app-1.2.zip", "ftp://mirror.example/pub/disk.iso"]
        );
    }

    #[test]
    fn plain_text_and_huge_text_give_nothing() {
        assert!(file_links("my password is hunter2.secret").is_empty());
        assert!(file_links("C:\\Users\\me\\file.zip").is_empty());
        let huge = format!("https://a.example/x.zip {}", "a".repeat(MAX_TEXT));
        assert!(file_links(&huge).is_empty());
    }
}
