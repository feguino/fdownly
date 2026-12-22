<h1 align="center"><img src="docs/images/banner.svg" alt="FDownly" width="100%"></h1>

<p align="center">
  <strong>A fast, reliable, open-source download manager.</strong><br>
  Multi-segment downloads • Torrents • Archive extraction • Windows, macOS and Linux
</p>

<p align="center">
  <a href="https://github.com/feguino/fdownly/releases">
    <img src="https://img.shields.io/github/v/release/feguino/fdownly?style=flat-square" alt="Release">
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square" alt="License: MIT">
  </a>
  <a href="https://github.com/feguino/fdownly/stargazers">
    <img src="https://img.shields.io/github/stars/feguino/fdownly?style=flat-square" alt="Stars">
  </a>
  <a href="https://github.com/feguino/fdownly/issues">
    <img src="https://img.shields.io/github/issues/feguino/fdownly?style=flat-square" alt="Issues">
  </a>
</p>

<p align="center">
  <a href="https://github.com/feguino/fdownly/releases"><strong>📥 Download</strong></a> •
  <a href="docs/INSTALL.md"><strong>📖 Install Guide</strong></a> •
  <a href="CHANGELOG.md"><strong>📋 Changelog</strong></a> •
  <a href="CONTRIBUTING.md"><strong>🤝 Contributing</strong></a>
</p>

---

[Website](https://fdownly.feguens.com) · [Migration guide](docs/REBRANDING.md)

## What is FDownly?

FDownly is a **free, open-source download manager** with a Rust engine and a light desktop app built on Tauri. It downloads files in several parts at once, handles torrents, unpacks archives and keeps your downloads organized in queues, categories and packages.

<p align="center">
  <img src="docs/images/list-light.png" alt="FDownly's list view in the light theme" width="800">
</p>

<p align="center">
  <img src="docs/images/detailed-dark.png" alt="FDownly's detailed table view in the dark theme" width="800">
</p>

---

## Features

### ⚡ Downloads
- Several connections per file, with limits per server (8 by default) and in total (32)
- Pause and resume at any time. After a crash or restart, unfinished downloads are kept, paused, with their progress
- Automatic retries that wait longer each time and respect the server's `Retry-After`
- Optional SHA-256, SHA-1 or MD5 check when a download finishes
- Several mirrors for one file, and Metalink files (`.meta4`, `.metalink`)
- All files of an "Index of" page, a GitHub release or a Hugging Face repository, or the ones you choose
- File links from MEGA, MediaFire, Google Drive, Dropbox and Pixeldrain
- Streaming video (HLS and DASH) through the browser extension (videos with separate sound, such as most DASH ones, need `ffmpeg` installed)
- Speed limits per download, per queue and for the whole app
- HTTP proxy support, from the system or set by hand (not for torrents)
- Rules per site: connections, User-Agent, headers and proxy
- Keep downloads and torrents on one network adapter, such as a VPN's; they stop when it drops
- Local statistics: how much, how fast, from which sites and how reliably

### 🎬 Video
- Paste a video link and choose quality, sound only or subtitles: YouTube, Facebook, TikTok, Vimeo, Dailymotion, X, Instagram, Twitch, SoundCloud, Streamable, Rumble, Bilibili and TED (public videos; most need `yt-dlp`, which FDownly can install)
- Whole playlists, with the videos you choose
- Record live streams, and stop when you like
- Play videos and music while they download, torrents included

### 🧲 Torrents
- Magnet links and `.torrent` files; choose which files to download
- Share back up to a ratio you set, with an upload limit and a maximum number of torrents sharing at once
- Peers, trackers and per-file progress in the inspector
- No port is opened until you add your first torrent

### 🗂️ Organization
- Queues with their own colour, icon, schedule, speed limit and number of simultaneous downloads
- Priorities and manual order inside a queue
- Categories with their own file types and download folders
- Packages that group related downloads, with combined progress
- Link Collector: gather links, check their name, size and availability, then add them to a queue
- Import and export links as text or CSV; optional clipboard watching
- Warnings for duplicate downloads and low disk space
- Deleting a download with its file moves the file to the Recycle Bin (Trash on macOS and Linux), unless you choose to delete for good

### 📦 Archives
- Extract ZIP, 7z, RAR, tar and gz/bz2/xz/zst files, including split and multi-part archives
- Extract by hand, or automatically when all parts finish (off by default). Source archives are always kept
- Saved archive passwords are tried on encrypted archives

### ⏱️ Automation
- Start and stop queues at set times on chosen days
- When a queue finishes: notify, sleep, shut down, hibernate or run a command
- When all downloads finish: power off, sleep or hibernate
- Power actions show a 60-second countdown you can cancel

### 🎨 Interface
- A simple list, or a detailed table with resizable and optional columns
- Light and dark themes, following the system if you like
- An inspector with package, download, mirror or torrent, archive and activity details, and a live graph of download speed over the last minute
- Overall progress on the taskbar button (Windows), the Dock icon (macOS) and supporting Linux launchers
- Keyboard shortcuts for most actions (`Ctrl+/` lists them)
- Portable mode on Windows: put a file named `portable.flag` next to the program

### 🔐 Privacy and security
- Passwords for sites and archives go to the system credential store (Windows Credential Manager, macOS Keychain or the Secret Service)
- The browser extension pairs with the app on your computer by itself, or with a one-time code, and talks only to your own computer
- Cookies are sent only to the site they came from, never to mirrors

### 🌐 Languages

English, Spanish, French, Russian, Persian (فارسی), Simplified Chinese (简体中文), Brazilian Portuguese (Português do Brasil), German (Deutsch), Hindi (हिन्दी), Indonesian (Bahasa Indonesia), and Arabic (العربية). See [Translating](docs/TRANSLATING.md) to add or improve one.

---

## Download

**FDownly 1.14.0** (December 21, 2026) includes the browser extension. The first start helps you add it and download the video tools; both are also in **Settings**. If switching from DLMan, read the [migration notes](docs/REBRANDING.md).

New installs save files in Downloads by default. In List view, click a row to select it. Click the arrow on the right to show or hide details.

Choose your platform on the [Releases page](https://github.com/feguino/fdownly/releases).

| Platform | Files |
|----------|-------|
| **Windows** | `.msi`, `.exe` |
| **macOS (Intel)** | `.dmg` (x64) |
| **macOS (Apple Silicon)** | `.dmg` (aarch64) |
| **Linux** | `.deb`, `.rpm`, `.AppImage` |
| **Browser extension** | `fdownly-extension-chrome-*.zip`, `fdownly-extension-firefox-*.zip` |

Installation steps are in the [Install Guide](docs/INSTALL.md).

### Build from source

You need [Node.js](https://nodejs.org/) 24, [pnpm](https://pnpm.io/) 9+, [Rust](https://rustup.rs/) 1.95+ and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

```bash
git clone https://github.com/feguino/fdownly.git
cd fdownly
pnpm install

pnpm tauri dev      # run the app in development mode
pnpm tauri build    # build the installers into target/release/bundle
```

---

## Browser Extension

The extension for Chrome, Edge, Brave and Firefox sends downloads, magnet links and detected videos to FDownly.

It pairs with FDownly by itself once both are installed. Where it can't (portable copies, the Microsoft Store build, Opera), open **Settings ▸ Browser Integration** in FDownly and enter the one-time code in the extension's options.

Installation and features: [Extension README](apps/extension/README.md).

---

## CLI

`fdownly` is a small command-line tool built on the same engine. It downloads files, checks links, manages its own list of downloads and queues, and backs up settings:

```bash
fdownly add https://example.com/file.zip --now    # download into the current folder
fdownly probe https://example.com/file.zip        # name, size and resume support
fdownly --help
```

Torrents, packages and archives are only in the desktop app. See the [CLI documentation](docs/CLI.md).

---

## Architecture

FDownly is built with modern technologies:

| Component | Technology |
|-----------|------------|
| **Desktop app** | Tauri v2, React 19.1.5, TypeScript, Tailwind CSS |
| **Engine** | Rust, tokio, reqwest |
| **Torrents** | librqbit |
| **Database** | SQLite (sqlx) |
| **Extension** | WXT, React 19.1.5, TypeScript |

For technical details, see [Architecture](docs/ARCHITECTURE.md) and [Core Engine](docs/CORE.md).

---

## Contributing

Contributions are welcome! Whether it's bug fixes, features, or documentation:

1. Read the [Contributing Guide](CONTRIBUTING.md)
2. Check the [Development Guide](docs/DEVELOPMENT.md)
3. To add a language, see [Translating](docs/TRANSLATING.md)

---

## Support the Project

<p align="center">
  <a href="https://ko-fi.com/feguens">
    <img src="https://img.shields.io/badge/Ko--fi-FF6433?style=for-the-badge&logo=kofi&logoColor=white" alt="Ko-fi">
  </a>
</p>

<p align="center">
  <a href="https://ko-fi.com/feguens">
    <img src="docs/images/become-supporter.svg" alt="Become a Supporter" width="256">
  </a>
</p>

You can support development of this fork on [Ko-fi](https://ko-fi.com/feguens). Sharing FDownly with others helps too.

#### Supporters

| Supporters | How they helped |
|-----------|-----------------|
|  @your-name | your contributions |

---

## Documentation

| Document | Description |
|----------|-------------|
| [Install Guide](docs/INSTALL.md) | Installing on each platform |
| [CLI](docs/CLI.md) | Command-line interface |
| [Architecture](docs/ARCHITECTURE.md) | System design |
| [Core Engine](docs/CORE.md) | Downloads, torrents, archives and queues |
| [Mirrors](docs/multi-mirror.md) | Downloading from several servers |
| [Extension](docs/EXTENSION.md) | Browser extension and its local API |
| [Development](docs/DEVELOPMENT.md) | Setup, checks and tests |
| [Translating](docs/TRANSLATING.md) | Adding and updating languages |
| [Release](docs/RELEASE.md) | Release process |
| [Microsoft Store](docs/MICROSOFT_STORE.md) | The MSIX package |
| [Vision](docs/VISION.md) | Goals and roadmap |
| [Third-party notices](THIRD_PARTY_NOTICES.md) | Licences of bundled components |

---

<p align="center">
  MIT License © <a href="https://github.com/novincode">Novin Code</a><br>
  Based on <a href="https://github.com/novincode/dlman">novincode/dlman</a>
</p>

<p align="center">
  <sub>Built with ❤️ by the FDownly team and <a href="https://github.com/feguino/fdownly/graphs/contributors">contributors</a></sub>
</p>
