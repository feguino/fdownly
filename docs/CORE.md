# FDownly Core

## Overview

The `fdownly-core` crate holds everything that is not interface: downloads,
torrents, archives, queues, saved logins and storage. The desktop app and the
CLI both use it.

| Area | Code |
|------|------|
| Entry point, streaming video | `lib.rs` |
| Downloads | `engine/` |
| Torrents | `torrent.rs` |
| Archives | `archive/` |
| Queues, schedules, order | `queue.rs`, `scheduler.rs`, `ordering.rs` |
| How many downloads run at once (global and per queue) | `slots.rs` |
| Packages | `packages.rs` |
| Mirrors and Metalink | `mirrors.rs`, `metalink.rs`, `engine/mirror_*.rs` |
| Streaming manifests (HLS, DASH) | `media/` |
| Video sites, subtitles, playlists | `social.rs`, `social/other.rs`, `videos.rs` |
| Live streams | `recording.rs` |
| Playing unfinished downloads | `playback.rs` |
| Index pages, GitHub releases, Hugging Face | `folders.rs` |
| Network adapter | `network.rs` |
| Statistics | `statistics.rs` |
| Checksums | `checksum.rs` |
| Saved logins and passwords | `credentials.rs`, `secrets.rs` |
| Export and import | `export.rs` |

## API

```rust
let core = FDownlyCore::new(data_dir).await?;
let mut events = core.subscribe();          // CoreEvent broadcast

let d = core.add_download(url, folder, queue_id, category_id, cookies, auto_start).await?;
core.pause_download(d.id).await?;
core.resume_download(d.id).await?;
core.delete_download(d.id, delete_file).await?;
```

The other areas add their own methods to `FDownlyCore` in their own files.
Events and data types are in `fdownly-types`.

Work runs in background tasks, so the process has to stay alive for downloads to
proceed. The CLI waits for them in `apps/cli/src/transfer.rs`, and meanwhile holds
a `TransferLock` on the data folder. A core that starts in another process then
leaves the running downloads alone instead of taking them for crashed ones.

## Downloads

### Adding

1. The link is probed for its name, size, type and resume support, with the
   browser's cookies and referrer when the extension sent them. When HEAD is
   refused or answered with a web page, a ranged GET decides.
2. The file name comes from `Content-Disposition`, the URL or the MIME type, and
   gets a number when that name is taken.
3. The download is saved, then started or left queued.

Before the extension hands over a download, `can_fetch` checks with one ranged GET
that the app gets the file and not a web page or a refusal.

Streaming links (`.m3u8`, `.mpd`) go to the HLS/DASH pipeline instead. The chosen
quality and the Referer are saved with the download, for resume and retry.
Segments are fetched and joined in `.dlman_hls_<id>` next to the final file;
deleting the download stops it and removes that folder.

Links to file-sharing sites open a web page, not the file. `share/` asks the site
for the name, size and address of the file, every time the download starts
because addresses expire; only the link is saved. An address that expires
meanwhile is replaced and the download continues. These links cannot be mirrors.

| Site | Notes |
|------|-------|
| MEGA | Decrypted as it arrives, with the key in the link, and checked against its checksum |
| MediaFire, Pixeldrain | Checked against the site's SHA-256 |
| Google Drive | Files shared with everyone. Large ones are not checked for viruses by Google; its warning is accepted. Docs, Sheets and Slides come as `.docx`, `.xlsx` and `.pptx` |
| Dropbox | Files, and folders as a ZIP |
| 4shared, GoFile, 1fichier, OneDrive, WeTransfer, SwissTransfer | Not supported: the error says to start the download in the browser, where the extension takes it over |

Folder links (except Dropbox's) and files with a password are not supported.

Encrypted and byte-range streams and live DASH streams are refused when they are added, and so
are HLS playlists with several fragmented MP4 headers (`EXT-X-MAP`) and DASH manifests with several
periods. DASH usually keeps video and sound apart, and HLS sometimes does
(`EXT-X-MEDIA`): both are downloaded and joined with `ffmpeg`, which must be
installed for that. Other HLS streams work without it, as `.ts`.

### Live streams

A live HLS stream (`Download.live`) is recorded by `recording.rs`: it reads the playlist
again and again and adds each new segment to one growing file per track,
`rec_N.ts` or `.mp4`, in the download's temporary folder. `rec_N.index` has a line per
whole segment, so a recording goes on after a pause or a crash. It starts at most a minute
in the past, or at the beginning if the playlist still has it.

A recording ends when the playlist does, when nothing new is listed for 90 seconds, or with
`finish_recording`, which also makes the file of one that is paused or failed. A site's
stream whose address expired is looked up again. Bare AAC sound has no clock of its own;
its ID3 tags put it in step with the video.

### Playing unfinished downloads

`playable` says how to play a download, `read_media` gives any part of it: from the part
files, else straight from the server, which is not saved a second time. HLS streams come as
playlists of their own (`media_playlist`), and torrents are read through the torrent
engine, which then fetches that part first.

### Many files behind one link

`is_folder_link` and `look_up_folder` read an "Index of" page, a GitHub release or a
Hugging Face repository, up to 2000 files. `add_folder` adds the chosen ones as a package.

### Segments

A file over 1 MiB, on a server that accepts byte ranges, is split evenly into
the number of segments set in Settings ▸ Downloads (4 by default, up to 16).
Anything else uses one connection. With mirrors and a checksum the file is cut
into smaller pieces: see [multi-mirror.md](multi-mirror.md).

Each segment is one connection, handled by a `SegmentWorker` that:

1. requests its range, with `If-Range` so that a changed file is noticed;
2. waits for both speed limiters, then writes to its own `.part` file;
3. reports progress every 300 ms and saves it to the database every 2 seconds.

The size and range support come from a `HEAD` request, or from a one-byte `GET`
when the server refuses that or does not answer within 5 seconds. A pause stops the workers at once; a resume starts
a new task when the old one has stopped.

When all segments are done, their parts are joined in `.fdownly-merge-<id>` in the
destination folder, which is then renamed to the final name. A part is deleted
once it is safely in that file, so an interrupted merge continues on the next
start, and a lost part is downloaded again. If there is a checksum, it is
verified then.

Parts are written where Settings ▸ Downloads says: FDownly's data folder, the
destination folder or a folder you choose. By default the app picks one, based
on free disk space.

### Connection limits

`ConnectionLimiter` caps the connections open at once: 32 in total and 8 per
server by default. A segment waits for a free slot; `0` means no limit.

### Speed limits

Each block of data pays two token buckets: the download's own limit (or its
queue's, if it has none) and the global limit, which all downloads share.
Changes apply to running downloads at once.

### Proxy

`engine/http_client.rs` builds the one HTTP client that downloads, link checks,
mirrors and streaming video share. Settings ▸ Proxy chooses the system's proxy,
none, or HTTP proxies given by hand, with hosts that skip them. A change applies to
downloads started afterwards. SOCKS proxies are not supported.

A proxy that cannot be used is refused when saving. If one is already saved, every
request fails with the reason instead of connecting directly. **Torrents do not use
the proxy.**

### Site rules

Settings ▸ Site Rules sets connections, User-Agent, headers and proxy for one site.
`engine/site_client.rs` keeps a client per rule. The headers are not sent to another
site after a redirect.

### Network adapter

Settings ▸ Proxy ▸ *Network adapter* (`Settings.network_adapter`) keeps downloads,
link checks, yt-dlp and torrents on one adapter. `network.rs` looks for it every two
seconds and passes a `Route` to everything that connects:

| Route | What happens |
|-------|--------------|
| `Any` | No adapter chosen; the system decides |
| `Via(adapter)` | Connections are bound to the adapter and its address |
| `Missing(name)` | Nothing starts (`Block::Adapter` in `slots.rs`); running downloads pause and go on when it is back |

Torrents need more: the session is ended and created again on the new route. On
Windows librqbit's sockets are bound by the changed crate in
`vendor/librqbit-dualstack-sockets`, and its tracker requests go through a small
SOCKS relay inside the process, because its HTTP client cannot be bound there.

Not covered: names are looked up by the system, and updates of the app and its tools
use any adapter.

### Retries

Network errors, timeouts, connections that end early, HTTP 408, 429 and 5xx are
retried:

- up to 5 times, starting at 30 seconds (both in Settings ▸ Downloads);
- the delay doubles each time, up to 5 minutes, with ±20% variation;
- a server's `Retry-After` is used instead when it sends one.

### When the server misbehaves

| Case | What happens |
|------|--------------|
| A range request returns the whole file | Restarts with one connection |
| Size, `ETag` or `Last-Modified` changed | Restarts from the beginning; old and new parts are never mixed |
| The total does not match the server's size | Fails with a size error |
| MEGA's free transfer limit is used up | Fails and says when to try again, if MEGA does |
| 401 or 403 | Uses a saved login if one matches, or asks for one |

### Restarts and crashes

Progress is in the database and in the part files; when they differ, the part
files win. Downloads that were running when FDownly closed come back **paused**,
and continue from where they were when resumed.

## Torrents

`torrent.rs` uses [librqbit](https://github.com/ikatson/rqbit). A torrent is an
ordinary `Download` with a `torrent` field: info hash, files, uploaded bytes and
sharing state.

- The session starts on first use. Until a torrent is added, FDownly opens no port
  and does not join the DHT.
- `inspect_torrent` lists the files of a magnet link or a `.torrent` file before
  anything is added. A magnet link gets its file list from peers (90 seconds at
  most).
- The metadata is kept in `<data>/torrents/<info hash>.torrent`, so resuming
  does not have to ask peers again.
- A finished torrent keeps uploading until it reaches the ratio (1.0 by default;
  `0` stops at once), then leaves the session. Its files stay.
- With *Max torrents sharing at once*, the others wait (`share_queued`) and
  start, oldest first, when a place frees up.
- Sharing continues after a restart.

`TorrentSettings` (Settings ▸ Torrents) also has the upload limit, which applies
at once, and the listening port, DHT and UPnP, which apply when the engine next
starts.

## Videos

`social::link_kind` says whether a link is a video or a playlist of a supported site.
YouTube, Facebook and TikTok have their own lookups in `social.rs`, with yt-dlp first
where it helps; the sites listed in `social/other.rs` use yt-dlp only. No other link is
given to yt-dlp, and media links into the user's own network are refused.

- `look_up_video` returns the qualities, sound-only choices and subtitles (`sub-<language>`,
  `sub-auto-<language>` for automatic ones). `add_video` adds the chosen ones.
- `look_up_playlist` reads up to 500 entries. `add_playlist` adds the chosen ones as a
  package. Each video is looked up when its turn comes, as media links soon expire; it
  gets the wanted quality or the next lower one.

## Statistics

`statistics.rs` adds up bytes, time, results and top speed per day and site. Turned off
(`Settings.keep_statistics`), it counts nothing. Torrents count as the site "BitTorrent".

## Queues

### Order

Within a queue, downloads start by priority, then by manual position, then
oldest first. Reordering never interrupts a running download. When one finishes
or fails, the next one starts.

### Schedules

`QueueScheduler` checks every 30 seconds, and starts or stops each queue at its
set times on its chosen days. `get_time_until_next_start` feeds the countdown in
the sidebar.

## Archives

`archive/` finds archives among finished downloads, including split and
multi-part sets, and extracts ZIP, 7z, RAR, tar and gz/bz2/xz/zst files.

- A set is ready when all its parts have finished.
- A download whose checksum does not match is never extracted automatically.
- Saved passwords are tried in turn; the app asks when none works.
- Source archives are never deleted.
- Tasks interrupted by a crash are recovered at the next start.

## Passwords

`secrets.rs` keeps site and archive passwords in the system credential store.
Without one, saved logins stay in the database (the interface says so) and
archive passwords last for the session only. The interface never receives a
saved login's password, and passwords are never logged. `export.rs` leaves cookies,
the proxy sign-in and sign-ins inside links out of exported files.

Saved logins apply to the site they name: `example.com` covers only that host,
and `*.example.com` only its subdomains. The most specific match wins.

## Storage

Everything but the queues is in SQLite (`downloads.db`); queues are JSON files in
`queues/`. The schema is created in `engine/persistence.rs` and the `*_store.rs`
files. It only ever grows: new columns are added with `ALTER TABLE` at start-up,
so older databases keep working. The tables are listed in
[ARCHITECTURE.md](ARCHITECTURE.md#-data-storage).

## After downloads finish

There are two kinds of action, both run by the desktop app. The core only stores
the queue setting.

### When a queue finishes

Set per queue. When every download in the queue has completed or failed,
`checkQueueCompletion` (`apps/desktop/src/lib/events.ts`) runs it:

| Action | What happens |
|--------|--------------|
| Do nothing | Nothing |
| Notify | A system notification |
| Sleep, shut down, hibernate | The 60-second countdown below, then the action. Not when every download failed. On macOS, hibernate sleeps instead |
| Run command | Runs at once through `execute_post_action`: `cmd /C` on Windows, `sh -c` elsewhere |

### When all downloads finish

Settings ▸ General ▸ Sleep ▸ *When all downloads finish*: do nothing, power off,
sleep or hibernate. It is a preference of the app, not a core setting.

`AfterDownloadsDialog` waits until nothing has been downloading for 10 seconds,
at least one download completed and none was paused by the user. It then shows a
60-second countdown that can be cancelled, and calls `run_power_action`
(`apps/desktop/src-tauri/src/power.rs`):

- **Windows**: `shutdown /s /t 0` (no `/f`, so apps with unsaved work can stop
  it), `shutdown /h`, and the `SetSuspendState` API for sleep
- **macOS**: `osascript` to shut down, `pmset sleepnow`; hibernate is not offered
- **Linux**: `systemctl poweroff`, `systemctl suspend`, `systemctl hibernate`

`supported_power_actions` lists what the system supports, for the Settings list.

## Tests

```bash
cargo test -p fdownly-core -p fdownly-cli
```

The engine tests run against a local HTTP server (`engine/test_server.rs`) that
can ignore ranges, drop connections or change the file, and against a local
torrent seeder. The CLI tests run the real program (`apps/cli/tests`).
