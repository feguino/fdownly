//! Shared types for FDownly
//!
//! This crate contains all the shared data structures used across
//! the desktop app, CLI, and core library.

use chrono::{DateTime, NaiveTime, Utc, Weekday};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

// ============================================================================
// Download Types
// ============================================================================

/// Represents a single download task
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Download {
    pub id: Uuid,
    pub url: String,
    pub final_url: Option<String>,
    pub filename: String,
    pub destination: PathBuf,
    pub size: Option<u64>,
    pub downloaded: u64,
    pub status: DownloadStatus,
    pub segments: Vec<Segment>,
    pub queue_id: Uuid,
    pub category_id: Option<Uuid>,
    pub color: Option<String>,
    pub error: Option<String>,
    pub speed_limit: Option<u64>,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    /// Number of retry attempts made for this download
    #[serde(default)]
    pub retry_count: u32,
    /// Optional browser cookies for session-authenticated downloads
    /// Format: "name1=value1; name2=value2" (standard HTTP Cookie header format)
    #[serde(default)]
    pub cookies: Option<String>,
    #[serde(default)]
    pub referrer: Option<String>,
    /// Signed companion track, private to the download engine.
    #[serde(skip)]
    pub social_audio: Option<String>,
    /// What FFmpeg makes of the finished file: "mp3-320" or "opus".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_convert: Option<String>,
    /// The page a video comes from. While `url` is still that page, the
    /// media links are looked up when the download starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub social_request: Option<VideoRequest>,
    /// A live stream, recorded until it ends or is stopped.
    #[serde(default)]
    pub live: bool,
    /// Expected hash and the result of checking it (DL-004). `None`: no
    /// hash was given, shown as "Not checked".
    #[serde(default)]
    pub checksum: Option<Checksum>,
    /// Set for BitTorrent downloads (magnet links and .torrent files).
    /// `url` then holds the magnet link, `filename` the torrent's name (a
    /// folder for multi-file torrents) and `size` the selected files' total.
    #[serde(default)]
    pub torrent: Option<TorrentInfo>,
}

/// A video page and what to take from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoRequest {
    pub page: String,
    /// "best", a height like "1080" (or the nearest below), "m4a", "mp3-320",
    /// or the id of one of the page's formats.
    pub quality: String,
}

/// A torrent download's details.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TorrentInfo {
    /// Info hash, 40 lowercase hex characters.
    pub info_hash: String,
    pub name: String,
    pub files: Vec<TorrentFile>,
    /// Bytes uploaded to other peers, over all sessions.
    #[serde(default)]
    pub uploaded: u64,
    /// Finished and still uploading, until `uploaded` reaches the seed ratio.
    #[serde(default)]
    pub seeding: bool,
    /// Finished, waiting for a free sharing slot (Settings > Torrents >
    /// max torrents sharing at once). Starts sharing when one frees up.
    #[serde(default)]
    pub share_queued: bool,
    /// Connected peers (live only, not saved).
    #[serde(default)]
    pub peers: u32,
    /// Upload speed in bytes per second (live only, not saved).
    #[serde(default)]
    pub upload_speed: u64,
    /// The name a single-file torrent's file has on disk when the user gave it
    /// another than the torrent's. `None`: the torrent's own name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
}

impl TorrentInfo {
    /// Uploaded divided by the selected files' size.
    pub fn ratio(&self) -> f64 {
        let size: u64 = self.files.iter().filter(|f| f.selected).map(|f| f.size).sum();
        if size == 0 { 0.0 } else { self.uploaded as f64 / size as f64 }
    }
}

/// One file in a torrent. Padding files are left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TorrentFile {
    /// Index in the torrent (what librqbit's file selection uses).
    pub index: usize,
    /// Path inside the torrent, `/`-separated.
    pub path: String,
    pub size: u64,
    pub selected: bool,
    #[serde(default)]
    pub downloaded: u64,
}

/// What a magnet link or .torrent file contains, shown before adding it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TorrentPreview {
    pub info_hash: String,
    pub name: String,
    pub total_size: u64,
    pub files: Vec<TorrentFile>,
}

/// Another URL for the same file (issue #23, docs/multi-mirror.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadMirror {
    pub id: Uuid,
    pub download_id: Uuid,
    pub url: String,
    pub enabled: bool,
    /// Lower is tried first.
    pub priority: i32,
    /// Connections to this mirror; `None` = the download's segment count.
    #[serde(default)]
    pub max_connections: Option<u32>,
    pub validation: MirrorValidation,
    /// Size the mirror reported when tested.
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub checked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// Result of testing a mirror with a ranged request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MirrorValidation {
    /// Not tested yet.
    Pending,
    /// Honors ranges and has the download's size.
    Compatible,
    /// Sends the whole file: usable only to restart from the beginning.
    NoRanges,
    /// A different size: a different file.
    Incompatible,
    /// 4xx (missing, forbidden, expired link).
    Failed,
    /// Network error, 5xx or rate-limited: tested again on the next start.
    Unreachable,
}

impl MirrorValidation {
    /// Can supply byte ranges of the file.
    pub fn serves_ranges(self) -> bool {
        matches!(self, Self::Compatible)
    }

    /// Worth trying for a whole-file restart.
    pub fn usable(self) -> bool {
        matches!(self, Self::Compatible | Self::NoRanges | Self::Pending | Self::Unreachable)
    }
}

/// How a download uses its mirrors.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MirrorStrategy {
    /// All usable sources at once; faster ones take more segments.
    #[default]
    Adaptive,
    /// The primary URL only; mirrors (by priority) when it fails.
    Failover,
}

/// A download's mirrors and how they are used.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MirrorSet {
    pub strategy: MirrorStrategy,
    pub mirrors: Vec<DownloadMirror>,
    /// Unverified download that failed over: the mirror now in use.
    #[serde(default)]
    pub active_source: Option<Uuid>,
}

/// Live activity of one source of a running download.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceActivity {
    /// `None` = the primary URL.
    pub mirror_id: Option<Uuid>,
    pub state: SourceState,
    pub active_connections: u32,
    /// Bytes per second, smoothed.
    pub speed: u64,
    pub segments_completed: u32,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceState {
    /// Usable, nothing running on it right now.
    Idle,
    Active,
    /// Backing off after an error.
    Waiting,
    /// Not used for the rest of this run.
    Out,
}

/// Hash algorithms accepted for checksum verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChecksumAlgorithm {
    Sha256,
    Sha1,
    Md5,
}

impl ChecksumAlgorithm {
    /// Length of the digest in hex characters.
    pub fn hex_len(self) -> usize {
        match self {
            Self::Sha256 => 64,
            Self::Sha1 => 40,
            Self::Md5 => 32,
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().replace(['-', '_'], "").as_str() {
            "sha256" => Some(Self::Sha256),
            "sha1" => Some(Self::Sha1),
            "md5" => Some(Self::Md5),
            _ => None,
        }
    }

    /// The algorithm whose digest has this many hex characters.
    pub fn from_hex_len(len: usize) -> Option<Self> {
        [Self::Sha256, Self::Sha1, Self::Md5].into_iter().find(|a| a.hex_len() == len)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChecksumStatus {
    /// Waiting for the download to finish.
    Pending,
    Verifying,
    Verified,
    Mismatch,
    /// The file could not be read.
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checksum {
    pub algorithm: ChecksumAlgorithm,
    /// Lowercase hex.
    pub expected: String,
    pub status: ChecksumStatus,
    /// The file's hash, once computed.
    #[serde(default)]
    pub actual: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub checked_at: Option<DateTime<Utc>>,
}

impl Checksum {
    /// Parse what a user pastes: `hex`, `sha256:hex`, `SHA-256 hex`, or
    /// `hex  filename` (sha256sum output). Without a name the algorithm comes
    /// from the length; with `algorithm` given it must agree.
    pub fn parse(text: &str, algorithm: Option<ChecksumAlgorithm>) -> Result<Self, String> {
        let text = text.trim();
        let (named, rest) = match text.split_once([':', ' ', '=']) {
            Some((name, rest)) if ChecksumAlgorithm::from_name(name).is_some() => {
                (ChecksumAlgorithm::from_name(name), rest.trim())
            }
            _ => (None, text),
        };
        let hex = rest.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
        if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("not a hexadecimal hash".into());
        }
        let algorithm = match (algorithm.or(named), ChecksumAlgorithm::from_hex_len(hex.len())) {
            (Some(a), _) if a.hex_len() == hex.len() => a,
            (Some(a), _) => return Err(format!("a {:?} hash has {} hex characters", a, a.hex_len())),
            (None, Some(a)) => a,
            (None, None) => return Err("expected 32 (MD5), 40 (SHA-1) or 64 (SHA-256) hex characters".into()),
        };
        Ok(Self {
            algorithm,
            expected: hex,
            status: ChecksumStatus::Pending,
            actual: None,
            error: None,
            checked_at: None,
        })
    }
}

impl Download {
    pub fn new(url: String, destination: PathBuf, queue_id: Uuid) -> Self {
        let filename = url
            .rsplit('/')
            .next()
            .unwrap_or("download")
            .to_string();

        Self {
            id: Uuid::new_v4(),
            url,
            final_url: None,
            filename,
            destination,
            size: None,
            downloaded: 0,
            status: DownloadStatus::Pending,
            segments: Vec::new(),
            queue_id,
            category_id: None,
            color: None,
            error: None,
            speed_limit: None,
            created_at: Utc::now(),
            completed_at: None,
            retry_count: 0,
            cookies: None,
            referrer: None,
            social_audio: None,
            audio_convert: None,
            social_request: None,
            live: false,
            checksum: None,
            torrent: None,
        }
    }

    pub fn progress(&self) -> f64 {
        match self.size {
            Some(size) if size > 0 => (self.downloaded as f64 / size as f64) * 100.0,
            _ => 0.0,
        }
    }
}

/// Status of a download
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadStatus {
    Pending,
    Downloading,
    Paused,
    Completed,
    Failed,
    Queued,
    Cancelled,
    Deleted,
}

/// A segment of a multi-part download
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Segment {
    pub index: u32,
    pub start: u64,
    pub end: u64,
    pub downloaded: u64,
    pub complete: bool,
}

impl Segment {
    pub fn new(index: u32, start: u64, end: u64) -> Self {
        Self {
            index,
            start,
            end,
            downloaded: 0,
            complete: false,
        }
    }

    /// Get the total size of this segment in bytes
    /// Returns u64::MAX for unknown size segments (where end = u64::MAX)
    pub fn size(&self) -> u64 {
        if self.end == u64::MAX {
            u64::MAX
        } else {
            self.end - self.start + 1
        }
    }

    /// Check if this is an unknown size segment
    pub fn is_unknown_size(&self) -> bool {
        self.end == u64::MAX
    }

    pub fn progress(&self) -> f64 {
        if self.end == u64::MAX {
            0.0 // Cannot calculate progress for unknown size
        } else {
            (self.downloaded as f64 / self.size() as f64) * 100.0
        }
    }
}

// ============================================================================
// Package Types
// ============================================================================

/// A logical collection of downloads sharing a destination and defaults.
///
/// Membership is logical only: assigning or removing a download never moves
/// files on disk. A download belongs to at most one package.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Package {
    pub id: Uuid,
    pub name: String,
    /// Parent folder for new members. `None` follows the default download path.
    pub parent_path: Option<PathBuf>,
    /// Whether new members go into `parent_path/folder_name`.
    pub create_subfolder: bool,
    /// Sanitized on-disk folder name; independent of the display name.
    pub folder_name: String,
    /// Default queue for new members. `None` = the app's default queue.
    pub default_queue_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Member download ids in display order.
    #[serde(default)]
    pub member_ids: Vec<Uuid>,
}

/// Fields for creating or editing a package. `None` leaves a field unchanged on update.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PackageOptions {
    pub name: Option<String>,
    /// `Some(None)` clears the parent path back to the default download path.
    #[serde(default, with = "double_option")]
    pub parent_path: Option<Option<PathBuf>>,
    pub create_subfolder: Option<bool>,
    pub folder_name: Option<String>,
    #[serde(default, with = "double_option")]
    pub default_queue_id: Option<Option<Uuid>>,
}

/// Distinguishes an absent field (`None`) from an explicit `null` (`Some(None)`).
mod double_option {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<T: Serialize, S: Serializer>(
        value: &Option<Option<T>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(inner) => inner.serialize(serializer),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Option<T>>, D::Error> {
        Option::<T>::deserialize(deserializer).map(Some)
    }
}

// ============================================================================
// Scheduling Types (priority + manual order)
// ============================================================================

/// Relative scheduler preference among eligible downloads in the same queue.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    Lowest,
    Low,
    #[default]
    Normal,
    High,
    Highest,
}

impl Priority {
    pub fn as_i64(self) -> i64 {
        match self {
            Priority::Lowest => -2,
            Priority::Low => -1,
            Priority::Normal => 0,
            Priority::High => 1,
            Priority::Highest => 2,
        }
    }

    pub fn from_i64(v: i64) -> Self {
        match v {
            i64::MIN..=-2 => Priority::Lowest,
            -1 => Priority::Low,
            0 => Priority::Normal,
            1 => Priority::High,
            _ => Priority::Highest,
        }
    }
}

/// Per-download scheduling metadata. Stored apart from the download row so
/// engine progress saves never overwrite it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadScheduling {
    pub download_id: Uuid,
    pub priority: Priority,
    /// Persisted manual position within its queue; `None` = after ranked items, by age.
    pub rank: Option<i64>,
}

// ============================================================================
// Archive Extraction Types (design.md §11)
// ============================================================================

/// Archive container format. Detection covers all of these; extraction
/// support depends on the backend (see `ArchiveSet::unsupported`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ArchiveFormat {
    #[serde(rename = "zip")]
    Zip,
    #[serde(rename = "7z")]
    SevenZip,
    #[serde(rename = "rar")]
    Rar,
    #[serde(rename = "tar")]
    Tar,
    #[serde(rename = "tar.gz")]
    TarGz,
    #[serde(rename = "tar.bz2")]
    TarBz2,
    #[serde(rename = "tar.xz")]
    TarXz,
    #[serde(rename = "tar.zst")]
    TarZst,
    /// A single gzip-compressed file (not a tarball).
    #[serde(rename = "gz")]
    Gz,
    #[serde(rename = "bz2")]
    Bz2,
    #[serde(rename = "xz")]
    Xz,
    #[serde(rename = "zst")]
    Zst,
}

impl ArchiveFormat {
    /// Stable short name, as serialized.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Zip => "zip",
            Self::SevenZip => "7z",
            Self::Rar => "rar",
            Self::Tar => "tar",
            Self::TarGz => "tar.gz",
            Self::TarBz2 => "tar.bz2",
            Self::TarXz => "tar.xz",
            Self::TarZst => "tar.zst",
            Self::Gz => "gz",
            Self::Bz2 => "bz2",
            Self::Xz => "xz",
            Self::Zst => "zst",
        }
    }
}

/// Why an archive set cannot be extracted by the built-in backend. Every
/// detected format is currently supported; kept so a future format can be
/// detected before it can be extracted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnsupportedReason {}

/// One volume of an archive set: a tracked download, a file found on disk, or both.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchivePart {
    pub filename: String,
    pub path: PathBuf,
    /// Volume number in extraction order (0 for single-file archives).
    pub index: u32,
    pub download_id: Option<Uuid>,
    /// Status of the tracked download, if any.
    pub download_status: Option<DownloadStatus>,
    /// The file exists on disk and the download (if any) is complete.
    pub ready: bool,
}

/// Derived state of an archive set before an extraction task exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchiveSetState {
    WaitingForParts,
    Ready,
    Unsupported,
}

/// A group of files that together form one archive (design.md §11.1).
/// Independent of packages: a package can hold several sets and plain files.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveSet {
    /// Stable identity: directory + base name + format.
    pub key: String,
    /// Display name (the base name without volume suffixes).
    pub name: String,
    pub format: ArchiveFormat,
    pub directory: PathBuf,
    pub multipart: bool,
    pub parts: Vec<ArchivePart>,
    /// Expected volume filenames that are neither tracked nor on disk.
    pub missing_parts: Vec<String>,
    pub state: ArchiveSetState,
    pub unsupported: Option<UnsupportedReason>,
    /// A password is held for this set in the current session (never the value).
    pub has_password: bool,
}

/// Where extracted files go (design.md §11.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtractDestinationMode {
    /// Next to the archive.
    Alongside,
    /// A folder named after the archive, next to it.
    #[default]
    Subfolder,
    /// The owning package's resolved folder (falls back to Subfolder).
    PackageFolder,
    /// `ExtractionPolicy::custom_destination`.
    Custom,
}

/// What to do when an extracted file already exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    /// Keep both: the new file gets a " (1)" style suffix.
    #[default]
    Rename,
    Skip,
    Overwrite,
    /// Pause and let the user decide per file (`ExtractionStatus::NeedsDecision`).
    Ask,
}

/// One file the archive would write over, with both sides for comparison.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractionConflict {
    /// Path relative to the extraction destination.
    pub path: String,
    pub existing_size: u64,
    pub existing_modified: Option<DateTime<Utc>>,
    pub existing_is_dir: bool,
    pub incoming_size: u64,
    pub incoming_modified: Option<DateTime<Utc>>,
    pub incoming_is_dir: bool,
}

/// Global extraction policy. Auto-extraction is off until the user opts in.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractionPolicy {
    #[serde(default)]
    pub auto_extract: bool,
    #[serde(default)]
    pub destination_mode: ExtractDestinationMode,
    #[serde(default)]
    pub custom_destination: Option<PathBuf>,
    #[serde(default)]
    pub conflict_policy: ConflictPolicy,
}

impl Default for ExtractionPolicy {
    fn default() -> Self {
        Self {
            auto_extract: false,
            destination_mode: ExtractDestinationMode::Subfolder,
            custom_destination: None,
            conflict_policy: ConflictPolicy::Rename,
        }
    }
}

/// Extraction task lifecycle (design.md §11.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtractionStatus {
    Queued,
    Extracting,
    /// Extracted to staging; waiting for the user to resolve file conflicts.
    NeedsDecision,
    NeedsPassword,
    Extracted,
    Failed,
    Cancelled,
}

impl ExtractionStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Extracting => "extracting",
            Self::NeedsDecision => "needs_decision",
            Self::NeedsPassword => "needs_password",
            Self::Extracted => "extracted",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "queued" => Self::Queued,
            "extracting" => Self::Extracting,
            "needs_decision" => Self::NeedsDecision,
            "needs_password" => Self::NeedsPassword,
            "extracted" => Self::Extracted,
            "cancelled" => Self::Cancelled,
            _ => Self::Failed,
        }
    }

    /// No worker owns the task and it will not run again without a user action.
    pub fn is_settled(&self) -> bool {
        matches!(self, Self::Extracted | Self::Failed | Self::Cancelled | Self::NeedsPassword)
    }
}

/// A persisted extraction job. Never contains a password.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractionTask {
    pub id: Uuid,
    pub archive_key: String,
    pub name: String,
    pub format: ArchiveFormat,
    pub package_id: Option<Uuid>,
    /// Volume paths in extraction order.
    pub part_paths: Vec<PathBuf>,
    pub destination: PathBuf,
    pub conflict_policy: ConflictPolicy,
    pub status: ExtractionStatus,
    pub total_bytes: Option<u64>,
    pub extracted_bytes: u64,
    pub total_entries: Option<u64>,
    pub extracted_entries: u64,
    /// Entries skipped for safety (links, unsafe paths) or by the conflict policy.
    pub skipped_entries: u64,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
}

// ============================================================================
// Queue Types
// ============================================================================

/// A download queue with scheduling and limits
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Queue {
    pub id: Uuid,
    pub name: String,
    pub color: String,
    pub icon: Option<String>,
    pub max_concurrent: u32,
    pub speed_limit: Option<u64>,
    /// Number of segments for downloads in this queue (None = use app settings)
    #[serde(default)]
    pub segment_count: Option<u32>,
    pub schedule: Option<Schedule>,
    pub post_action: PostAction,
    pub created_at: DateTime<Utc>,
}

/// The interface's navy, which the app draws as its primary colour.
pub const DEFAULT_QUEUE_COLOR: &str = "#132a3d";

impl Queue {
    pub fn new(name: String) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            color: DEFAULT_QUEUE_COLOR.to_string(),
            icon: None,
            max_concurrent: 2,
            speed_limit: None,
            segment_count: None,
            schedule: None,
            post_action: PostAction::None,
            created_at: Utc::now(),
        }
    }

    /// The default queue that always exists
    pub fn default_queue() -> Self {
        Self {
            id: Uuid::nil(),
            name: "Default".to_string(),
            color: DEFAULT_QUEUE_COLOR.to_string(),
            icon: None,
            max_concurrent: 4,
            speed_limit: None,
            segment_count: None,
            schedule: None,
            post_action: PostAction::None,
            created_at: Utc::now(),
        }
    }
}

/// Schedule for automatic queue start/stop
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Schedule {
    pub enabled: bool,
    pub start_time: Option<NaiveTime>,
    pub stop_time: Option<NaiveTime>,
    #[serde(with = "weekday_vec_serde")]
    pub days: Vec<Weekday>,
}

/// Custom serialization for Vec<Weekday> to/from lowercase string array
mod weekday_vec_serde {
    use chrono::Weekday;
    use serde::{self, Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(days: &[Weekday], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        use serde::ser::SerializeSeq;
        let mut seq = serializer.serialize_seq(Some(days.len()))?;
        for day in days {
            let day_str = match day {
                Weekday::Mon => "mon",
                Weekday::Tue => "tue",
                Weekday::Wed => "wed",
                Weekday::Thu => "thu",
                Weekday::Fri => "fri",
                Weekday::Sat => "sat",
                Weekday::Sun => "sun",
            };
            seq.serialize_element(day_str)?;
        }
        seq.end()
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Vec<Weekday>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let strings: Vec<String> = Vec::deserialize(deserializer)?;
        let mut days = Vec::with_capacity(strings.len());
        for s in strings {
            let day = match s.to_lowercase().as_str() {
                "mon" | "monday" => Weekday::Mon,
                "tue" | "tuesday" => Weekday::Tue,
                "wed" | "wednesday" => Weekday::Wed,
                "thu" | "thursday" => Weekday::Thu,
                "fri" | "friday" => Weekday::Fri,
                "sat" | "saturday" => Weekday::Sat,
                "sun" | "sunday" => Weekday::Sun,
                other => {
                    return Err(serde::de::Error::custom(format!(
                        "Invalid weekday: {}",
                        other
                    )))
                }
            };
            days.push(day);
        }
        Ok(days)
    }
}

/// Action to perform after queue completes
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PostAction {
    #[default]
    None,
    Shutdown,
    Sleep,
    Hibernate,
    Notify,
    /// Was written as "runcommand" up to 1.13.0.
    #[serde(rename = "run_command", alias = "runcommand")]
    RunCommand(String),
}

/// Options for creating/updating a queue
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QueueOptions {
    pub name: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub max_concurrent: Option<u32>,
    pub speed_limit: Option<u64>,
    pub segment_count: Option<u32>,
    pub schedule: Option<Schedule>,
    pub post_action: Option<PostAction>,
}

// ============================================================================
// Settings Types
// ============================================================================

/// Application settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub default_download_path: PathBuf,
    pub max_concurrent_downloads: u32,
    pub default_segments: u32,
    pub global_speed_limit: Option<u64>,
    pub theme: Theme,
    pub dev_mode: bool,
    pub minimize_to_tray: bool,
    pub start_on_boot: bool,
    /// When FDownly starts at sign-in, stay hidden in the tray instead of
    /// opening the window.
    #[serde(default = "default_true")]
    pub start_hidden: bool,
    /// Stop the computer from sleeping while a download is running.
    #[serde(default = "default_true")]
    pub keep_awake: bool,
    /// Also keep it awake when it runs on battery power.
    #[serde(default)]
    pub keep_awake_on_battery: bool,
    #[serde(default)]
    pub auto_install_tools: bool,
    #[serde(default)]
    pub check_tool_updates: bool,
    pub browser_integration_port: u16,
    pub remember_last_path: bool,
    /// Maximum number of automatic retries for failed downloads
    pub max_retries: u32,
    /// Delay in seconds between retry attempts
    pub retry_delay_seconds: u32,
    /// Proxy configuration
    #[serde(default)]
    pub proxy: ProxySettings,
    /// Where in-progress segment/scratch files are written. See
    /// [`TempStorageSettings`]. Defaults to `auto`.
    #[serde(default)]
    pub temp_storage: TempStorageSettings,
    /// UI display language as a BCP-47 code (e.g. "en", "fa"), of the desktop app
    /// and the browser extension; the CLI ignores it. Defaults to English.
    #[serde(default = "default_language")]
    pub language: String,
    /// UI font override key (see the desktop font registry). `None` means the
    /// font follows the active language's recommended default.
    #[serde(default)]
    pub font: Option<String>,
    /// Caps on simultaneous connections (DL-008).
    #[serde(default)]
    pub connection_limits: ConnectionLimits,
    /// BitTorrent options.
    #[serde(default)]
    pub torrent: TorrentSettings,
    /// Delete files for good instead of moving them to the Recycle Bin.
    #[serde(default)]
    pub delete_permanently: bool,
    /// What to do differently for some sites.
    #[serde(default)]
    pub site_rules: Vec<SiteRule>,
    /// Count how much is downloaded, how fast and from which sites.
    #[serde(default = "default_true")]
    pub keep_statistics: bool,
    /// The only network adapter downloads may use, by the name the system
    /// shows. `None`: whatever the system picks.
    #[serde(default)]
    pub network_adapter: Option<String>,
}

/// A network adapter downloads can be kept to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkAdapter {
    pub name: String,
    pub address: String,
}

/// What was downloaded, for the Statistics window.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Statistics {
    /// Days with something downloaded, oldest first.
    pub days: Vec<StatisticsDay>,
    /// The site with the most bytes first.
    pub sites: Vec<StatisticsSite>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatisticsDay {
    /// `2026-12-20`, in local time.
    pub day: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatisticsSite {
    pub site: String,
    pub bytes: u64,
    pub completed: u64,
    pub failed: u64,
    /// Time spent receiving, added up over the downloads.
    pub busy_ms: u64,
    /// Fastest moment of one download, in bytes per second.
    pub peak_speed: u64,
}

/// How to download from one site (Settings > Site rules). What is not set
/// follows the other settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteRule {
    /// `example.com`, `*.example.com` or `example.com:8443`, as in saved logins.
    pub site: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub user_agent: Option<String>,
    /// Sent to the site only, not where it redirects to.
    #[serde(default)]
    pub headers: Vec<SiteHeader>,
    /// Parts of a download, and the most connections open at once.
    #[serde(default)]
    pub connections: Option<u32>,
    /// `None` uses the proxy of the app.
    #[serde(default)]
    pub proxy: Option<ProxySettings>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteHeader {
    pub name: String,
    pub value: String,
}

/// BitTorrent options (Settings > Torrents).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TorrentSettings {
    /// Port other peers connect to; `0` lets the system pick one.
    /// Takes effect when the torrent engine next starts.
    #[serde(default)]
    pub listen_port: u16,
    /// Upload cap in bytes per second; `None` = no limit. Applies at once.
    #[serde(default)]
    pub upload_limit: Option<u64>,
    /// Keep sharing a finished torrent until uploaded / size reaches this;
    /// `0` stops as soon as the download is done.
    #[serde(default = "default_seed_ratio")]
    pub seed_ratio: f64,
    /// Finished torrents that share at the same time; the rest wait their
    /// turn. `0` = no limit. Applies at once.
    #[serde(default)]
    pub max_sharing: u32,
    /// Find peers through the DHT (needed for most magnet links).
    #[serde(default = "default_true")]
    pub dht: bool,
    /// Ask the router to forward the port (UPnP), so more peers can connect.
    #[serde(default)]
    pub upnp: bool,
}

fn default_seed_ratio() -> f64 {
    1.0
}

fn default_true() -> bool {
    true
}

impl Default for TorrentSettings {
    fn default() -> Self {
        Self { listen_port: 0, upload_limit: None, seed_ratio: default_seed_ratio(), max_sharing: 0, dht: true, upnp: false }
    }
}

/// How many connections downloads may open at once: in all, and to one
/// server (host and port). Each segment is a connection. `0` = no limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionLimits {
    #[serde(default = "default_max_total")]
    pub max_total: u32,
    #[serde(default = "default_max_per_host")]
    pub max_per_host: u32,
}

fn default_max_total() -> u32 {
    32
}

fn default_max_per_host() -> u32 {
    8
}

impl Default for ConnectionLimits {
    fn default() -> Self {
        Self { max_total: default_max_total(), max_per_host: default_max_per_host() }
    }
}

fn default_language() -> String {
    "en".to_string()
}

/// Proxy configuration
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ProxySettings {
    /// Proxy mode: "none", "system", or "manual"
    #[serde(default = "default_proxy_mode")]
    pub mode: String,
    /// HTTP proxy URL (for manual mode)
    pub http_proxy: Option<String>,
    /// HTTPS proxy URL (for manual mode)
    pub https_proxy: Option<String>,
    /// Bypass proxy for these hosts (comma-separated)
    pub no_proxy: Option<String>,
    /// Proxy authentication username
    pub username: Option<String>,
    /// Proxy authentication password
    pub password: Option<String>,
}

fn default_proxy_mode() -> String {
    "system".to_string()
}

/// Where in-progress segment/scratch files are written while a download runs.
///
/// Segment data must land somewhere before the final file is assembled, and the
/// best location is a trade-off:
/// - the **destination** drive (a hidden `.dlman-cache` beside the final file)
///   keeps partial data on the same filesystem as the result. This avoids
///   filling the system disk on huge downloads and keeps the final merge on one
///   volume, but is slow when the destination is a slow drive such as an
///   external HDD (see issue #10).
/// - the **app data** directory (always on the system disk) is fast, but a very
///   large download can fill the system disk (see issue #7).
///
/// `mode` selects the policy; `custom_path` is only consulted for `"custom"`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TempStorageSettings {
    /// One of: `"auto"` (default), `"appdata"`, `"destination"`, `"custom"`.
    #[serde(default = "default_temp_mode")]
    pub mode: String,
    /// Folder used when `mode == "custom"`.
    #[serde(default)]
    pub custom_path: Option<PathBuf>,
}

fn default_temp_mode() -> String {
    "auto".to_string()
}

impl Default for TempStorageSettings {
    fn default() -> Self {
        Self {
            mode: default_temp_mode(),
            custom_path: None,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_download_path: dirs::download_dir().unwrap_or_else(|| PathBuf::from(".")),
            max_concurrent_downloads: 4,
            default_segments: 4,
            global_speed_limit: None,
            theme: Theme::System,
            dev_mode: false,
            minimize_to_tray: true,
            start_on_boot: false,
            start_hidden: true,
            keep_awake: true,
            keep_awake_on_battery: false,
            auto_install_tools: false,
            check_tool_updates: false,
            browser_integration_port: 7899,
            remember_last_path: true,
            max_retries: 5,
            retry_delay_seconds: 30,
            proxy: ProxySettings::default(),
            temp_storage: TempStorageSettings::default(),
            connection_limits: ConnectionLimits::default(),
            torrent: TorrentSettings::default(),
            delete_permanently: false,
            site_rules: Vec::new(),
            keep_statistics: true,
            network_adapter: None,
            language: default_language(),
            font: None,
        }
    }
}

/// Theme setting
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

// ============================================================================
// Event Types
// ============================================================================

/// Events emitted by the core to the UI
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum CoreEvent {
    DownloadProgress {
        id: Uuid,
        downloaded: u64,
        total: Option<u64>,
        speed: u64,
        eta: Option<u64>, // seconds
    },
    SegmentProgress {
        download_id: Uuid,
        segment_index: u32,
        downloaded: u64,
    },
    DownloadStatusChanged {
        id: Uuid,
        status: DownloadStatus,
        error: Option<String>,
    },
    DownloadAdded {
        download: Download,
    },
    DownloadUpdated {
        download: Download,
    },
    DownloadRemoved {
        id: Uuid,
    },
    QueueStarted {
        id: Uuid,
    },
    QueueCompleted {
        id: Uuid,
    },
    CredentialRequired {
        download_id: Uuid,
        domain: String,
        url: String,
        status_code: u16,
    },
    /// An extraction task was created or changed (status or progress).
    /// A download's mirror list or strategy changed.
    MirrorsChanged {
        download_id: Uuid,
        set: MirrorSet,
    },
    /// About once a second while a download with mirrors runs.
    MirrorActivity {
        download_id: Uuid,
        sources: Vec<SourceActivity>,
    },
    ExtractionUpdated {
        task: ExtractionTask,
    },
    ExtractionRemoved {
        id: Uuid,
    },
    Error {
        message: String,
        context: Option<String>,
    },
}

// ============================================================================
// API Types
// ============================================================================

/// Information about a link (from probing)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkInfo {
    pub url: String,
    pub final_url: Option<String>,
    pub filename: String,
    pub size: Option<u64>,
    pub content_type: Option<String>,
    pub resumable: bool,
    pub error: Option<String>,
    /// Whether the URL requires authentication (401/403 detected during probe)
    #[serde(default)]
    pub requires_auth: bool,
}

// ============================================================================
// Site Credentials Types
// ============================================================================

/// Saved login credentials for a domain/site
/// Used to automatically authenticate when downloading from subscription-based sites
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteCredential {
    pub id: Uuid,
    /// The domain pattern (e.g., "example.com", "*.example.com")
    pub domain: String,
    /// Protocol: "http", "https", "ftp", or "any"
    #[serde(default = "default_protocol")]
    pub protocol: String,
    /// Username for authentication
    pub username: String,
    /// Password for authentication
    pub password: String,
    /// Whether this credential is enabled
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    /// When this credential was created
    pub created_at: DateTime<Utc>,
    /// When this credential was last used
    pub last_used_at: Option<DateTime<Utc>>,
    /// Optional notes/description
    #[serde(default)]
    pub notes: Option<String>,
    /// Set by the core: true when the password is in the OS credential store,
    /// false when it had to stay in the app database (no store available).
    /// The password itself is never sent to the UI (it arrives empty).
    #[serde(default)]
    pub stored_securely: bool,
}

fn default_protocol() -> String {
    "any".to_string()
}

fn default_enabled() -> bool {
    true
}

impl SiteCredential {
    pub fn new(domain: String, username: String, password: String) -> Self {
        Self {
            id: Uuid::new_v4(),
            domain,
            protocol: "any".to_string(),
            username,
            password,
            enabled: true,
            created_at: Utc::now(),
            last_used_at: None,
            notes: None,
            stored_securely: false,
        }
    }

    /// Normalize what the user typed as the site: `https://Example.com/x` →
    /// `example.com`; `*.example.com` and `host:port` are kept. `None` when it
    /// is not a host name.
    pub fn normalize_domain(input: &str) -> Option<String> {
        let mut s = input.trim().to_lowercase();
        if let Some(i) = s.find("://") {
            s = s[i + 3..].to_string();
        }
        if let Some(i) = s.find(['/', '?', '#']) {
            s.truncate(i);
        }
        if let Some(i) = s.rfind('@') {
            s = s[i + 1..].to_string();
        }
        let (wild, rest) = match s.strip_prefix("*.") {
            Some(r) => (true, r.to_string()),
            None => (false, s.clone()),
        };
        let (host, port) = match rest.rsplit_once(':') {
            Some((h, p)) if !h.contains(':') => (h.trim_end_matches('.').to_string(), Some(p.parse::<u16>().ok()?)),
            Some(_) => return None,
            None => (rest.trim_end_matches('.').to_string(), None),
        };
        if host.is_empty() || host.contains('*') || url::Url::parse(&format!("http://{host}/")).ok()?.host_str().is_none() {
            return None;
        }
        let mut out = if wild { format!("*.{host}") } else { host };
        if let Some(p) = port {
            out.push_str(&format!(":{p}"));
        }
        Some(out)
    }

    /// How specific the site rule is, for picking one when several match:
    /// an exact host beats a wildcard, a longer suffix beats a shorter one.
    pub fn specificity(&self) -> usize {
        site_specificity(&self.domain)
    }

    /// Check if this credential matches a given URL
    pub fn matches_url(&self, url: &str) -> bool {
        if !self.enabled {
            return false;
        }
        
        // Parse the URL to extract domain and protocol
        let parsed = match url::Url::parse(url) {
            Ok(u) => u,
            Err(_) => return false,
        };
        
        let url_scheme = parsed.scheme().to_lowercase();
        
        // Check protocol match
        if self.protocol != "any" {
            if self.protocol.to_lowercase() != url_scheme {
                return false;
            }
        }
        
        site_matches(&self.domain, url)
    }
}

/// Site match (issue #4: only the configured origin). `example.com` is that
/// host only; `*.example.com` is its subdomains only (as in the extension's
/// site rules); `host:port` also pins the port.
pub fn site_matches(site: &str, url: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url) else { return false };
    let Some(url_host) = parsed.host_str().map(str::to_lowercase) else { return false };
    let Some(domain) = SiteCredential::normalize_domain(site) else { return false };
    let (pattern, port) = match domain.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().ok()),
        None => (domain.as_str(), None),
    };
    if port.is_some() && parsed.port_or_known_default() != port {
        return false;
    }
    let url_host = url_host.trim_end_matches('.');
    match pattern.strip_prefix("*.") {
        Some(suffix) => url_host.ends_with(&format!(".{suffix}")),
        None => url_host == pattern,
    }
}

/// How specific a site is, for picking one when several match: an exact host
/// beats a wildcard, a longer suffix beats a shorter one.
pub fn site_specificity(site: &str) -> usize {
    site.len() + if site.starts_with("*.") { 0 } else { 1000 }
}

/// Event emitted when credentials are needed for a download
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CredentialRequest {
    /// The download ID that needs credentials
    pub download_id: Uuid,
    /// The domain that needs authentication
    pub domain: String,
    /// The full URL being downloaded
    pub url: String,
    /// HTTP status code that triggered the request (401, 403)
    pub status_code: u16,
}

/// Result of a batch import
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportResult {
    pub successful: Vec<Download>,
    pub failed: Vec<ImportError>,
}

/// Error during import
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportError {
    pub url: String,
    pub error: String,
}

// ============================================================================
// Media / Video Download Types
// ============================================================================

/// Protocol used to deliver the media stream
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaProtocol {
    /// Direct file URL (.mp4, .webm, etc.)
    Direct,
    /// HTTP Live Streaming (.m3u8)
    Hls,
    /// Dynamic Adaptive Streaming over HTTP (.mpd)
    Dash,
}

/// A single variant/quality of a detected media stream
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaVariant {
    /// URL of this variant's manifest or direct file
    pub url: String,
    /// Human-readable label (e.g. "1080p", "720p", "audio-only")
    pub label: String,
    /// Width in pixels (if video)
    pub width: Option<u32>,
    /// Height in pixels (if video)
    pub height: Option<u32>,
    /// Bitrate in bits per second
    pub bandwidth: Option<u64>,
    /// Codec string (e.g. "avc1.4d401f", "mp4a.40.2")
    pub codecs: Option<String>,
    /// Whether this variant is audio-only
    #[serde(default)]
    pub audio_only: bool,
    /// Estimated file size in bytes (if known)
    pub estimated_size: Option<u64>,
    /// Playlist of its sound, when that is a track of its own
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_url: Option<String>,
}

/// A media stream detected on a webpage
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedMedia {
    /// Unique ID for this detection
    pub id: String,
    /// Page URL where the media was found
    pub page_url: String,
    /// Page title
    pub page_title: Option<String>,
    /// The master/top-level URL of the stream
    pub master_url: String,
    /// Protocol (direct, hls, dash)
    pub protocol: MediaProtocol,
    /// Available variants/qualities (empty for direct files)
    pub variants: Vec<MediaVariant>,
    /// Detected MIME type
    pub mime_type: Option<String>,
    /// Suggested filename
    pub filename: Option<String>,
    /// Duration in seconds (if known)
    pub duration: Option<f64>,
    /// Thumbnail URL (if available)
    pub thumbnail: Option<String>,
    /// Browser cookies for authenticated streams
    pub cookies: Option<String>,
    /// HTTP referrer
    pub referrer: Option<String>,
}

/// Request from extension to download a media stream
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaDownloadRequest {
    /// The detected media info
    pub media: DetectedMedia,
    /// Index of chosen variant (None = best quality)
    pub variant_index: Option<usize>,
    /// Desired output filename (without extension)
    pub output_filename: Option<String>,
    /// Target queue ID
    pub queue_id: Option<Uuid>,
}

/// Response after initiating a media download
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaDownloadResponse {
    pub success: bool,
    pub download_id: Option<Uuid>,
    pub error: Option<String>,
}

#[cfg(test)]
mod post_action_tests {
    use super::*;

    /// The app's interface sends and reads exactly these.
    #[test]
    fn names_match_the_interface() {
        let options: QueueOptions = serde_json::from_str(r#"{"post_action":{"run_command":"echo hi"}}"#).unwrap();
        let action = options.post_action.unwrap();
        assert_eq!(serde_json::to_string(&action).unwrap(), r#"{"run_command":"echo hi"}"#);
        assert_eq!(serde_json::to_string(&PostAction::Notify).unwrap(), r#""notify""#);
    }

    #[test]
    fn reads_the_old_name() {
        let action: PostAction = serde_json::from_str(r#"{"runcommand":"echo hi"}"#).unwrap();
        assert!(matches!(action, PostAction::RunCommand(c) if c == "echo hi"));
    }
}

#[cfg(test)]
mod checksum_tests {
    use super::*;

    const SHA256: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    #[test]
    fn parses_common_forms() {
        let c = Checksum::parse(SHA256, None).unwrap();
        assert_eq!(c.algorithm, ChecksumAlgorithm::Sha256);
        assert_eq!(c.status, ChecksumStatus::Pending);
        for text in [
            format!("sha256:{}", SHA256.to_uppercase()),
            format!("SHA-256 {SHA256}"),
            format!("  {SHA256}  file.iso
"),
            format!("sha256={SHA256}"),
        ] {
            assert_eq!(Checksum::parse(&text, None).unwrap().expected, SHA256, "{text}");
        }
        assert_eq!(Checksum::parse("d41d8cd98f00b204e9800998ecf8427e", None).unwrap().algorithm, ChecksumAlgorithm::Md5);
        assert_eq!(
            Checksum::parse("da39a3ee5e6b4b0d3255bfef95601890afd80709", None).unwrap().algorithm,
            ChecksumAlgorithm::Sha1
        );
    }

    #[test]
    fn rejects_bad_input() {
        assert!(Checksum::parse("", None).is_err());
        assert!(Checksum::parse("xyz", None).is_err());
        assert!(Checksum::parse("abcd", None).is_err());
        assert!(Checksum::parse(SHA256, Some(ChecksumAlgorithm::Md5)).is_err());
        assert!(Checksum::parse(&format!("md5:{SHA256}"), None).is_err());
    }
}
