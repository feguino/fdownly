// Download types - mirrors Rust types (snake_case)

export interface Download {
  id: string;
  url: string;
  final_url: string | null;
  filename: string;
  destination: string;
  size: number | null;
  downloaded: number;
  status: DownloadStatus;
  segments: Segment[];
  queue_id: string;
  category_id: string | null;
  color: string | null;
  error: string | null;
  speed_limit: number | null;
  created_at: string;
  completed_at: string | null;
  retry_count?: number;
  /** Expected hash and its check (DL-004); absent = not checked. */
  checksum?: Checksum | null;
  /** Set for BitTorrent downloads; `url` is then the magnet link and
   *  `filename` the torrent's name (a folder for multi-file torrents). */
  torrent?: TorrentInfo | null;
  /** A live stream: recorded until it ends or is finished by hand. */
  live?: boolean;
}

export interface TorrentFile {
  /** Index in the torrent. */
  index: number;
  /** Path inside the torrent, `/`-separated. */
  path: string;
  size: number;
  selected: boolean;
  downloaded: number;
}

export interface TorrentInfo {
  info_hash: string;
  name: string;
  files: TorrentFile[];
  /** Bytes uploaded to peers, over all sessions. */
  uploaded: number;
  /** Finished and still uploading, until the seed ratio (1.0) is reached. */
  seeding: boolean;
  /** Finished, waiting for a free sharing slot (max torrents sharing at once). */
  share_queued?: boolean;
  /** Connected peers (live). */
  peers: number;
  /** Bytes per second (live). */
  upload_speed: number;
  /** A single-file torrent's file name on disk, when renamed from the torrent's. */
  file_name?: string;
}

/** What a magnet link or .torrent file contains, before it is added. */
export interface TorrentPreview {
  info_hash: string;
  name: string;
  total_size: number;
  files: TorrentFile[];
}

/** Uploaded divided by the selected files' size. */
export function torrentRatio(t: TorrentInfo): number {
  const size = t.files.filter((f) => f.selected).reduce((n, f) => n + f.size, 0);
  return size > 0 ? t.uploaded / size : 0;
}

export type ChecksumAlgorithm = "sha256" | "sha1" | "md5";

export type ChecksumStatus = "pending" | "verifying" | "verified" | "mismatch" | "error";

export interface Checksum {
  algorithm: ChecksumAlgorithm;
  expected: string;
  status: ChecksumStatus;
  actual?: string | null;
  error?: string | null;
  checked_at?: string | null;
}

/** What the computer does once all downloads have finished. */
export type AfterDownloadsAction = "none" | "shutdown" | "sleep" | "hibernate";

export type DownloadStatus =
  | "pending"
  | "downloading"
  | "paused"
  | "completed"
  | "failed"
  | "queued"
  | "cancelled"
  | "deleted";

export interface Segment {
  index: number;
  start: number;
  end: number;
  downloaded: number;
  complete: boolean;
}

// Scheduling types (priority + manual order)

export type Priority = "lowest" | "low" | "normal" | "high" | "highest";

export const PRIORITIES: Priority[] = ["highest", "high", "normal", "low", "lowest"];

export interface DownloadScheduling {
  download_id: string;
  priority: Priority;
  /** Manual position within its queue; null = after ranked items, oldest first. */
  rank: number | null;
}

// Archive extraction (design.md §11). Mirrors fdownly-types.

export type ArchiveFormat =
  | "zip"
  | "7z"
  | "rar"
  | "tar"
  | "tar.gz"
  | "tar.bz2"
  | "tar.xz"
  | "tar.zst"
  | "gz"
  | "bz2"
  | "xz"
  | "zst";
export type ArchiveSetState = "waiting_for_parts" | "ready" | "unsupported";
/** Every detected format is currently extractable; kept for formats detected before they are supported. */
export type UnsupportedReason = never;

export interface ArchivePart {
  filename: string;
  path: string;
  /** Volume number in extraction order (0 for single-file archives). */
  index: number;
  download_id: string | null;
  download_status: DownloadStatus | null;
  /** On disk and (if tracked) completed. */
  ready: boolean;
}

export interface ArchiveSet {
  key: string;
  name: string;
  format: ArchiveFormat;
  directory: string;
  multipart: boolean;
  parts: ArchivePart[];
  missing_parts: string[];
  state: ArchiveSetState;
  unsupported: UnsupportedReason | null;
  /** A session password is held for this set (the value is never sent to the UI). */
  has_password: boolean;
}

export type ExtractDestinationMode = "alongside" | "subfolder" | "package_folder" | "custom";
export type ConflictPolicy = "rename" | "skip" | "overwrite" | "ask";

/** A file an extraction paused on (status `needs_decision`): both sides for comparison. */
export interface ExtractionConflict {
  /** Relative to the extraction destination. */
  path: string;
  existing_size: number;
  existing_modified: string | null;
  existing_is_dir: boolean;
  incoming_size: number;
  incoming_modified: string | null;
  incoming_is_dir: boolean;
}

export interface ExtractionPolicy {
  auto_extract: boolean;
  destination_mode: ExtractDestinationMode;
  custom_destination: string | null;
  conflict_policy: ConflictPolicy;
}

export type ExtractionStatus = "queued" | "extracting" | "needs_decision" | "needs_password" | "extracted" | "failed" | "cancelled";

export interface ExtractionTask {
  id: string;
  archive_key: string;
  name: string;
  format: ArchiveFormat;
  package_id: string | null;
  part_paths: string[];
  destination: string;
  conflict_policy: ConflictPolicy;
  status: ExtractionStatus;
  total_bytes: number | null;
  extracted_bytes: number;
  total_entries: number | null;
  extracted_entries: number;
  skipped_entries: number;
  error: string | null;
  created_at: string;
  started_at: string | null;
  finished_at: string | null;
}

// Package types (logical grouping; membership never moves files)

export interface Package {
  id: string;
  name: string;
  /** Parent folder for new members; null = default download path. */
  parent_path: string | null;
  create_subfolder: boolean;
  /** Sanitized on-disk folder name, independent of the display name. */
  folder_name: string;
  default_queue_id: string | null;
  created_at: string;
  updated_at: string;
  /** Member download ids in display order. */
  member_ids: string[];
}

/** Omitted fields are left unchanged; explicit null clears nullable fields. */
export interface PackageOptions {
  name?: string;
  parent_path?: string | null;
  create_subfolder?: boolean;
  folder_name?: string;
  default_queue_id?: string | null;
}

// Queue types

export interface Queue {
  id: string;
  name: string;
  color: string;
  icon: string | null;
  max_concurrent: number;
  speed_limit: number | null;
  segment_count?: number | null;  // Deprecated - segment count is now managed at app settings level
  schedule: Schedule | null;
  post_action: PostAction;
  created_at: string;
}

export interface Schedule {
  enabled: boolean;
  start_time: string | null;
  stop_time: string | null;
  days: string[];
}

export type PostAction =
  | "none"
  | "shutdown"
  | "sleep"
  | "hibernate"
  | "notify"
  | { run_command: string };

export interface QueueOptions {
  name?: string;
  color?: string;
  icon?: string | null;
  max_concurrent?: number;
  speed_limit?: number | null;
  segment_count?: number | null;
  schedule?: Schedule | null;
  post_action?: PostAction;
}

// Settings types

export interface Settings {
  default_download_path: string;
  max_concurrent_downloads: number;
  default_segments: number;
  global_speed_limit: number | null;
  data_saver?: boolean;
  theme: Theme;
  dev_mode: boolean;
  minimize_to_tray: boolean;
  start_on_boot: boolean;
  /** At sign-in, stay hidden in the tray instead of opening the window. */
  start_hidden: boolean;
  /** Hold off sleep while a download runs (Windows). */
  keep_awake: boolean;
  /** Also while on battery power. */
  keep_awake_on_battery: boolean;
  auto_install_tools: boolean;
  check_tool_updates: boolean;
  browser_integration_port: number;
  remember_last_path: boolean;
  max_retries: number;
  retry_delay_seconds: number;
  // Notification settings
  notify_on_complete: boolean;
  notify_on_error: boolean;
  notify_sound: boolean;
  // Toast settings (in-app notifications)
  toast_show_success: boolean;
  toast_show_error: boolean;
  toast_show_info: boolean;
  // Update settings
  auto_check_updates: boolean;
  /** Settings ▸ General ▸ Sleep ▸ When all downloads finish (kept by the app). */
  after_downloads_action?: AfterDownloadsAction;
  // Localization
  /** UI language as a BCP-47 code (e.g. "en", "fa"). */
  language: string;
  /** Font override key (see src/i18n/fonts.ts). null/undefined = follow language. */
  font?: string | null;
  // Proxy settings
  proxy?: ProxySettings;
  // Temp/scratch storage for in-progress segment files
  temp_storage?: TempStorageSettings;
  /** Connection caps (DL-008); 0 = no limit. */
  connection_limits?: ConnectionLimits;
  /** BitTorrent options (Settings ▸ Torrents). */
  torrent?: TorrentSettings;
  /** Delete files for good instead of moving them to the Recycle Bin. */
  delete_permanently?: boolean;
  /** Settings ▸ Site rules. */
  site_rules?: SiteRule[];
  /** Count what is downloaded, for the Statistics window. */
  keep_statistics?: boolean;
  /** The only network adapter downloads may use; null: any. */
  network_adapter?: string | null;
}

export interface NetworkAdapter {
  name: string;
  address: string;
}

export interface Statistics {
  /** Days with something downloaded, oldest first. */
  days: { day: string; bytes: number }[];
  sites: SiteStatistics[];
}

export interface SiteStatistics {
  site: string;
  bytes: number;
  completed: number;
  failed: number;
  /** Time spent receiving, added up over the downloads. */
  busy_ms: number;
  peak_speed: number;
}

/** A video's quality, audio track or (id "sub-…") subtitles. */
export interface VideoFormat {
  id: string;
  label: string;
  size: number | null;
}

export interface PlaylistEntry {
  page: string;
  title: string;
  duration: number | null;
}

export interface VideoPlaylist {
  site: string;
  title: string;
  entries: PlaylistEntry[];
}

/** One of the files behind a link (folders.rs in the core). */
export interface FolderFile {
  url: string;
  /** Below the folder, with "/" between names. */
  path: string;
  size: number | null;
  /** The page the size was read from rounds it. */
  rounded: boolean;
  checksum: string | null;
}

export interface FolderListing {
  title: string;
  files: FolderFile[];
  /** It has folders that were not looked into. */
  subfolders: boolean;
  /** There are more files than listed. */
  more: boolean;
  /** Usually wanted one at a time, like the files of a release. */
  alternatives: boolean;
}

export interface SiteHeader {
  name: string;
  value: string;
}

/** What to do differently for one site; null follows the other settings. */
export interface SiteRule {
  site: string;
  enabled: boolean;
  user_agent: string | null;
  headers: SiteHeader[];
  connections: number | null;
  proxy: ProxySettings | null;
}

export interface TorrentSettings {
  /** 0 = the system picks a port. Applies after a restart. */
  listen_port: number;
  /** Bytes per second; null = no limit. */
  upload_limit: number | null;
  /** Stop sharing at this uploaded/size ratio; 0 = right after finishing. */
  seed_ratio: number;
  /** Finished torrents sharing at once; the rest wait. 0 = no limit. */
  max_sharing: number;
  dht: boolean;
  upnp: boolean;
}

export const DEFAULT_TORRENT_SETTINGS: TorrentSettings = {
  listen_port: 0,
  upload_limit: null,
  seed_ratio: 1,
  max_sharing: 0,
  dht: true,
  upnp: false,
};

export interface ProxySettings {
  mode: 'none' | 'system' | 'manual';
  http_proxy?: string;
  https_proxy?: string;
  no_proxy?: string;
  username?: string;
  password?: string;
}

/**
 * Where partial/segment files are written while a download is in progress.
 * - `auto`: fast system-disk scratch, automatically falling back to the
 *   destination drive when the system disk can't hold the download.
 * - `appdata`: always use the fast app-data dir on the system disk.
 * - `destination`: keep scratch beside the final file (best for external drives).
 * - `custom`: a user-chosen folder (e.g. a fast SSD).
 */
export interface TempStorageSettings {
  mode: 'auto' | 'appdata' | 'destination' | 'custom';
  custom_path?: string | null;
}

export type Theme = "light" | "dark" | "system";

// Site Credential types

export interface SiteCredential {
  id: string;
  domain: string;
  protocol: string;
  username: string;
  password: string;
  enabled: boolean;
  created_at: string;
  last_used_at: string | null;
  notes: string | null;
  /** Set by the backend: password in the OS credential store (else in the app database). */
  stored_securely?: boolean;
}

export interface CredentialRequest {
  downloadId: string;
  domain: string;
  url: string;
  statusCode: number;
}

// Event types

export type CoreEvent =
  | {
      type: "DownloadProgress";
      payload: {
        id: string;
        downloaded: number;
        total: number | null;
        speed: number;
        eta: number | null;
      };
    }
  | {
      type: "SegmentProgress";
      payload: {
        downloadId: string;
        segmentIndex: number;
        downloaded: number;
      };
    }
  | {
      type: "DownloadStatusChanged";
      payload: {
        id: string;
        status: DownloadStatus;
        error: string | null;
      };
    }
  | {
      type: "DownloadAdded";
      payload: {
        download: Download;
      };
    }
  | {
      type: "DownloadUpdated";
      payload: {
        download: Download;
      };
    }
  | {
      type: "DownloadRemoved";
      payload: {
        id: string;
      };
    }
  | {
      type: "QueueStarted";
      payload: {
        id: string;
      };
    }
  | {
      type: "QueueCompleted";
      payload: {
        id: string;
      };
    }
  | {
      type: "Error";
      payload: {
        message: string;
        context: string | null;
      };
    }
  | {
      type: "CredentialRequired";
      payload: CredentialRequest;
    }
  | {
      type: "MirrorsChanged";
      payload: { downloadId: string; set: MirrorSet };
    }
  | {
      type: "MirrorActivity";
      payload: { downloadId: string; sources: SourceActivity[] };
    }
  | {
      type: "ExtractionUpdated";
      payload: { task: ExtractionTask };
    }
  | {
      type: "ExtractionRemoved";
      payload: { id: string };
    };

// API types

export interface LinkInfo {
  url: string;
  final_url: string | null;
  filename: string;
  size: number | null;
  content_type: string | null;
  resumable: boolean;
  error: string | null;
  /** Whether the URL requires authentication (401/403 detected during probe) */
  requires_auth?: boolean;
}

export interface ImportResult {
  successful: Download[];
  failed: ImportError[];
}

export interface ImportError {
  url: string;
  error: string;
}

export interface ConnectionLimits {
  max_total: number;
  max_per_host: number;
}

// Mirrors (issue #23, docs/multi-mirror.md)

export type MirrorValidation = "pending" | "compatible" | "no_ranges" | "incompatible" | "failed" | "unreachable";

export type MirrorStrategy = "adaptive" | "failover";

export interface DownloadMirror {
  id: string;
  download_id: string;
  url: string;
  enabled: boolean;
  /** Lower is tried first. */
  priority: number;
  /** null = the download's segment count. */
  max_connections: number | null;
  validation: MirrorValidation;
  size: number | null;
  last_error: string | null;
  checked_at: string | null;
  created_at: string;
}

export interface MirrorSet {
  strategy: MirrorStrategy;
  mirrors: DownloadMirror[];
  /** Unverified download that failed over: the mirror in use. */
  active_source: string | null;
}

export type SourceState = "idle" | "active" | "waiting" | "out";

export interface SourceActivity {
  /** null = the primary URL. */
  mirror_id: string | null;
  state: SourceState;
  active_connections: number;
  speed: number;
  segments_completed: number;
  error: string | null;
}

export interface MirrorPatch {
  url?: string;
  enabled?: boolean;
  priority?: number;
  max_connections?: number | null;
}
