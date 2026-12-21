# FDownly Browser Extension

Modern browser extension for FDownly — capture downloads directly from your browser.

## 📥 Download

FDownly 1.14.0 (December 21, 2026) includes the browser extension. Choose your browser at the first start, or later in **Settings → Browser Integration**, and follow the steps. It pairs by itself. See the [setup guide](../../docs/EXTENSION.md).

For a separate ZIP, choose your browser on [GitHub Releases](https://github.com/feguino/fdownly/releases/latest):

| Browser | Download |
|---------|----------|
| ![Chrome](https://img.shields.io/badge/Chrome-4285F4?logo=googlechrome&logoColor=white) | [Download for Chrome](https://github.com/feguino/fdownly/releases/latest) |
| ![Firefox](https://img.shields.io/badge/Firefox-FF7139?logo=firefox&logoColor=white) | [Download for Firefox 109+](https://github.com/feguino/fdownly/releases/latest) |
| ![Edge](https://img.shields.io/badge/Edge-0078D7?logo=microsoftedge&logoColor=white) | Use Chrome version |
| ![Brave](https://img.shields.io/badge/Brave-FB542B?logo=brave&logoColor=white) | Use Chrome version |

> **Note:** Extension files are named `fdownly-extension-chrome-X.Y.Z.zip` and `fdownly-extension-firefox-X.Y.Z.zip`

---

## 🔧 Installation

### Chrome / Edge / Brave

1. Download the Chrome extension zip from the latest release
2. Extract the zip file to a folder
3. Open your browser and go to `chrome://extensions` (or `edge://extensions`)
4. Enable **Developer mode** (toggle in the top right)
5. Click **Load unpacked**
6. Select the extracted folder
7. Done! The FDownly icon will appear in your toolbar

### Firefox

1. Download the Firefox extension zip from the latest release
2. Extract the zip file
3. Open Firefox and go to `about:debugging#/runtime/this-firefox`
4. Click **Load Temporary Add-on**
5. Select any file from the extracted folder
6. Done! The FDownly icon will appear in your toolbar

> **Note:** Firefox temporary add-ons are removed when Firefox closes. For permanent installation, the extension would need to be signed by Mozilla.

---

## 🔑 Pairing

The extension works only after it is paired with FDownly:

1. In FDownly, open **Settings ▸ Browser Integration** and click **Pair browser**
2. Enter the one-time code in the extension's options (it is valid for 5 minutes)

Pair again after reinstalling the extension or revoking access in FDownly.

---

## ✨ Features

- 🚀 **Download Interception** — Automatically capture downloads and send to FDownly
- 🎯 **Context Menu** — Right-click any link → "Download with FDownly"
- 📋 **Batch Downloads** — Download multiple files at once
- 🎬 **Video Detection** — A download button on videos, including HLS and DASH streams
- 🧲 **Magnet Links** — Open in FDownly's Add Torrent window
- ⚡ **Real-time Updates** — See download progress in the popup
- 🔒 **Per-Site Control** — Enable/disable on specific sites
- 🌙 **Dark Mode** — System-aware theme support

---

## 🔗 How It Works

The extension connects to the FDownly desktop app running on your computer.

**Requirements:**
- FDownly desktop app must be running, and paired with the extension
- Default integration port: `7899` (configurable in FDownly Settings ▸ Browser Integration)

When you click a download link or right-click → "Download with FDownly", the extension sends the URL to FDownly, which handles the download with:
- Multi-segment parallel downloading
- Pause and resume capability
- Queue management
- Speed limiting

---

## ⚙️ Settings

Click the extension icon → Settings to configure:

- **Auto-intercept** — Capture downloads automatically
- **File patterns** — Which file types to intercept
- **Disabled sites** — Sites where FDownly won't intercept
- **Show the video button in fullscreen** — Keep the download button on fullscreen videos (off by default)

---

## 🔍 Troubleshooting

### Extension not connecting?

1. Make sure FDownly desktop app is running
2. Check the connection port in FDownly Settings ▸ Browser Integration
3. Look for the extension icon — a red badge means connection failed
4. Click the extension icon to see detailed connection status

### Downloads not being intercepted?

1. Verify the extension shows "Connected" when you click it
2. Check that "Auto-intercept downloads" is enabled
3. Verify the file type matches your intercept patterns
4. Make sure the website isn't in your disabled sites list
5. Some files stay in the browser on purpose: those the site gives only to the browser, and small ones it has already saved

---

## 🛠️ Development

```bash
# Install dependencies (Node.js 24+ and pnpm 9+)
pnpm install

# Development mode
pnpm --filter @fdownly/extension dev          # Chrome
pnpm --filter @fdownly/extension dev:firefox  # Firefox

# Build
pnpm --filter @fdownly/extension build:chrome   # Chrome
pnpm --filter @fdownly/extension build:firefox  # Firefox
```

### Building from Source

```bash
# Clone the repository
git clone https://github.com/feguino/fdownly.git
cd fdownly

# Install dependencies
pnpm install

# Build extensions
pnpm --filter @fdownly/extension build:chrome
pnpm --filter @fdownly/extension build:firefox
```

Built extensions will be in `apps/extension/dist/chrome-mv3` and `apps/extension/dist/firefox-mv2`.

---

## 📜 License

MIT — Same as the main FDownly project.
