/**
 * Shared types for FDownly browser extension
 * These types match the fdownly-types Rust crate for seamless integration
 */

// ============================================================================
// Download Types
// ============================================================================

/**
 * A download as the desktop app reports it to the extension (`DownloadSummary`
 * in browser_server.rs). URLs, cookies and local paths are never sent.
 */
export interface Download {
  id: string;
  filename: string;
  /** Absent from apps before 1.13.1. */
  is_torrent?: boolean;
  size: number | null;
  downloaded: number;
  status: DownloadStatus;
  queue_id: string;
  error: string | null;
  speed?: number; // Current download speed (bytes/sec), from progress events
  created_at: string;
  completed_at: string | null;
}

export type DownloadStatus =
  | 'pending'
  | 'downloading'
  | 'paused'
  | 'completed'
  | 'failed'
  | 'queued'
  | 'cancelled'
  | 'deleted';

export interface Segment {
  index: number;
  start: number;
  end: number;
  downloaded: number;
  complete: boolean;
}

// ============================================================================
// Queue Types
// ============================================================================

/** `QueueSummary` in browser_server.rs. */
export interface Queue {
  id: string;
  name: string;
  color: string;
}

export interface Schedule {
  enabled: boolean;
  start_time: string | null;
  stop_time: string | null;
  days: Weekday[];
}

export type Weekday = 'mon' | 'tue' | 'wed' | 'thu' | 'fri' | 'sat' | 'sun';

export type PostAction =
  | 'none'
  | 'shutdown'
  | 'sleep'
  | 'hibernate'
  | 'notify'
  | { runCommand: string };

// ============================================================================
// Settings Types
// ============================================================================

export interface Settings {
  default_download_path: string;
  max_concurrent_downloads: number;
  default_segments: number;
  global_speed_limit: number | null;
  theme: Theme;
  dev_mode: boolean;
  minimize_to_tray: boolean;
  start_on_boot: boolean;
  browser_integration_port: number;
  remember_last_path: boolean;
  max_retries: number;
  retry_delay_seconds: number;
}

export type Theme = 'light' | 'dark' | 'system';

// ============================================================================
// Link Types
// ============================================================================

export interface LinkInfo {
  url: string;
  final_url: string | null;
  filename: string;
  size: number | null;
  content_type: string | null;
  resumable: boolean;
  error: string | null;
}

// ============================================================================
// API Types (used by browser extension ↔ desktop app HTTP communication)
// ============================================================================

// ============================================================================
// Request/Response Types
// ============================================================================

export interface AddDownloadRequest {
  url: string;
  filename?: string;
  destination?: string;
  queue_id?: string;
  referrer?: string;
  cookies?: string;
  headers?: Record<string, string>;
}

export interface AddDownloadResponse {
  success: boolean;
  download?: Download;
  error?: string;
}

/** Request to show the single download dialog in the desktop app */
export interface ShowDialogRequest {
  url: string;
  referrer?: string;
  filename?: string;
  cookies?: string;
}

/** Request to show the batch download dialog in the desktop app */
export interface ShowBatchDialogRequest {
  urls: string[];
  referrer?: string;
}

/** Response from show-dialog endpoints */
export interface ShowDialogResponse {
  success: boolean;
  error?: string;
}

export interface StatusResponse {
  connected: boolean;
  version: string;
  active_downloads: number;
  queues: number;
}

export interface DownloadProgressEvent {
  id: string;
  downloaded: number;
  total: number | null;
  speed: number;
  eta: number | null;
}

// ============================================================================
// Extension Storage Types
// ============================================================================

export interface ExtensionSettings {
  enabled: boolean;
  port: number;
  autoIntercept: boolean;
  interceptPatterns: string[];
  disabledSites: string[];
  fallbackToBrowser: boolean;
  showNotifications: boolean;
  /** Keep the video download button visible in fullscreen. Missing in older saved settings: off. */
  showButtonInFullscreen?: boolean;
  defaultQueueId: string | null;
  theme: 'light' | 'dark' | 'system';
}

export const DEFAULT_EXTENSION_SETTINGS: ExtensionSettings = {
  enabled: true,
  port: 7899,
  autoIntercept: true,
  interceptPatterns: [
    '*.zip', '*.rar', '*.7z', '*.tar', '*.gz', '*.bz2',
    '*.exe', '*.msi', '*.dmg', '*.pkg', '*.deb', '*.rpm', '*.appimage',
    '*.mp4', '*.mkv', '*.avi', '*.mov', '*.webm', '*.m4v',
    '*.mp3', '*.flac', '*.wav', '*.m4a', '*.aac', '*.ogg',
    '*.pdf', '*.doc', '*.docx', '*.xls', '*.xlsx', '*.ppt', '*.pptx',
    '*.iso', '*.img',
  ],
  disabledSites: [],
  fallbackToBrowser: true,
  showNotifications: true,
  showButtonInFullscreen: false,
  defaultQueueId: null,
  theme: 'system',
};

// ============================================================================
// Site Rule Types
// ============================================================================

export interface SiteRule {
  pattern: string;
  enabled: boolean;
  queueId?: string;
}
