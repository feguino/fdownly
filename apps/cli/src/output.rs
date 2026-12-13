//! Output formatting utilities

use fdownly_core::download_without_secrets;
use fdownly_types::Download;

/// Downloads as JSON, without cookies or sign-ins.
pub fn downloads_json(downloads: &[Download]) -> serde_json::Result<String> {
    let safe: Vec<Download> = downloads.iter().map(download_without_secrets).collect();
    serde_json::to_string_pretty(&safe)
}

pub fn download_json(download: &Download) -> serde_json::Result<String> {
    serde_json::to_string_pretty(&download_without_secrets(download))
}

/// At most `max` characters, ending in "..." when cut.
pub fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let cut: String = text.chars().take(max.saturating_sub(3)).collect();
    format!("{cut}...")
}

pub fn format_speed(bytes_per_sec: u64) -> String {
    format!("{}/s", human_bytes::human_bytes(bytes_per_sec as f64))
}

pub fn format_eta(seconds: u64) -> String {
    let (hours, minutes, secs) = (seconds / 3600, (seconds % 3600) / 60, seconds % 60);
    if hours > 0 {
        format!("{hours}h {minutes}m")
    } else if minutes > 0 {
        format!("{minutes}m {secs}s")
    } else {
        format!("{secs}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortens_by_characters_not_bytes() {
        assert_eq!(shorten("файл.zip", 8), "файл.zip");
        assert_eq!(shorten("длинное-имя.zip", 8), "длинн...");
    }
}
