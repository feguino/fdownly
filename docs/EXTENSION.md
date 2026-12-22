# Browser Extension

The FDownly browser extension provides seamless integration between your web browser and the FDownly desktop application. It allows you to capture downloads from your browser and send them to FDownly for faster, more reliable downloading.

## Features

- **Automatic Download Interception**: Automatically intercepts browser downloads and sends them to FDownly
- **Context Menu Integration**: Right-click on any link to download it with FDownly
- **Batch Downloads**: Download all links on a page at once
- **Video Detection & Download**: IDM-style overlay button on detected videos with quality selection
- **HLS/DASH Support**: Detects and downloads streaming video (m3u8, mpd)
- **Magnet Links**: Opens clicked magnet links in FDownly's Add Torrent window; without FDownly, the browser handles them
- **Per-Site Settings**: Disable FDownly on specific websites
- **Real-time Status**: Shows connection status and active downloads in the popup

## Architecture

### Communication Flow

```
Browser Extension  <-->  Desktop App (Browser Server)  <-->  FDownly Core
     |                          |
     |   HTTP/WebSocket         |
     |   (localhost:7899)       |
     |                          |
     v                          v
  Content Script           Window Manager
     |                          |
     v                          v
  Background Script       New Download Dialog
```

### Components

1. **Background Script** (`src/entrypoints/background.ts`)
   - Manages extension lifecycle
   - Handles download interception
   - Communicates with the desktop app
   - Sets up context menus

2. **Content Script** (`src/entrypoints/content.ts`)
   - Runs on web pages
   - Detects downloadable links
   - **Video Detection**: Observes DOM + network for media streams
   - **Video Overlay**: Shows IDM-style download button on detected videos
   - Handles deep link opening for dialogs
   - Collects page information

3. **Popup** (`src/entrypoints/popup/`)
   - Shows extension status
   - Displays active downloads
   - Allows quick configuration

4. **API Client** (`src/lib/api-client.ts`)
   - WebSocket and HTTP client for desktop app communication
   - Handles request/response matching
   - Manages connection lifecycle
   - Media download requests (`POST /api/media/download`)

5. **Video Detector** (`src/lib/video-detector.ts`)
   - DOM Observer: Watches `<video>`, `<source>`, `<audio>` elements
   - Network Intercept: Hooks XHR/fetch for `.m3u8`/`.mpd`/`.mp4` URLs
   - Event Listeners: Captures `loadedmetadata`/`canplay` events
   - Deduplication and classification by protocol

6. **Video Overlay** (`src/lib/video-overlay.ts`)
   - Sticky floating download button (IDM-style) on detected videos
   - Quality picker dropdown for multi-variant streams
   - Scoped styles to avoid CSS conflicts with page
   - Repositions on scroll/resize

7. **HLS Parser** (`src/lib/hls-parser.ts`)
   - Lightweight m3u8 master playlist parser
   - Extracts quality variants for the quality picker UI
   - Runs in content script (no server roundtrip for variant listing)

### Video Detection Flow

```
Page loads
    │
    ├── VideoDetector starts
    │   ├── Scans existing <video> elements
    │   ├── Observes DOM mutations (new elements)
    │   ├── Hooks XHR/fetch (network sniffing)
    │   └── Listens for loadedmetadata events
    │
    ├── Media URL detected (.mp4, .m3u8, .mpd)
    │   ├── Classified by protocol (direct/hls/dash)
    │   ├── Deduplicated by base URL
    │   └── For HLS: master playlist fetched & parsed
    │
    ├── VideoOverlayManager
    │   ├── Finds the associated <video> element
    │   ├── Creates floating download button
    │   ├── If multi-quality: shows dropdown picker
    │   └── Positioned top-right of video element
    │
    └── User clicks download
        ├── Content script → background (media-download message)
        ├── Background → desktop app (POST /api/media/download)
        └── Desktop app opens download/media dialog
```

### Desktop App Integration

The extension communicates with the desktop app through a local HTTP/WebSocket server running on `localhost:7899` (configurable).

#### Pairing

Since 1.13.0 the extension must be paired before the app accepts it. It pairs
by itself where it can (native messaging, below); otherwise with a code:

1. In FDownly, open **Settings ▸ Browser Integration** and click **Pair browser**.
   The app shows a one-time code, valid for 5 minutes and 5 wrong tries.
2. In the extension's options page, enter the code. The extension sends it to
   `POST /pair` and receives a token, which it keeps in extension storage.
3. Every other request carries the token: `Authorization: Bearer <token>`, or
   for the WebSocket the `dlman.token.<token>` subprotocol (browsers cannot set
   headers on a WebSocket).

Revoking in Settings replaces the token, so every paired browser must pair again.
The token is kept in `browser-pairing.json` in the app data folder and is never logged.

#### Pairing without a code (native messaging)

At every start, the installed app registers itself with the browsers as the
native messaging host `com.feguens.fdownly` (`src-tauri/src/native_host.rs`):

- Windows: a per-user registry key for Chrome, Edge, Chromium, Brave and Firefox
  that names a registration file in the app data folder (`native-messaging/`).
- macOS and Linux: a registration file in the `NativeMessagingHosts` folder of
  each installed browser (`native-messaging-hosts` for Firefox).

The registration allows only FDownly's extension: the Chromium ID and the
Firefox add-on ID in `apps/extension/native-host.json`, which the app and the
extension both read. When the extension asks, the browser starts FDownly in host
mode: it answers one `{"type":"pair"}` message with the port and the token from
the app data folder, and exits without a window. The app counts the browser as
paired when the token is first used.

The extension asks when it is installed, at a browser start if it was installed
before the app and has not paired since, and when you click **Pair automatically**
in its options. A forgotten or revoked pairing never asks again by itself.

Portable copies and the Microsoft Store build do not register, and Opera is not
covered: they pair with the code. A copy loaded through `setup.json` (the
first-run setup) still pairs with the code in that file when native messaging
is not available.

Uninstalling removes the registration on Windows: the NSIS and MSI uninstallers
run `FDownly --unregister-browsers` (`src-tauri/windows/hooks.nsh` and
`browser-cleanup.wxs`). It deletes the registry keys that still name FDownly's
registration files, and the files. Updates skip this, since the new version
keeps the registration. macOS and Linux have no per-user uninstall step: a
leftover registration only names a program that is gone, and the extension then
pairs with the code.

The Chromium ID is fixed by the public key in `native-host.json` (`chromiumKey`,
added to the Chromium manifest only). Keep the matching private key outside the
repository: upload it as `key.pem` in the ZIP on the first Chrome Web Store
upload to keep the same ID there. Edge Add-ons assigns its own ID; add it to
`chromiumIds` once the extension is listed.

#### Endpoints

| Method | Path | Description |
|--------|------|-------------|
| GET | `/ping` | Health check and the app's language, as `{"language":"es"}` (no token needed) |
| POST | `/pair` | Exchange the one-time code for the token (no token needed) |
| GET | `/api/status` | Get app status |
| GET | `/api/queues` | List download queues |
| GET | `/api/downloads` | List all downloads |
| POST | `/api/can-fetch` | Check whether the app gets the file for a link, or only a web page |
| POST | `/api/show-dialog` | Request to show the new download dialog |
| POST | `/api/show-dialog/batch` | Show the batch dialog for several links |
| POST | `/api/torrent` | Open a magnet link in the Add Torrent window |
| POST | `/api/media/download` | Download a detected media stream (direct/HLS/DASH) |
| POST | `/api/social/resolve` | Look up the qualities and subtitles of a video page |
| POST | `/api/social/download` | Download one of them to the default folder |
| POST | `/api/social/open` | Show a video or playlist in the app's own window |
| POST | `/api/downloads/:id/pause` | Pause a download |
| POST | `/api/downloads/:id/resume` | Resume a download |
| POST | `/api/downloads/:id/cancel` | Cancel a download |
| WS | `/ws` | WebSocket for real-time updates |

#### Show Dialog Flow

When the extension intercepts a download, it:

1. Asks `/api/can-fetch` whether the app gets the file, with the link's cookies and
   referrer. If the site answers with a web page (such as a sign-in form) or a
   refusal, the download stays in the browser and no dialog opens. A busy server
   or a missing answer does not count as a refusal
2. Leaves the file alone if the browser has saved it in the meantime
3. Sends a request to `/api/show-dialog` with the URL, cookies and referrer. The
   browser's own download is cancelled only after the app accepts; files a page
   creates itself (`blob:` and `data:` links) are always left to the browser
4. The desktop app opens the New Download dialog and reads the file's name and size
   with the same cookies and referrer
5. User can configure the download (destination, queue, etc.)
6. User clicks "Start Download" or "Download Later"

This flow ensures the user always has control over:
- Where to save the file
- Which queue to use
- Whether to start immediately or queue for later

### Deep Links

FDownly supports deep links for integration:

- `fdownly://add-download?url=<encoded-url>` - Opens the new download dialog with the specified URL
- `magnet:` links - Open the Add Torrent dialog, once FDownly is set as their handler in Settings ▸ Torrents

## Installation

Choose your browser at the first start of FDownly, or later in **Settings → Browser Integration**. FDownly writes the extension's files, starts the browser and shows the address and folder to paste. Load the extension within five minutes to pair automatically. For a source build, follow the steps below.

Browsers do not let an installer add the extension silently. [Chrome](https://developer.chrome.com/docs/extensions/how-to/distribute/install-extensions) accepts extensions from other programs only when they are in the Chrome Web Store, and still asks the user to enable them. [Firefox](https://extensionworkshop.com/documentation/publish/distribute-for-desktop-apps/) needs a signed add-on that the user confirms. Chrome and Edge also ignore `chrome://extensions` when another program opens it, so the address has to be pasted.

### Chrome/Edge (Chromium-based)

1. Build the extension: `pnpm ext:build`
2. Open `chrome://extensions`
3. Enable "Developer mode"
4. Click "Load unpacked"
5. Select the `apps/extension/dist/chrome-mv3` directory

### Firefox 109 or later

1. Build the extension: `pnpm ext:build:firefox`
2. Open `about:debugging#/runtime/this-firefox`
3. Click "Load Temporary Add-on"
4. Select `apps/extension/dist/firefox-mv2/manifest.json`. Firefox removes temporary extensions on restart.

## Development

### Setup

```bash
# Install dependencies
pnpm install

# Start development mode (Chrome)
pnpm ext:dev

# Start development mode (Firefox)
pnpm ext:dev:firefox
```

### Building

```bash
# Build for Chrome
pnpm ext:build

# Build for Firefox
pnpm ext:build:firefox

# Run the tests
pnpm --filter @fdownly/extension test
```

### Project Structure

```
apps/extension/
├── src/
│   ├── entrypoints/
│   │   ├── background.ts      # Background service worker
│   │   ├── content-early.ts   # Injects the media hook before the page runs
│   │   ├── content.ts         # Content script + video detection init
│   │   ├── options/           # Options page
│   │   └── popup/             # Extension popup
│   ├── lib/
│   │   ├── api-client.ts      # Desktop app communication
│   │   ├── hls-parser.ts      # Lightweight HLS manifest parser
│   │   ├── media-hook.ts      # Watches the page's fetch, XHR and MSE calls
│   │   ├── media-types.ts     # Media detection TypeScript types
│   │   ├── site-rules.ts      # Per-site exclusions
│   │   ├── storage.ts         # Extension storage helpers
│   │   ├── utils.ts           # Utility functions
│   │   ├── video-detector.ts  # DOM + network media detection engine
│   │   └── video-overlay.ts   # IDM-style overlay UI on videos
│   ├── styles/
│   │   └── globals.css        # Global styles
│   └── types/
│       └── index.ts           # TypeScript types
├── public/
│   └── icon/                  # Extension icons
├── wxt.config.ts              # WXT configuration
├── tailwind.config.js         # Tailwind CSS configuration
└── package.json
```

## Configuration

### Extension Settings

Access extension settings through the popup or options page:

- **Enable/Disable**: Toggle download interception
- **Port**: Desktop app port (default: 7899)
- **Auto-intercept**: Automatically intercept browser downloads
- **Fallback to browser**: Use browser downloads when FDownly is not running
- **Show notifications**: Display notifications for download events
- **Intercept patterns**: File patterns to intercept (e.g., `.zip`, `.exe`)

### Per-Site Settings

Right-click on a page and select "Disable FDownly on this site" to prevent interception for specific websites.

## Troubleshooting

### Extension Not Connecting

1. Ensure FDownly desktop app is running
2. Check that the port matches (default: 7899)
3. Check that the extension is paired (Settings ▸ Browser Integration in the app, and the extension's options page); pair it again after revoking or reinstalling
4. Look for error badge ("!") on the extension icon
5. Check browser console for connection errors

### Downloads Not Being Intercepted

1. Verify "Auto-intercept" is enabled
2. Check that the file type matches intercept patterns
3. Ensure the site is not in the disabled list
4. Verify the download URL is accessible
5. Some files stay in the browser on purpose: those the site gives only to the
   browser (one-time links, form downloads, some sign-ins) and small files it has
   already saved

### The App Shows a Web Page Instead of the File

The site needs a sign-in. Start the download in the browser where you are signed
in, so the extension can pass the cookies. Links pasted into FDownly and batch
downloads are sent without cookies.

### Deep Links Not Working

1. Ensure the FDownly app is registered as protocol handler
2. On macOS: Check System Settings > Default Apps
3. On Windows: Check Default Apps in Settings
4. Try restarting the desktop app

## Security

- The extension only communicates with `localhost`
- No data is sent to external servers
- All communication is local to your machine
- The browser server is bound to `127.0.0.1` only
- Every request except `/ping` and `/pair` needs the pairing token
- The native messaging host gives the token only to the extension IDs in `native-host.json`, which the browser checks before starting it
- The `Host` header must be the loopback address and port, which blocks DNS rebinding
- A request with an `Origin` must come from a browser extension, so web pages cannot call the API
- Responses never include cookies, full URLs or local paths
- Cookies are sent only to the site they belong to. For downloads, other sites get
  only the origin of the page as the referrer

## Public video downloads

Pair the extension with FDownly and open a public YouTube video or Short, Facebook video or reel, TikTok video, or a video page on Vimeo, X, Instagram, Twitch (channels that are live, recordings and clips), Streamable, Rumble, Bilibili or TED. Select **Download this video** next to the player, then choose a quality or subtitles. FDownly saves the file in the default download folder. For a video opened from a YouTube playlist, **Whole playlist** opens the playlist in FDownly, where you choose its videos. Only download media you have permission to save.

The extension sends the page URL and quality selection to the desktop app. It does not send browser cookies for this feature. Private and login-only videos are unsupported. An excluded site or disabled extension hides the button.

For other sites FDownly supports, such as Dailymotion and SoundCloud, right-click a link and choose **Download with FDownly**, or paste it in New Download. `lib/social-links.ts` decides where the button appears; the app's list is in `crates/fdownly-core/src/social/other.rs`.

### Installing video tools

In **Settings → Dependencies**, install a managed copy or use the tools already on your system. Installing, updating, rolling back and removing tools takes effect immediately. Click **Save Changes** to apply these two optional settings.

- **Install missing tools automatically** downloads yt-dlp when you request qualities of any site but Facebook, and FFmpeg when you select a format with separate audio. Leave the quality menu open to continue after installation. Closing the menu stops waiting for the video but lets the desktop finish installing the tool.
- **Check for updates in the background** checks managed yt-dlp daily and FFmpeg every 30 days while the app runs. The desktop app announces available updates and lists them in Dependencies. Click Update to install.

Automatic installation also covers FFmpeg when a desktop HLS or DASH download needs to merge separate tracks. Simultaneous requests for the same tool share one installation.

Both settings start off. Microsoft Store builds disable managed downloads. On macOS, install FFmpeg on PATH. For other installation options, use [the CLI tool manager](CLI.md#optional-video-tools) to install yt-dlp and FFmpeg, or install them on the desktop PATH. FFmpeg is needed for qualities with separate audio and video tracks. FDownly combines those tracks before reporting completion. If a signed link expires, reopen the menu and select the quality again.

Adapted from [GovarJabbar’s DLMan contribution](https://github.com/novincode/dlman/pull/21/commits/7698665355710c27281575eda4969a792569dac9).
