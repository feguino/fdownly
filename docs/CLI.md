# FDownly CLI

## Overview

`fdownly` is a command-line tool built on the same core library as the desktop
app (`fdownly-core`). It downloads files, checks links, keeps a list of downloads
and queues, and backs up settings.

```bash
fdownly add https://example.com/file.zip --now
```

Downloads run in the foreground: the command ends when they do. Torrents,
packages, archives, mirrors, priorities and saved logins are only in the desktop
app.

## Installation

```bash
# Build it (the binary is target/release/fdownly)
cargo build --release -p fdownly-cli

# Or install it into ~/.cargo/bin
cargo install --path apps/cli
```

## Optional video tools

The CLI and desktop app share a tool directory. The CLI manages these files without opening the downloads database. Use the same OS account as the desktop app.

```bash
fdownly tools list
fdownly --output json tools list
fdownly tools install yt-dlp
fdownly tools install ffmpeg
fdownly tools update
fdownly tools update yt-dlp
fdownly tools rollback ffmpeg
fdownly tools remove yt-dlp
```

- **List** checks for managed programs and system executables offline. The version field identifies the managed release, or its asset timestamp for rolling FFmpeg builds. System versions are not probed.
- **Install** downloads a private copy. FFmpeg includes FFprobe. Managed copies take precedence over system tools. Removing a managed copy restores system lookup.
- **Update** checks managed tools only. Run it explicitly. FDownly compares SHA-256 digests and skips unchanged releases. Rollback switches between the last two installed versions without network access.
- **Remove** deactivates the managed program and deletes its managed binaries. Close running tools first. System programs and PATH are left alone.

### Recovery after an interrupted installation

FDownly keeps the current release active until the new package passes verification and each program responds to its version check. The next install, update, rollback or removal for that tool cleans up marked partial downloads. A status check does not modify files.

If a managed executable goes missing, FDownly tries the previous release, then the system PATH. New installations also record executable sizes to detect truncation. FFmpeg and FFprobe must both pass these checks for a managed release to be usable. Update checks compare against the managed release actually in use. To restore a missing or incomplete release, run `fdownly tools install yt-dlp` or `fdownly tools install ffmpeg`.

Packages come from [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases) and [FFmpeg-Builds](https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases). FDownly checks the size and SHA-256 reported by GitHub before extraction and runs a version check before activation. This relies on the upstream release accounts and GitHub metadata. No independent publisher signatures are verified.

| Platform | Tool directory | Managed downloads |
|---|---|---|
| Windows | `%LOCALAPPDATA%\com.feguens.fdownly\tools` | yt-dlp, FFmpeg |
| Linux | `$XDG_DATA_HOME/com.feguens.fdownly/tools` (default under `~/.local/share`) | yt-dlp, FFmpeg |
| macOS | `~/Library/Application Support/com.feguens.fdownly/tools` | yt-dlp. Install FFmpeg separately on PATH. |

The managed targets are x64 and ARM64. For Windows portable mode, put the CLI beside the desktop executable and its `portable.flag`. Both use the adjacent `tools` directory. The download database option `--data-dir` does not change the tool directory.

## Data folder

The CLI has its **own** data folder, separate from the desktop app's:

| System | CLI default | Desktop app |
|--------|-------------|-------------|
| Windows | `%APPDATA%\fdownly` | `%APPDATA%\com.feguens.fdownly` |
| macOS | `~/Library/Application Support/fdownly` | `~/Library/Application Support/com.feguens.fdownly` |
| Linux | `~/.local/share/fdownly` | `~/.local/share/com.feguens.fdownly` |

To work with the desktop app's data, **close FDownly first**, then pass its
folder with `--data-dir` or the `FDOWNLY_DATA_DIR` variable.

```
<data folder>/
├── downloads.db     # SQLite: downloads, settings and the rest
└── queues/          # one JSON file per queue
```

## Global options

Global options go **before** the command:

```bash
fdownly [OPTIONS] <COMMAND>

  --data-dir <PATH>       Data folder (or set FDOWNLY_DATA_DIR)
  --output <FORMAT>       human (default), json or table
  -v, --verbose           Accepted, no effect yet
  -h, --help              Print help
  -V, --version           Print version
```

```bash
fdownly --output json list      # right
fdownly list --output json      # error: unexpected argument
```

## Commands

Download and queue IDs must be given **in full**. `fdownly --output json list`
and `fdownly queue list` print them; the table format shortens them.

### Links

```bash
# Name, size, type and resume support of one or more links
fdownly probe <URL>...
```

### Downloads

```bash
fdownly add <URL> --now [-o <FOLDER>] [-s <1-16>] [-q <QUEUE_ID>]   # download it now
fdownly add <URL> [-o <FOLDER>] [-q <QUEUE_ID>]                     # only add it to the list
fdownly resume <ID>                               # start or continue, and wait
fdownly list [-s <STATUS>] [-q <QUEUE_ID>] [-a]   # -a shows details
fdownly info <ID>
fdownly pause <ID>                                # mark a waiting download as paused
fdownly cancel <ID>
fdownly delete <ID> [--with-file]                 # --with-file also deletes the file
```

- Files go to the current folder unless `-o` names another one.
- `-s` sets the number of connections. Without it, the `default_segments`
  setting is used. It needs `--now`.
- **Ctrl+C pauses** the download and keeps its progress. `fdownly resume` goes on
  from there, also after a crash.
- A progress bar is shown on stderr. Stdout has only the result, so it stays
  valid with `--output json`.
- Streaming links (`.m3u8`, `.mpd`) are saved in the best quality. Those with
  separate sound need `ffmpeg`.

Several `fdownly add --now` commands can run at once. `resume`, `pause`, `cancel`,
`delete`, `queue start` and `queue stop` refuse to run while another `fdownly` is
downloading with the same data folder.

### Queues

```bash
fdownly queue list
fdownly queue create <NAME> [--color "#132a3d"] [--max-concurrent <N>] [--speed-limit <BYTES_PER_SECOND>]
fdownly queue delete <QUEUE_ID>
fdownly queue start <QUEUE_ID>                    # download everything in it, and wait
fdownly queue stop <QUEUE_ID>
```

`queue start` downloads as many files at once as the queue allows, and also
retries its paused and failed downloads. The default queue's ID is
`00000000-0000-0000-0000-000000000000`.

### Settings

```bash
fdownly config show
fdownly config get <KEY>
fdownly config set <KEY> <VALUE>
fdownly config reset                  # asks first

# Back up settings to a new JSON file, and restore them.
# Proxy settings, torrent settings and passwords are not included;
# this computer's proxy settings are kept on restore.
fdownly config backup settings-backup.json
fdownly config restore settings-backup.json
```

| Key | `get` | `set` |
|-----|-------|-------|
| `default_download_path` | ✓ | ✓ |
| `max_concurrent_downloads` | ✓ | ✓ |
| `default_segments` | ✓ | ✓ |
| `dev_mode` | ✓ | ✓ |
| `theme` | ✓ | |

To back up the desktop app's settings on Windows, with FDownly closed:

```powershell
fdownly --data-dir "$env:APPDATA\com.feguens.fdownly" config backup settings-backup.json
```

### Full export and import

```bash
fdownly export -o fdownly-data.json     # without -o, prints to the terminal
fdownly import fdownly-data.json
fdownly import fdownly-data.json --allow-commands
```

A queue can run a command when it finishes. `import` leaves such commands out
and lists them, unless you pass `--allow-commands` or the queue already has the
same command here. Use it only for files you trust.

The file holds the downloads, queues and settings. Cookies, the proxy user name
and password, and sign-ins written inside links (`https://user:password@…`) are
left out, and so are saved logins and archive passwords. Importing a file over
existing data keeps the cookies and proxy sign-in already there, as long as the
site and the proxy are the same.

> ⚠️ Links are exported as they are. One with an access token in it
> (`?token=…`, or a private tracker's magnet link) still works for whoever reads
> the file, and so does a queue's *Run command*. Files made by FDownly 1.13.0 and
> earlier also contain cookies and the proxy password.

### Shell completions

```bash
fdownly completions bash > ~/.local/share/bash-completion/completions/fdownly
fdownly completions zsh > ~/.zfunc/_fdownly
fdownly completions fish > ~/.config/fish/completions/fdownly.fish
fdownly completions powershell > fdownly.ps1
```

## Scripting

```bash
# Download a file, then use it
fdownly add "$URL" -o downloads --now && echo "Done"

# File names of completed downloads
fdownly --output json list --status completed | jq -r '.[].filename'

# Name and size of several links
fdownly --output json probe "$URL1" "$URL2" | jq '.[] | {filename, size}'
```

## Exit codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | The command failed, or a download did |
| 2 | Wrong arguments |
| 130 | Stopped with Ctrl+C; downloads are paused |
