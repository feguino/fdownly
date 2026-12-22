# FDownly Architecture

> System design of FDownly. Based on 1.14.0.

## Project Structure

```
fdownly/
├── apps/
│   ├── desktop/                 # Tauri + React desktop app
│   │   ├── src/                 # React frontend
│   │   │   ├── components/      # UI components
│   │   │   │   ├── ui/          # shadcn/ui components
│   │   │   │   ├── layout/      # Layout components
│   │   │   │   ├── dialogs/     # Modal dialogs
│   │   │   │   ├── sidebar/     # Sidebar components
│   │   │   │   ├── downloads/   # List and Detailed views
│   │   │   │   ├── inspector/   # Inspector beside the Detailed table
│   │   │   │   ├── extraction/  # Unpack tasks
│   │   │   │   ├── collector/   # Link Collector
│   │   │   │   ├── queues/      # Queue icon
│   │   │   │   └── settings/    # Larger settings sections
│   │   │   ├── stores/          # Zustand stores
│   │   │   ├── hooks/           # Custom React hooks
│   │   │   ├── i18n/            # Translations (see TRANSLATING.md)
│   │   │   ├── lib/             # Utilities and helpers
│   │   │   ├── types/           # TypeScript types
│   │   │   └── styles/          # Global styles
│   │   ├── src-tauri/           # Tauri Rust backend
│   │   │   ├── src/
│   │   │   │   ├── commands.rs  # Tauri commands
│   │   │   │   ├── browser_server.rs # Local server for the extension
│   │   │   │   ├── player.rs    # Local server for the player
│   │   │   │   ├── pairing.rs   # Extension pairing tokens
│   │   │   │   ├── native_host.rs # Pairing without a code (native messaging)
│   │   │   │   ├── startup.rs   # Autostart, single instance
│   │   │   │   ├── torrent_links.rs # Magnet links and .torrent files from outside
│   │   │   │   ├── power.rs     # Power off, sleep, hibernate
│   │   │   │   ├── msix.rs      # Microsoft Store package detection
│   │   │   │   ├── storage_mode.rs # Installed or portable data folder
│   │   │   │   └── lib.rs       # Main library
│   │   │   └── Cargo.toml
│   │   └── package.json
│   │
│   ├── extension/               # Browser extension (WXT)
│   ├── next/                    # Website
│   └── cli/                     # CLI application
│       ├── src/
│       │   └── main.rs
│       └── Cargo.toml
│
├── crates/
│   ├── fdownly-core/              # Core download engine
│   │   ├── src/
│   │   │   ├── engine/          # Download engine
│   │   │   │   ├── persistence.rs  # SQLite database
│   │   │   │   ├── manager.rs      # Download manager
│   │   │   │   ├── download_task.rs
│   │   │   │   ├── segment_worker.rs
│   │   │   │   ├── rate_limiter.rs
│   │   │   │   ├── connection_limiter.rs  # Total and per-host caps
│   │   │   │   ├── mirror_pool.rs         # Multi-source downloads
│   │   │   │   └── *_store.rs             # SQLite tables per feature
│   │   │   ├── archive/         # Archive detection and extraction
│   │   │   ├── media/           # Media stream handling
│   │   │   │   ├── mod.rs       # ProtocolHandler trait, MediaResolver
│   │   │   │   ├── hls.rs       # HLS (m3u8) parser & segment resolver
│   │   │   │   └── dash.rs      # DASH (mpd) parser & segment resolver
│   │   │   ├── torrent.rs       # BitTorrent (librqbit)
│   │   │   ├── export.rs        # Export/import without secrets
│   │   │   ├── transfer_lock.rs # Lock on the data folder while the CLI downloads
│   │   │   ├── checksum.rs      # Verifies finished downloads
│   │   │   ├── credentials.rs   # Saved logins
│   │   │   ├── secrets.rs       # OS credential store
│   │   │   ├── mirrors.rs, metalink.rs   # Mirrors (see multi-mirror.md)
│   │   │   ├── packages.rs      # Download packages
│   │   │   ├── ordering.rs      # Manual order and priority
│   │   │   ├── queue.rs         # Queue management
│   │   │   ├── scheduler.rs     # Queue scheduler
│   │   │   ├── slots.rs         # How many downloads run at once
│   │   │   ├── network.rs       # One network adapter for everything
│   │   │   ├── statistics.rs    # Local statistics
│   │   │   ├── social.rs, social/  # Video sites
│   │   │   ├── videos.rs        # Adding videos, subtitles and playlists
│   │   │   ├── recording.rs     # Live streams
│   │   │   ├── playback.rs      # Playing unfinished downloads
│   │   │   ├── folders.rs       # Many files behind one link
│   │   │   ├── storage.rs       # JSON storage for queues
│   │   │   ├── error.rs
│   │   │   └── lib.rs
│   │   └── Cargo.toml
│   │
│   └── fdownly-types/             # Shared types
│       ├── src/
│       │   └── lib.rs           # + MediaProtocol, MediaVariant, DetectedMedia
│       └── Cargo.toml
│
├── vendor/                      # Changed copies of crates (see their FDOWNLY.md)
├── design/                      # Interface specification
├── scripts/                     # Version, translation and packaging scripts
├── docs/
│   ├── images/                  # README screenshots
│   ├── VISION.md                # Project vision
│   ├── ARCHITECTURE.md          # This file
│   ├── CORE.md                  # Download engine docs
│   ├── CLI.md                   # CLI documentation
│   ├── EXTENSION.md             # Browser extension
│   ├── multi-mirror.md          # Multi-source downloads
│   ├── TRANSLATING.md           # Adding and updating languages
│   ├── DEVELOPMENT.md           # Setup and checks
│   ├── INSTALL.md               # Installing on each platform
│   ├── RELEASE.md               # Release process
│   ├── MICROSOFT_STORE.md       # MSIX package
│   ├── REBRANDING.md            # Plan for a new name
│   ├── PLUGIN_SYSTEM.md         # Plugin proposal (not implemented)
│   └── AI_GUIDELINES.md         # Guidelines for AI assistants
│
├── Cargo.toml                   # Workspace Cargo.toml
├── pnpm-workspace.yaml          # pnpm workspace config
├── package.json                 # Root package.json
└── README.md
```

## 🔧 Technology Stack

### Frontend
| Technology | Purpose |
|------------|---------|
| React 19.1.5 | UI Framework |
| TypeScript | Type Safety |
| Tailwind CSS | Styling |
| shadcn/ui | Component Library |
| Hugeicons | Icons (free Stroke Rounded set, through `components/ui/icons.tsx`) |
| Geist, Vazirmatn | Bundled fonts |
| i18next | Translations |
| Zustand | State Management |
| Framer Motion | Animations |
| @dnd-kit | Drag and Drop |
| TanStack Virtual | List Virtualization |

### Backend (Rust)
| Technology | Purpose |
|------------|---------|
| Tauri v2 | Desktop Framework |
| tokio | Async Runtime |
| reqwest | HTTP Client |
| librqbit | BitTorrent |
| sqlx | Database (SQLite) |
| keyring | OS credential store |
| serde | Serialization |
| thiserror | Error Handling |

## 🏛️ System Architecture

```
┌──────────────────────────────────────────────────────────────────┐
│                         Desktop App                              │
├──────────────────────────────────────────────────────────────────┤
│  ┌───────────────────────────────────────────────────────────┐   │
│  │                    React Frontend                         │   │
│  │  ┌─────────┐ ┌─────────┐ ┌─────────┐ ┌─────────┐          │   │
│  │  │ Sidebar │ │Downloads│ │ Dialogs │ │Settings │          │   │
│  │  └────┬────┘ └────┬────┘ └────┬────┘ └────┬────┘          │   │
│  │       │           │           │           │               │   │
│  │  ┌────┴───────────┴───────────┴───────────┴─────┐         │   │
│  │  │              Zustand Stores                  │         │   │
│  │  │  downloads | queues | settings | ui          │         │   │
│  │  └──────────────────┬───────────────────────────┘         │   │
│  └─────────────────────┼─────────────────────────────────────┘   │
│                        │ Tauri IPC                               │
│  ┌─────────────────────┼─────────────────────────────────────┐   │
│  │                Tauri Backend                              │   │
│  │  ┌──────────────────┴────────────────────────────┐        │   │
│  │  │              Commands & Events                │        │   │
│  │  └──────────────────┬────────────────────────────┘        │   │
│  │                     │                                     │   │
│  │  ┌──────────────────┴────────────────────────────┐        │   │
│  │  │              fdownly-core                       │        │   │
│  │  │  ┌────────┐ ┌───────┐ ┌────────┐ ┌───────┐    │        │   │
│  │  │  │Download│ │Torrent│ │Archives│ │Queues │    │        │   │
│  │  │  │ engine │ │engine │ │        │ │       │    │        │   │
│  │  │  └────────┘ └───────┘ └────────┘ └───────┘    │        │   │
│  │  └───────────────────────────────────────────────┘        │   │
│  └───────────────────────────────────────────────────────────┘   │
└──────────────────────────────────────────────────────────────────┘

┌──────────────────────────────────────────────────────────────────┐
│                           CLI                                    │
│  ┌───────────────────────────────────────────────────────────┐   │
│  │                    fdownly-core                             │   │
│  │  (Same core library, downloads run in the foreground)     │   │
│  └───────────────────────────────────────────────────────────┘   │
└──────────────────────────────────────────────────────────────────┘
```

## 📊 Data Models

### Download
```rust
pub struct Download {
    pub id: Uuid,
    pub url: String,
    pub final_url: Option<String>,  // After redirects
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
    pub speed_limit: Option<u64>,  // bytes/sec
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub retry_count: u32,
    pub cookies: Option<String>,
    pub checksum: Option<Checksum>,
    pub torrent: Option<TorrentInfo>,  // Magnet links and .torrent files
}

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
```

### Queue
```rust
pub struct Queue {
    pub id: Uuid,
    pub name: String,
    pub color: String,         // Hex (lib/app-colors.ts)
    pub icon: Option<String>,  // Icon id (lib/queue-appearance.ts)
    pub max_concurrent: u32,
    pub speed_limit: Option<u64>,  // bytes/sec
    pub segment_count: Option<u32>,
    pub schedule: Option<Schedule>,
    pub post_action: PostAction,
    pub created_at: DateTime<Utc>,
}

pub struct Schedule {
    pub enabled: bool,
    pub start_time: Option<NaiveTime>,
    pub stop_time: Option<NaiveTime>,
    pub days: Vec<Weekday>,
}

pub enum PostAction {
    None,
    Shutdown,
    Sleep,
    Hibernate,
    Notify,
    RunCommand(String),
}
```

### Settings
```rust
pub struct Settings {
    pub default_download_path: PathBuf,
    pub max_concurrent_downloads: u32,
    pub default_segments: u32,
    pub global_speed_limit: Option<u64>,
    pub theme: Theme,
    pub dev_mode: bool,
    pub minimize_to_tray: bool,
    pub start_on_boot: bool,
    pub browser_integration_port: u16,
    pub remember_last_path: bool,
    pub max_retries: u32,
    pub retry_delay_seconds: u32,
    pub proxy: ProxySettings,
    pub temp_storage: TempStorageSettings,
    pub language: String,
    pub font: Option<String>,
    pub connection_limits: ConnectionLimits,
    pub torrent: TorrentSettings,
    pub delete_permanently: bool,
    pub site_rules: Vec<SiteRule>,
    pub keep_statistics: bool,
    pub network_adapter: Option<String>,
    // …
}

pub enum Theme {
    Light,
    Dark,
    System,
}
```

## 💾 Data Storage

### SQLite as Single Source of Truth

Everything except the queues is stored in SQLite (`downloads.db`):

| Table | Purpose |
|-------|---------|
| `downloads` | Download records with metadata |
| `segments` | Per-download segment progress |
| `settings` | Application settings (single row) |
| `download_mirrors` | Extra sources per download |
| `download_scheduling` | Manual order and priority |
| `packages`, `package_members` | Packages and their downloads |
| `extraction_tasks`, `extraction_policy` | Unpack tasks and defaults |
| `site_credentials` | Saved logins |
| `statistics` | Totals per day and site |
| `remembered_archive_passwords` | Names of saved archive passwords, never the passwords |

**Queues** are JSON files in `queues/`. The `.torrent` metadata of added torrents is
kept in `torrents/`.

The data folder is `com.feguens.fdownly` in the system's application-data folder, or
`data` next to the program in portable mode. Categories, view preferences and the
after-downloads action are kept by the frontend in local storage.

**Passwords** live in the OS credential store (`secrets.rs`). Without one,
saved logins fall back to the database and archive passwords are kept in
memory for the session only.

### Data Flow

```
┌──────────────────────────────────────────────────────────────┐
│                     Frontend (React)                         │
│  ┌──────────────────────────────────────────────────────┐    │
│  │              Zustand Stores (in-memory)              │    │
│  │   downloads | queues | settings (synced from SQLite) │    │
│  └────────────────────────┬─────────────────────────────┘    │
│                           │ Tauri IPC                        │
│  ┌────────────────────────┴─────────────────────────────┐    │
│  │                 Tauri Commands                       │    │
│  │  get_settings() / update_settings()                  │    │
│  │  get_downloads() / add_download() / ...              │    │
│  └────────────────────────┬─────────────────────────────┘    │
└───────────────────────────┼──────────────────────────────────┘
                            │
┌───────────────────────────┼──────────────────────────────────┐
│                     Backend (Rust)                           │
│  ┌────────────────────────┴─────────────────────────────┐    │
│  │               FDownlyCore (fdownly-core)                 │    │
│  │   ┌───────────────────────────────────────────────┐  │    │
│  │   │        DownloadDatabase (persistence.rs)      │  │    │
│  │   │  ┌─────────┐ ┌──────────┐ ┌──────────┐        │  │    │
│  │   │  │downloads│ │ segments │ │ settings │        │  │    │
│  │   │  └─────────┘ └──────────┘ └──────────┘        │  │    │
│  │   └───────────────────────────────────────────────┘  │    │
│  └──────────────────────────────────────────────────────┘    │
│                           │                                  │
│                     SQLite (downloads.db)                    │
└──────────────────────────────────────────────────────────────┘
```

### Frontend Settings Sync

On app startup:
1. Frontend calls `get_settings()` Tauri command
2. Backend loads settings from SQLite
3. Frontend updates Zustand store with backend values
4. **SQLite is always the source of truth**

When user changes settings:
1. Frontend updates Zustand store
2. Frontend calls `update_settings()` Tauri command
3. Backend saves to SQLite

## 🔄 Event System

### Rust → Frontend Events
```rust
// Progress updates (throttled)
DownloadProgress { id, downloaded, total, speed, eta }
SegmentProgress { download_id, segment_index, downloaded }

// Status changes
DownloadStatusChanged { id, status, error? }
DownloadAdded { download }
DownloadUpdated { download }     // also carries live torrent numbers
DownloadRemoved { id }

// Queue events
QueueStarted { id }
QueueCompleted { id }

// Feature events
CredentialRequired { download_id, domain, url, status_code }
MirrorsChanged { download_id, set }
MirrorActivity { download_id, sources }
ExtractionUpdated { task }
ExtractionRemoved { id }

// System events
Error { message, context }
```

### Frontend → Rust Commands
```rust
// Download commands
add_download(url, destination, queue_id, category_id?, checksum?, ...) -> Download
pause_download(id) -> ()
resume_download(id) -> ()
cancel_download(id) -> ()
delete_download(id, delete_file: bool) -> ()

// Torrents
inspect_torrent(magnet | file_path) -> TorrentPreview
add_torrent(preview, selected, ...) -> Download
torrent_details(id) -> TorrentDetails          // trackers and peers
torrent_engine_status() -> TorrentEngineStatus
set_torrent_handler(...)                       // open magnet links with FDownly

// Videos
video_link_kind(url) -> "video" | "playlist" | null
look_up_video(page, playlist) -> video | playlist | pending   // pending: installing a tool
add_video(page, picks, destination, queue_id, start_later)
add_playlist(title, entries, quality, destination, queue_id, start_later)
finish_recording(id) -> ()                     // of a live stream; keeps the file

// Playing unfinished downloads
play_download(id) -> { url, sound_url?, name, stream, finished }
play_elsewhere(url, sound?) -> ()              // the system's player

// Many files behind one link
is_folder_link(url) -> bool
look_up_folder(url, deep) -> FolderListing
add_folder(title, files, destination, queue_id, start_later) -> usize

// Statistics and network adapter
get_statistics(days?) -> Statistics
clear_statistics() -> ()
network_adapters() -> Vec<NetworkAdapter>
missing_network_adapter() -> Option<String>

// Queue commands
create_queue(name, options) -> Queue
update_queue(id, options) -> Queue
delete_queue(id) -> ()
start_queue(id) -> ()
stop_queue(id) -> ()

// Bulk operations
probe_link(url, cookies, referrer) -> LinkInfo  // New Download dialog
probe_links(urls) -> Vec<LinkInfo>
add_downloads_batch(downloads, destination, queue_id, ...) -> Vec<Download>
move_downloads(download_ids, queue_id) -> ()
reorder_queue(queue_id, ordered_ids) -> Vec<DownloadScheduling>

// Packages and archives
create_package(options, member_ids) -> Package
extract_archive(archive_key, force) -> ExtractionTask

// Settings
get_settings() -> Settings
update_settings(settings) -> ()
export_data() -> String
import_data(data: String) -> ()

// Power actions
execute_post_action(action, command?) -> ()   // a queue's "run command" action
run_power_action(action) -> ()               // power off, sleep, hibernate (after the countdown)
supported_power_actions() -> Vec<String>
```

This is a selection; the full list is in `apps/desktop/src-tauri/src/lib.rs`.

Menu bar, toolbar and keyboard shortcuts share their commands through
`apps/desktop/src/lib/app-actions.ts`; external links come from
`apps/desktop/src/lib/links.ts`.

## 🎨 UI Component Architecture

### Layout
```
┌────────────────────────────────────────────────────────────┐
│  App menu (File Edit View Queues Window Help); not on macOS│
├────────────────────────────────────────────────────────────┤
│  Toolbar (Add Start Pause Stop Remove | Order | Queues …)  │
├────────────┬───────────────────────────────────────────────┤
│            │  Header (title | status | search | view)      │
│   Sidebar  ├───────────────────────────────────────────────┤
│            │                                               │
│  - Queues  │        Download list / Detailed table         │
│  - Categ.  │         (Virtualized, Sortable)               │
│  - Packages│  (Detailed view: inspector on the right,      │
│            │   opens on selection)                         │
│  - Link    ├───────────────────────────────────────────────┤
│  Collector │  Dev Console (dev mode only)                  │
│  - Unpack  │                                               │
│  tasks     │                                               │
├────────────┴───────────────────────────────────────────────┤
│  Status bar (counts | speeds | free space | speed limit)   │
└────────────────────────────────────────────────────────────┘
```

### Component Hierarchy
```
App
├── Layout
│   ├── AppMenuBar (Windows and Linux; macOS uses the native menu)
│   ├── MenuBar (toolbar)
│   ├── MainContent
│   │   ├── Sidebar (resizable)
│   │   │   ├── QueueList
│   │   │   ├── FolderList (categories)
│   │   │   ├── PackageList
│   │   │   └── LinkCollectorEntry, UnpackTasksEntry
│   │   └── Workspace (one of)
│   │       ├── Downloads: FilterBar + list or Detailed view (with the Inspector beside it)
│   │       ├── LinkCollectorView
│   │       └── UnpackTasksView
│   ├── Inspector (Detailed view, on selection): Package, Download (with a live speed graph), Mirrors or Torrent, Archive, Activity
│   ├── DevConsole (conditional)
│   └── StatusBar
├── Dialogs
│   ├── NewDownloadDialog
│   ├── AddTorrentDialog
│   ├── BatchImportDialog
│   ├── QueueManagerDialog, QueueDialog
│   ├── CategoryDialog
│   ├── SettingsDialog
│   ├── ArchivePasswordDialog
│   ├── CreatePackageDialog
│   ├── AboutDialog
│   ├── DocumentDialog (shortcuts, changelog, policies)
│   ├── AfterDownloadsDialog (power-action countdown)
│   └── ConfirmDialog
└── ContextMenu (empty area); rows and sidebar items have their own
```

### Colours and icons

- Theme colours are CSS variables in `styles/globals.css`, for light and dark.
- Every icon comes from `components/ui/icons.tsx`, so the set can be changed there.
- Queues and categories share `components/ui/color-picker.tsx`. They store a hex
  colour; `lib/app-colors.ts` draws the app's own palette with theme colours.

## 🔒 Error Handling

### Rust Errors
```rust
#[derive(Debug, thiserror::Error)]
pub enum FDownlyError {
    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),
    
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Download not found: {0}")]
    NotFound(Uuid),
    
    #[error("Invalid URL: {0}")]
    InvalidUrl(String),
    
    #[error("Resume not supported for this download")]
    ResumeNotSupported,
    
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    // ... see crates/fdownly-core/src/error.rs
}
```

### Frontend Error Handling
- All Tauri commands return `Result<T, String>`
- Errors displayed via toast notifications
- The engine retries network errors by itself (see [CORE.md](CORE.md#retries))

## 🚀 Performance Considerations

### Download Engine
- Segments per file: 4 by default, up to 16; files under 1 MiB use one
- Progress events: every 300 ms per segment; saved every 2 s
- Speed limits: each download pays its own (or its queue's) limit, then the
  global limit, which is one budget shared by all downloads
- Connections are capped in total and per host

### UI Performance
- Virtual scrolling for 1000+ items
- Memoized components with React.memo
- Writes to local storage are grouped

### Memory Management
- Stream downloads to disk (no full file in memory)
- Delete part files once they are merged
