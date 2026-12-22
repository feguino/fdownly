# Changelog

## [Unreleased]

### ✨ New Features

- **Rename…** and **Move to…** in a download's right-click menu, for finished downloads and for torrents. The file stays in the list, and Open File, Show in Folder and Play keep working at its new name and place. A torrent that is sharing keeps sharing from the new folder. For a torrent with several files, Rename renames its folder; a torrent with a single file renames the file, and goes on sharing it under the new name.
- Archive extraction has a fourth choice for files that already exist: **Ask me each time**. When an archive would write over files, extraction waits and shows them side by side, with the size and date of the file in the folder and in the archive, and which one is newer or larger. Choose Overwrite, Skip or Keep both for each file, or for all of them. Nothing is written until you continue; cancelling adds nothing to the folder. Choose **Decide later** to answer from Unpack tasks.
- Turning on Settings → Torrents → **Open magnet links and .torrent files with FDownly** opens Windows Settings at FDownly's Default apps page when Windows keeps another torrent app. Choose FDownly there; the switch shows the change when you come back. The Microsoft Store build has an **Open Windows Settings** button for the same purpose.

### Changed

- Extracted files keep the modified date stored in the archive (ZIP, 7z, RAR and tar), instead of the time of extraction.

### 🐛 Bug Fixes

- Changing the save location of a torrent in Show Info now moves its files too, instead of losing track of them.
- Downloads sent from the browser extension are put in their category again, such as Video for an `.mp4`. The name the browser knows is now used when the server's is missing, and a download whose real name arrives later is filed then. Extensions typed in a category with a dot or capitals, such as `.MP4`, now match too.

## [1.14.0] - 2026-12-22

### Changed

- New installs save files in Downloads by default. In List view, click a row to select it. Click the arrow on the right to show or hide details.
- List and Detailed views select the same way. Right-click a download to select it, or right-click one of several selected downloads to act on all of them. Click empty space to clear the selection. In List view, the details button above the list shows or hides the details of the selected download.

### ✨ New Features

- The browser extension pairs with FDownly by itself, without a code, in Chrome, Edge, Brave and Firefox: when it is installed, or at the next browser start if FDownly was installed after it. The extension's settings have a **Pair automatically** button. Portable copies, the Microsoft Store build and Opera still pair with the code. Uninstalling FDownly on Windows removes its registration with the browsers.
- Added Brazilian Portuguese, German, Hindi, Indonesian and Arabic to the desktop app, browser extension and website. The language menus show flags alongside native names. You can also choose a language during initial setup.
- In Detailed view, the details show a live graph of the last 60 seconds of speed, for a running download or for several selected downloads together. Several selected downloads also show their total size, progress, speed and time left.
- Deleting a download with its file now moves the file to the Recycle Bin (Trash on macOS and Linux). When that is not possible, such as on a network drive, FDownly says so and leaves the file alone. To delete files for good instead, turn on Settings → Downloads → **Delete files permanently**.
- The taskbar button (Windows), the Dock icon (macOS) and supporting Linux launchers show the overall progress of the running downloads.
- Settings → Site Rules: choose the number of connections, User-Agent, extra headers and proxy for a site. The headers go to that site only, never to a server it redirects to, and exports leave them out.
- View → **Statistics** shows how much you downloaded per day, how fast, from which sites and how many downloads finished. The numbers stay on your computer. You can clear them or turn them off.
- Settings → Proxy → **Network adapter** keeps downloads and torrents on one network adapter. Choose your VPN's adapter and they stop when the VPN drops, and continue when it is back.
- Paste the link of a video in New Download and choose its quality, sound and subtitles. Besides YouTube, Facebook and TikTok this works with Vimeo, Dailymotion, X, Instagram, Twitch, SoundCloud, Streamable, Rumble, Bilibili and TED, for public videos. These sites need yt-dlp, which FDownly can install. Copy-protected videos, as some on Vimeo, cannot be downloaded.
- Paste the link of a playlist, choose the videos and one quality for all of them. FDownly adds them as a package.
- The browser extension's video button also appears on video pages of Vimeo, X, Instagram, Twitch, Streamable, Rumble, Bilibili and TED. Its menu lists subtitles and, for a video opened from a YouTube playlist, **Whole playlist**.
- Paste the link of an "Index of" page, a GitHub release or a Hugging Face model, dataset or space and choose which of its files to download. Folders inside can be included and stay as they are, and checksums are used where the site gives them. FDownly adds the files as a package.
- **Play** a video or song while it downloads, torrents included, in FDownly or in another player. You can jump to parts that are not downloaded yet. DASH streams can be played once they are finished.
- Live streams are recorded, such as those of YouTube and Twitch and other HLS streams. The recording ends with the stream or when you choose **Finish recording**, and the file is kept either way. A pause leaves a gap only if the site no longer has that part. Copy-protected and DASH live streams cannot be recorded.
- The browser extension's video button also appears on Twitch channels, to record the live stream.

### 🐛 Bug Fixes

- HLS streams made of fragmented MP4 can be downloaded. They used to be refused.
- Messages about a lost or metered connection follow the app's language.
- In right-to-left languages, a window's close button no longer covers its icon.

## [1.13.1] - 2026-12-20

### ⚠️ Before You Update

- **Restart your browser after updating.** FDownly renews the extension files it set up; browsers load them at their next start. A ZIP installed by hand must be replaced by hand.
- **Windows: update yt-dlp for faster lookups.** If FDownly installed it before, choose **Check for Updates** and then **Update** in Settings → Dependencies. The version number may stay the same.

### ✨ New Features

- The first start offers to finish the setup: download the video tools (yt-dlp and FFmpeg) with progress, and add the browser extension. Both can be skipped and done later in Settings.
- Settings → Browser Integration lists the browsers on this computer. Choose one and FDownly starts it, prepares the extension and shows the steps that the browser wants you to confirm. The extension then pairs by itself.
- The browser extension speaks the app's language: popup, settings, right-click menu, notifications, and the video button and messages on web pages. It follows a change in the app at once and keeps the language while the app is closed.
- The app and the extension share the same icons. The video button and the messages on web pages carry the FDownly mark.

### ⚡ Performance

- The video button shows its qualities sooner. The lookup starts when the mouse rests on the button, and choosing a quality no longer repeats it.
- On Windows, FDownly installs the unpacked build of yt-dlp, which does not extract itself again on every use.

### 🐛 Bug Fixes

- The extension's popup shows downloads when the app uses a port other than 7899.
- The video button on web pages uses the same font on every site.
- A console window no longer flashes on Windows when you open the video button's menu or choose a quality.
- The bundled browser extension is renewed when the app is updated. It used to stay at the version it was first set up with.
- Downloads from sites that need a sign-in, such as SharePoint and OneDrive, no longer show the sign-in page (`download.aspx`) instead of the file. The link check now uses the browser's cookies and referrer, as the download does.
- The extension asks the app whether it can get the file before handing it over. If the site gives the app a web page or refuses it, the download stays in the browser and no dialog opens. Files the browser has already saved are not offered again.
- Cookies from the browser are no longer sent when the link in the New Download dialog is changed to another site.

## [1.13.0] - 2026-12-16

### ⚠️ Before You Update

- FDownly starts with a separate profile. Back up settings before switching, re-enter credentials and pair the extension again. See [migration notes](docs/REBRANDING.md).
- **Update and pair the browser extension.** Open Settings → Browser Integration and load the bundled extension within five minutes for automatic pairing. For manual pairing, enter the one-time code in the extension’s options. Until pairing succeeds, downloads stay in the browser.
- **The global speed limit now works.** It was saved but never enforced. If you set one in the past, downloads will slow down to it; change it from the status bar
- **Saved logins match more strictly.** `example.com` covers only that site; use `*.example.com` for its subdomains

### ✨ New Features

**Download Management**
- Downloads wait while offline and resume when connectivity returns. Enable Data Saver in Settings to also pause on detected metered connections.
- Choose 15, 30 or 60 minutes in the status bar speed menu. The saved limit returns when the timer ends or FDownly restarts.
- Undo entry removal for ten seconds, including bulk removal. Removing files from disk is immediate. Interrupted transfers return paused.
- For a failed signed HTTPS download, refresh the original page in the paired browser, keep that tab selected and choose **Renew link from browser**. The extension looks for one matching same-origin link. The app checks the file path and identifying parameters before resuming.

**Media Tools and Video Downloads**
- Recover interrupted media tool installations and detect truncated executables in newly installed releases. Update checks now follow the working fallback version.
- Use Settings → Dependencies to manage video tools, enable on-demand installation from the paired extension and check for updates in the background.
- Manage optional yt-dlp and FFmpeg installations with `fdownly tools`. The desktop app automatically detects these copies.
- Choose a quality for public YouTube, Facebook and TikTok videos from the paired browser extension. Adapted from [GovarJabbar’s contribution](https://github.com/novincode/dlman/pull/21/commits/7698665355710c27281575eda4969a792569dac9).
- YouTube videos now offer several audio choices: MP3 at 320, 192 or 128 kbps, M4A and Opus. MP3 and Opus need FFmpeg.
- The video download button is hidden while a video plays in fullscreen. Turn on **Show the video button in fullscreen** in the extension's settings to keep it.

**Detailed View, Packages and Inspector**
- A table view with resizable and optional columns, compact or comfortable rows, and keyboard navigation
- Group downloads into packages, with combined progress and an optional subfolder
- The inspector now sits to the right of the Detailed view's table, in the same card. It shows the selected download's progress and main actions at the top, and groups the details into Transfer, Organize, Location and Checksum. A button in the header shows or hides it. The List view has no inspector and still opens details in place.
- A status bar with download counts, total speed, free disk space and the speed limit

**Queue Order and Priority**
- Give downloads a priority, or move them to the top, up, down or to the bottom of their queue (Alt + arrow keys, Home and End)

**Archive Extraction**
- Extract ZIP, 7z, RAR, tar and gz/bz2/xz/zst files, including split and multi-part archives
- Extract by hand or automatically when all parts finish (off by default). Source archives are always kept
- Manage archive passwords in Settings ▸ Packages: add, show, edit and delete them. Every saved password is tried on encrypted archives, and FDownly asks when none of them works
- Follow progress in the Unpack Tasks view

**Download From Several Mirrors**
- Add mirrors to a download. With a checksum, all sources download parts of the file at once; without one, mirrors are used as a fallback
- Import Metalink files (`.meta4` and `.metalink`)

**Link Collector**
- Collect links, check their name, size and availability, then add them to a queue
- Import links from text or CSV files, and export them the same way
- Optional clipboard watching, off by default

**Safer Adding**
- Optional SHA-256, SHA-1 or MD5 checksum, verified when the download finishes
- Warnings for duplicate downloads and low disk space

**Settings and Languages**
- New General and Packages pages, and a Browser Integration page with connection status and diagnostics
- Connection limits per server (default 8) and in total (default 32)
- Change the global speed limit directly from the status bar
- Added Russian (thanks to Leostrange), and completed every other translation
- Portable mode on Windows: put a file named `portable.flag` next to the FDownly program to keep its data in a `data` folder there
- Back up and restore settings from the command line with `fdownly config backup` and `fdownly config restore`

### Changed

- Renamed DLMan to FDownly and refreshed the desktop, Microsoft Store, extension and website icons.
- Use the new fdownly CLI command and fdownly:// links. Existing dlman:// links still work.
- Moved release checks and issue links to [feguino/fdownly](https://github.com/feguino/fdownly).
- Updated the desktop app and browser extension from React 18 to React 19.1.5 to match the website.
- Redesigned in-page toasts in the extension and notifications in the desktop app to match the new look. Toasts are white cards (dark on dark systems) with an icon tile for each kind and a close button. In-page toasts also show a timer bar that pauses on hover, and errors stay for 6 seconds.
- The Detailed view's Name column shows only the file name. When the inspector takes space, the Name column narrows before the table scrolls sideways.
- Removed the selection bar above the downloads. Its actions are in the toolbar, the right-click menu and Edit → Select all.
- Narrowed the gap around the downloads area and used smaller corners.

### 🔒 Security

- The local server used by the browser extension accepted requests from any website, which could read your download list and session cookies. It now accepts only paired extensions
- Saved passwords moved from the database to the system credential store (Windows Credential Manager, macOS Keychain or the Secret Service). Without one, saved logins stay in the database and Settings says so
- Browser cookies are sent only to the site they came from, not to redirects or mirrors

### 🐛 Bug Fixes

**Downloads**
- Fixed corrupt, oversized files from servers that ignore partial requests
- A download restarts when the file on the server has changed, instead of mixing old and new parts
- Retries wait longer each time and respect the server's `Retry-After`
- Connections are no longer cut off after 2 minutes while data is still arriving
- Speed limits now count all data, and limits below 16 KB/s no longer hang the download
- Clearing a download's or queue's speed limit, or a download's category, now takes effect
- Retrying a download keeps its queue's speed limit
- Moving a download to another queue is now saved
- Fixed DASH streams with missing or wrong quality options

**App and Extension**
- Open File opens the file instead of its folder, including names with special characters
- Start on boot now works, starting in the tray, and only one copy of FDownly runs at a time (#18)
- Site exclusions also apply to video overlays and stream detection (#17)
- Added a workaround for startup failures on Linux with Wayland (#16)

### 🔧 Internal

- Release builds check that all versions match and publish `SHA256SUMS.txt`
- Added end-to-end download engine tests and a translation completeness check

## [1.11.1] - 2026-06-30

### 🐛 Bug Fixes

**Choose Where Temporary Download Files Are Stored** (#10)
- Downloads write their in-progress parts to a scratch folder before merging them into the final file. As of 1.11.0 that scratch always lived **next to the destination**, which made downloads to slow external drives (e.g. an HDD) much slower
- Added a **Temporary / Cache Storage** setting (Settings ▸ Downloads) so you can choose where scratch lives — on all platforms:
  - **Automatic** (new default): uses the fast system disk, automatically falling back to the destination drive only when the system disk can't hold the download. This fixes the slow-HDD regression (#10) without bringing back the system-disk-full failure that the destination scratch originally solved (#7)
  - **System disk**: always scratch on the app's data folder (the fast, pre-1.11 behavior)
  - **Next to the file**: keep scratch beside the final file (best for very large downloads to external drives)
  - **Custom folder**: point scratch at any folder you like, such as a fast SSD
- The temp location is now a single, well-defined policy resolved in one place, and the delete/cleanup path removes leftover parts from every candidate location

## [1.11.0] - 2026-06-28

### ✨ New Features

**Drag-to-Select in the Downloads List**
- Draw a selection box by dragging across empty space in the list to select multiple downloads at once — works in every view (All Downloads, a queue, or a category)
- Hold **Shift** while dragging to add the boxed items to your existing selection instead of replacing it
- The list auto-scrolls when you drag near the top or bottom edge, so you can select more than fits on screen
- New keyboard shortcuts in the list: **Ctrl/Cmd + A** selects everything in the current view, **Esc** clears the selection

**Smarter Link Importing**
- Drag-and-drop, paste, and the browser extension now share one consistent import path
- Pasting a multi-link selection (for example, a GitHub release asset list) now picks up every link, even when the links are hidden behind file names
- Dropping or pasting a link while the New Download or Batch Import dialog is already open now fills it in, instead of being silently ignored
- A drop that contains no links now shows a clear "No URLs found" message instead of doing nothing

**Refreshed New Download Dialog**
- Cleaner layout with a clearer header, a larger URL field, and a tidy detected-file card
- You can start a download right away without waiting for the file details to load — the size is detected in the background

### 🐛 Bug Fixes
- Fixed links being ignored when dropped onto the app while a download dialog was already open (the field stayed empty)
- Fixed inconsistent behavior where dragging selected links sometimes failed to open the import dialog

## [1.10.0] - 2026-06-28

### ✨ New Features

**Multi-Language Support (Internationalization)**
- The entire UI can now be shown in different languages — every screen, dialog, menu, toast, and even the native OS menu and system-tray labels are translatable
- Ships with English and a complete Persian (فارسی) translation
- Full right-to-left (RTL) layout support, applied automatically for RTL languages
- Language picker in Settings ▸ Appearance (defaults to English); switches instantly, no restart needed
- Native app menu and tray labels rebuild on the fly when the language changes
- Built on i18next — contributors can add a new language by dropping in a single translation file (see `docs/TRANSLATING.md`)

**Typography & Fonts**
- Bundled, fully-offline fonts (no external CDN): Inter for Latin, Vazirmatn for Persian/Arabic
- Each language maps to a recommended font automatically; CJK falls back to a system stack
- Optional font override in Settings ▸ Appearance (defaults to the language's recommended font)

**Linux AppImage Delta Updates**
- AppImages now embed update information (`.upd_info` section + companion `.zsync` file)
- AppImageUpdate / AppImageLauncher / AM can perform delta updates, downloading only the changed chunks instead of the whole image

### 🐛 Bug Fixes

**Temp Files Now Live on the Target Filesystem** (#7)
- Partial/segment files are written to a hidden `.dlman-cache` folder **inside the chosen destination**, instead of the system data directory (`~/.local/share/com.dlman.app/temp`)
- Large downloads (e.g. to an external drive) no longer fill up the system disk, and the final assembly is a same-filesystem copy rather than a cross-device transfer
- The scratch folder is cleaned up automatically when a download completes or is removed

### 🔧 Internal

- Language and font preferences persist in the SQLite settings store (single source of truth, same as theme), with a localStorage mirror to prevent a flash of the wrong language/direction on startup
- Unified all download entry points behind a single `auto_start` flag
- Added `i18next-parser` tooling (`pnpm i18n:extract`) to keep translation catalogs in sync
- Release workflow now supports prerelease builds: tags like `vX.Y.Z-beta.N` publish as GitHub prereleases and are kept out of the stable "latest" channel

## [1.9.2] - 2026-02-10

### ✨ New Features

**Cookie-Based Session Authentication**
- Browser extension now automatically reads session cookies for download URLs
- Enables authenticated downloads from sites that use cookie-based sessions (e.g. Rapidgator, file hosting services)
- Cookies are transparently passed from the browser to the download engine — no user interaction needed
- Works alongside existing HTTP Basic Auth credentials — both can be used simultaneously
- Cookies are persisted in the database and survive app restarts, pause/resume, and crash recovery
- Applied on all HTTP requests: URL probing (HEAD/GET), and every download segment

### � Bug Fixes

**Download Info Immediately Visible**
- "Download Later" now correctly shows the probed filename and file size in the download list
- Previously, downloads showed a URL-extracted name (or UUID-like string) until actually started
- Fixed by emitting `DownloadUpdated` event after applying probed metadata (filename, size, final URL)
- Applies to both single downloads and batch imports

**Firefox Addon Validation**
- Replaced `innerHTML` with safe DOM APIs in toast notification
- Eliminates "Unsafe assignment to innerHTML" validation warning

### �🔧 Internal

- Added `cookies` permission and `<all_urls>` host permission to browser extension manifest
- Extension reads cookies via `browser.cookies.getAll()` and formats as standard `Cookie` header
- Full pipeline: Extension → HTTP server → Tauri event → Frontend → Tauri command → Core → Database → Engine → HTTP request
- Added `cookies: Option<String>` field to `Download` struct with database migration
- `SegmentWorker` and `DownloadTask` inject `Cookie:` header on all outgoing requests
- Frontend `events.ts` parses structured event payloads (url, referrer, filename, cookies)
- `NewDownloadDialog` reads and forwards pending cookies to `add_download` command

## [1.9.1] - 2026-02-10

### ✨ New Features

**Download Selected Links**
- Right-click any text selection containing links → "Download selected links with DLMan"
- Automatically detects all `<a href>` elements and text URLs within the selection
- Single link → opens single download dialog; multiple links → opens batch import dialog

**In-Page Toast Notifications**
- Beautiful DLMan-branded toast notification slides in from the top-right corner
- Shown whenever downloads are intercepted or sent to DLMan from the browser
- Displays "Sent to DLMan — N links sent to download manager" with download icon
- Dark, modern design matching DLMan's navy/blue brand — auto-dismisses after 3.5s

### 🐛 Bug Fixes

**Extension Never Auto-Starts Downloads**
- Extension now opens the download dialog in the desktop app instead of auto-starting
- Single download → New Download dialog for user confirmation
- Bulk download ("Download all links") → Batch Import dialog
- macOS dock bounce + window focus when download arrives from browser extension

### 🔧 Internal

- Added `POST /api/show-dialog` and `POST /api/show-dialog/batch` endpoints
- Removed direct download creation from browser server — all downloads require user confirmation
- Browser server now holds `AppHandle` for Tauri event emission and window attention requests

## [1.9.0] - 2026-02-10

### ✨ New Features

**Site Logins & Saved Credentials**
- Save site login credentials per domain (IDM-inspired)
- Auto-apply saved credentials for authenticated downloads (HTTP Basic Auth)
- Auth detection during URL probe — amber warning shown in New Download dialog before starting
- Credential prompt dialog on 401/403 failures with "Sign In & Retry"
- Pre-fills existing credentials when they fail, with warning to update
- "Saved Logins" tab in Settings with full CRUD management
- Enable/disable individual credentials without deleting

**Queue Auto-Advance**
- Queue manager now automatically starts the next pending downloads when active ones complete
- Fills all available queue slots (respects max concurrent limit)
- Background listener watches for status changes in real-time

**Clear Filters Button**
- "Clear" button appears in the filter bar when any filter is active
- Resets status, queue, category, and search filters in one click
- Only shown when needed — hidden when all filters are at defaults

### 🐛 Bug Fixes
- Fixed critical overflow panic when downloading from auth-required URLs (size=0 causing u64 underflow)
- Fixed auth-required URLs not being detected during probe — now properly returns 401/403 status
- Fixed extension manifest version out of sync with app version

### 🎨 UI/UX Improvements
- Replaced native HTML `<select>` with shadcn `<Select>` component in Settings credential form
- Auth warning banner with shield icon in New Download dialog for protected URLs
- "Saved Logins" button in auth warning opens Settings directly

## [1.8.2] - 2026-01-07

### 🐛 Bug Fixes
- **Fixed critical overflow panic for unknown-size downloads**: Downloads from sources without Content-Length headers (like GitHub archives) now complete successfully instead of crashing
- **Fixed UI display issues for streaming downloads**: Segment progress bars and sizes now properly handle unknown-size downloads with "streaming" indicators
- **Added indeterminate progress animation**: Unknown-size downloads now show animated progress bars instead of stuck at 0%

### 🔧 Technical
- Improved merge logic to use actual file sizes for unknown-size downloads
- Enhanced segment worker to properly track and update download sizes when discovered during streaming
- Added safe arithmetic operations to prevent overflow in segment calculations

## [1.8.1] - 2026-01-07

### 🐛 Bug Fixes
- Fixed "delete file from disk" not actually deleting files - status was being changed to cancelled before checking if completed
- Fixed bulk delete not offering file deletion option - now properly checks for files on disk
- Fixed Linux build failing due to `open_devtools` not available in release builds

### 🔧 Technical
- File deletion now logs success/failure and continues with download removal even if file deletion fails
- Added proper `devtools` feature flag for Tauri builds

## [1.8.0] - 2026-01-07

### ✨ New Features
- Toast notification filtering: Users can now disable success, error, or info notifications in Settings
- Toast auto-dismiss: All notifications automatically dismiss after 3 seconds

### 🐛 Bug Fixes
- Fixed browser extension connection detection on macOS - now uses real-time pings instead of cached status
- Fixed UUID parsing error when adding single downloads - resolved issue with legacy category data stored as names instead of UUIDs

### 🎨 UI/UX Improvements
- Simplified dev menu - removed duplicate reset options
- Added "In-App Toasts" section in Settings dialog with granular notification controls

## [1.7.5] - 2026-01-06

### 🐛 Bug Fixes
- Fixed "delete download with file" not working - parameter name mismatch (deleteFile → delete_file)
- Speed limit slider in Download Info dialog now shows MB/s and GB/s instead of just KB/s
- Fixed Firefox extension not detecting desktop app connection
- Extension popup now auto-retries connection when opened
- Retry button in extension now properly updates UI state after reconnecting

## [1.7.4] - 2026-01-06

### 🐛 Bug Fixes
- Fixed DownloadInfoDialog scroll overflow on Windows
- Fixed batch import auto-starting downloads regardless of "Start immediately" setting
- Downloads now properly respect the start immediately toggle - when disabled, downloads stay in queued state
- Fixed emoji display on Windows - replaced with cross-platform Lucide icons for support reminder
- Improved release workflow to properly extract and display changelog in GitHub releases

## [1.7.3] - 2026-01-06

### 🐛 Bug Fixes
- **Fixed duplicate tray icons on macOS**: Tray icons no longer multiply when reloading the app. The system now properly reuses existing tray icons instead of creating duplicates.
- Fixed SupportReminder links not opening in Tauri context (now uses shell.open API)

### 🎨 UI Enhancements
- Added icons to FilterBar "All" states (Activity for status, ListTodo for queues, Folder for categories)
- Enhanced SupportReminder component with larger text and better positioning
- Category icons now display correctly in sidebar (Music, Videos, Documents, etc.)

## [1.7.2] - 2026-01-05

### 🐛 Bug Fixes
- Fixed race condition in download manager preventing multiple concurrent starts
- Fixed move_download_file parameter naming (snake_case for backend)
- Added DevTools toggle shortcut (Cmd+Alt+D) when dev mode enabled
- Fixed add_download dependency array in NewDownloadDialog
- Emit DownloadUpdated event after moving file to keep UI in sync

## [1.7.0] - 2025-01-26

### ✨ New Features

**App Badge for Active Downloads**
- macOS dock badge shows count of active downloads
- Clear indicator when downloads are in progress

**Console Log Management**
- Per-type log limits (info, warn, error, debug)
- Configurable limits in Settings > Advanced (dev mode)
- Prevents memory bloat from excessive logging

**Selection Mode Improvements**
- Checkboxes only appear when in selection mode
- Right-click "Select" option to enter selection mode
- Cleaner list appearance by default

### 🎨 UI Enhancements
- Improved download loading animation (lightweight CSS spinner)
- Wider sidebar with better overflow handling
- Dialogs now properly block interaction behind them
- Play/pause buttons feel instant with optimistic updates

### ⚡ Performance
- Segments now use cached CDN URL to avoid redirect overhead on resume
- Reduced HTTP requests when resuming downloads from GitHub/CDN sources

### 🐛 Bug Fixes
- Fixed download status not updating when starting immediately
- Fixed keyboard shortcuts firing through open dialogs
- Fixed sidebar horizontal overflow issues

## [1.5.0] - 2026-01-04

### ✨ New Features

**Queue Scheduling**
- Schedule queues to start/stop at specific times
- Select active days of the week
- Countdown timer shows time until next scheduled start
- Background scheduler automatically starts/stops queues

**Auto-Updates**
- In-app update notifications with badge indicator
- One-click update download and install
- Version check on startup and manual refresh

**Post-Download Actions**
- Execute actions when queue completes: Sleep, Shutdown, Hibernate
- Run custom commands after downloads finish
- Native OS notifications for download events

**Batch Import Improvements**
- Drag & drop multiple URLs at once
- Parse URLs from clipboard (supports various formats)
- HTML page detection and filtering
- Remember preferences (hide HTML, start immediately)

**Network Monitoring**
- Real-time network usage graph in sidebar
- Upload/download speed visualization
- Current connection speed display

### 🎨 UI Enhancements
- Redesigned MenuBar with smart context menus
- Keyboard shortcuts for time picker (arrows, number input)
- Auto-select current queue when adding downloads
- Improved About dialog placement
- Better queue list with schedule indicators

### 🐛 Bug Fixes
- Queue schedule weekdays now save correctly
- System tray icon permissions fixed
- Notification permissions improved
- Fixed various serialization issues

### 📚 Documentation
- Expanded macOS installation guide
- Added troubleshooting section
- Updated architecture documentation

## [1.3.1] - 2026-01-02

### Fixed
- Toast notifications now respect dark/light theme system preference
- Windows "Open Folder" opening wrong directory
- Speed limiter preventing multi-segment bursting
- Duplicate toast notifications appearing
- Sidebar download title overflow truncation
- NewDownloadDialog not re-probing URL on reopen
- Cmd+Shift+Q shortcut conflicting with macOS

### Added
- Confirmation dialog for "Clear Completed" action with blue button
- System theme detection and reactive updates for notifications

## [1.3.0] - 2026-01-02

### Changed
- Settings now stored in SQLite (single source of truth)
- Segment count uses app settings properly

### Added
- Per-download speed limits
- Auto-retry for failed downloads
- Real-time segment visualization

### Fixed
- UI freezing during downloads
- Queue speed limits not applying
- Pause/resume issues
- Segment count ignoring settings

## [1.1.0] - 2025-12-15

- Multi-segment parallel downloads
- Queue management with speed limits
- Pause/resume support
- Dark/light themes
- Drag and drop

## [1.0.0] - 2025-12-01

- Initial release

