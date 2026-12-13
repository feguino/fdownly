# v2.0 Redesign — Phase 1 Repository Audit

Companion to [design.md](design.md) §17 step 1 and §19 ("Requires verification before coding").
Findings reflect the v1.11.1 codebase.

## Frontend (`apps/desktop/src`)

| Area | Finding | Impact on v2.0 |
|------|---------|----------------|
| Framework | React 18 + TS (strict), Tailwind, shadcn/ui on Radix, Zustand 5, lucide icons, i18next (en/es/fr/fa/zh-CN, English fallback for missing keys). | New UI uses the same primitives; new strings go in `en` first. |
| Layout | `Layout.tsx`: `react-resizable-panels` — sidebar \| (MainContent / DevConsole). | Inspector (phase 3) becomes another vertical panel under `MainContent`, same pattern as DevConsole. |
| List | `DownloadList.tsx`: `@tanstack/react-virtual`, marquee selection, keyboard nav; rows are `DownloadItem.tsx` cards (955 lines, actions + menus inline). | List mode stays as is. Detailed mode reuses the same filtered array and selection store. |
| Selection / filters | `stores/downloads.ts`: `selectedIds`, `lastSelectedId`, `focusedId`, `filter`, `searchQuery`, `sortBy`, `sortOrder`; queue/category filter live in `stores/queues.ts` / `stores/categories.ts`. | Shared between views for free — satisfies "identical selection and filter state". |
| Persistence (UI) | Zustand `persist` → `localStorage` (`dlman-downloads` stores filter/sort). `stores/ui.ts` is not persisted. | View preferences get their own persisted store (`dlman-view-preferences`). |
| Context menus | Per-item menu built inside `DownloadItem` (`renderMenuItems`), global empty-area menu in `ContextMenu.tsx`. No action registry. | Detailed view uses a shared action module (`lib/download-actions.ts`). Migrating `DownloadItem` to it is follow-up work. |
| Shortcuts | `hooks/useKeyboardShortcuts.tsx` (global) + list-level key handling in `DownloadList`. | Table gets equivalent list-level handling. |
| Drag & drop | `@dnd-kit` (15px activation) to drag rows onto sidebar queues/categories; native file drag for completed files. | Table rows use the same `DraggableDownloadItem` wrapper. |

## Backend (`crates/fdownly-core`, `apps/desktop/src-tauri`)

| Area | Finding | Impact on v2.0 |
|------|---------|----------------|
| Storage | SQLite via sqlx (`engine/persistence.rs`). Migrations are ad-hoc idempotent `CREATE TABLE IF NOT EXISTS` + `ALTER TABLE ... ADD COLUMN` (errors ignored). Queues are JSON files. | Packages / `manual_order_rank` / `package_id` can follow the same additive-nullable-column pattern; existing rows migrate as standalone downloads. |
| Scheduling | `queue.rs` starts queued downloads FIFO by `created_at`; per-queue `max_concurrent`. No priority field. | Phase 4 adds a rank column and sorts by `(rank, created_at)`; active transfers are not preempted. |
| Download type | `Download` has no package, priority or order fields. | Phase 3/4 extend `fdownly-types` + TS `types/index.ts` together. |
| Archives / secrets | No archive or keyring crate in the workspace. Site credentials are stored in SQLite (`site_credentials`). | Phase 5 needs a backend + licensing review (RAR) and a platform credential store before storing archive passwords. |

## Pre-existing issues found

- **`media::dash::tests::test_parse_simple_mpd` fails** (`assert_eq!(0, 2)` at `dash.rs:502`) on the untouched initial import. Unrelated to v2.0 work; left as is.
- **ESLint cannot run:** ESLint 9 is installed but the repo has no `eslint.config.*` (only the legacy-format script in `package.json`). `tsc --noEmit` is the effective frontend check.
- **Move to queue was frontend-only (fixed in phase 4).** `moveToQueue` (store) is called from `DownloadItem`, `SelectionToolbar` and `DndProvider` but no Tauri command persists `queue_id` (`FDownlyCore::move_downloads` exists in `crates/fdownly-core/src/lib.rs` but is not exposed in `commands.rs`), so the backend scheduler keeps using the old queue and the change is lost on the next `setDownloads` sync. The Detailed view matches existing behaviour; fix belongs with phase 4 (scheduler integration).

## Plan adjustments

1. Phase 2 ships as a frontend-only change: no schema migration needed.
2. Manual-sort ("order") column and priority are deferred to phase 4 because they need backend support.
3. The "Group by Package" toggle shown in the mockup is deferred to phase 3 (needs the package model).

## Roadmap progress

| Phase | Status | Notes |
|-------|--------|-------|
| 1. Audit | Done | This document. |
| 2. Detailed view | Done | `components/downloads/detailed/`, `stores/view-preferences.ts`. |
| 3. Packages + inspector | Done (core) | See below. |
| 4. Ordering / priority | Done (core) | See below. Move-to-queue now persisted. |
| 5. Archive extraction | Done (core) | See below. ZIP, 7z, RAR, tar (+gz/bz2/xz/zst) and single .gz/.bz2/.xz/.zst built in. |
| 6. Polish | Done (core) | See below. |

### Phase 3 scope

Delivered:
- `Package` type + `package_members` table (membership kept off the `downloads` row so engine upserts can't clobber it). Logical only: no file moves.
- Core API (`crates/fdownly-core/src/packages.rs`) and Tauri commands `get_packages`, `create_package`, `update_package`, `delete_package`, `set_package_membership`.
- Grouped Detailed view with byte-weighted aggregates (`lib/package-aggregate.ts`), persisted collapse state, "N of M shown" when filters hide members.
- Sidebar Packages section, Create package from selection, Move to / Remove from package.
- Bottom inspector with Package and Download tabs; autosave on Enter/blur, Esc reverts, inline errors; size persisted.

Deferred:
- Add dialog "package" choice (new downloads saved to the package folder via `FDownlyCore::package_destination`).
- Applying a package's queue to existing members (explicit action), per-download destination override, physical relocation.
- Search matching package names; package rows in the card List view.
- Archive and Activity inspector tabs (phases 5/6); archive settings fields on the Package tab.
- Package removal options "remove records" / "delete files" (currently: keep downloads as standalone).

### Phase 4 scope

Delivered:
- `Priority` (Lowest…Highest, default Normal) and manual rank in a `download_scheduling` table, kept off the `downloads` row for the same reason as package membership.
- One scheduling order for both `start_queue` and `try_start_next_downloads`: priority, then manual rank, then oldest first (previously `start_queue` used newest-first DB order while auto-start used FIFO). Active transfers are never preempted.
- `upsert_download` no longer writes `queue_id`; queue changes go through `set_download_queue` (move, delete queue, import), so a running task's stale save can't revert a move. `DownloadUpdated` events no longer overwrite the store's `queue_id`.
- Tauri commands `get_scheduling`, `set_download_priority`, `reorder_queue` (whole-queue order, validated), `move_downloads`.
- "Manual order" sort, toolbar Top/Up/Down/Bottom buttons and Alt+↑/↓/Home/End, moving the selection as a stable block. Disabled with an explanation when sorted otherwise, filtered, grouped by package, or the selection spans queues.
- Priority column (per-row picker), row-menu Priority submenu for multi-selection, inspector priority field.

Deferred:
- Drag-and-drop reordering (dnd-kit is already used for drag-to-sidebar; needs a combined sensor design).
- Reordering inside grouped package view; package-level priority/queue inheritance and "Reset to inherited".
- Explicit "Start now" within concurrency limits.

### Phase 5 scope

Backend selection and licensing:
- ZIP: [`zip`](https://crates.io/crates/zip) 9.x, MIT, pure Rust (Deflate/Deflate64/BZip2/LZMA/XZ/PPMd, ZipCrypto + AES).
- 7z: [`sevenz-rust2`](https://crates.io/crates/sevenz-rust2) 0.27, Apache-2.0, pure Rust (LZMA/LZMA2/BZip2/PPMd/Deflate, AES-256). Both are compatible with FDownly's MIT license and need no system libraries.
- RAR: originally detected only, because the `unrar` crates wrap RARLAB's UnRAR source (UnRAR license, not OSI-approved). Now extracted with [`rars`](https://crates.io/crates/rars) 0.13 (see "Format coverage" below). Spanned ZIP (`.z01` + `.zip`) is now supported too.

Delivered:
- Detection (`crates/fdownly-core/src/archive/detect.rs`): `.partNN.rar`, `.rar` + `.rNN`, `.7z.NNN`, `.zip.NNN`, `.z01` + `.zip`, single `.zip`/`.7z`. Groups only by exact scheme + base name in the same folder, merges tracked downloads with sibling files on disk, reports gaps as missing parts. Rescan = re-detect.
- Safe extraction (`archive/extract.rs`): every entry path validated against the destination (traversal, absolute, drive/UNC, ADS, reserved device names, trailing dot/space, depth ≤ 64); symlinks/reparse points skipped and counted. Limits: entry count, total bytes, compression ratio (bomb guard), free disk space, per-entry declared size. Output is staged in `.dlman-extract-<id>` inside the destination and committed with the conflict policy (Rename default, Skip, Overwrite); failure or cancel removes staging and leaves no partial files. Success is reported only after CRC/AES verification by the decoder and a completed commit. Source archives are never modified or deleted.
- State machine: set states Waiting for parts / Ready / Unsupported; task states Queued → Extracting → Extracted / Failed / Cancelled / Needs password. Wrong password → Needs password (the wrong password is forgotten, no retry loop). Providing a password re-queues the waiting task.
- Passwords: session-only in memory, keyed by archive set; never in SQLite, events, logs or the frontend store (the UI only sees `has_password`). No platform credential store yet: disclosed in the password dialog.
- `extraction_tasks` + `extraction_policy` tables (no secrets). One extraction worker (semaphore), separate from download concurrency. On restart, interrupted tasks become Failed ("retry to extract again") with their staging removed; queued tasks resume. Re-extracting an extracted set needs explicit confirmation.
- Auto-extract: global policy, **off by default**; runs when a download completes and its set becomes ready, skips sets with any task, and never overwrites (Overwrite is downgraded to Rename when unattended).
- Tauri commands `get_archive_sets`, `get_extraction_tasks`, `get/set_extraction_policy`, `preview_extract_destination`, `extract_archive`, `retry_extraction`, `cancel_extraction`, `set_archive_password`, `clear_extraction_tasks`; events `extraction-updated` / `extraction-removed`.
- UI: sidebar "Unpack tasks" entry with an attention badge; Unpack Tasks workspace (archive, package, status, destination, progress, elapsed, details, actions; rescan, clear finished, settings popover); inspector Archive tab (format, parts with status, missing parts, effective destination before extracting, password state with set/change/forget, progress, skipped items, last error, policy); row-menu Extract / Archive items; password dialog with reveal toggle.
- Tests: 14 Rust tests (detection schemes and gaps, path safety, multi-volume reader, ZIP/7z incl. encrypted, wrong password, truncated split set, conflict policies, bomb limits) + a store round-trip test.

Deferred:
- Platform credential storage (Windows Credential Manager / Keychain / Secret Service) for remembered passwords; package-level password (§11.3 resolution order currently: archive-set password only).
- "Ask" conflict policy (interactive per-file prompt); per-package auto-extract override.
- Delete-source-archives-after-extraction (off by default per §11.3; not offered yet).
- Activity tab events for extraction (phase 6 Activity tab).

### Phase 6 scope

Delivered:
- Status bar: global active/queued/completed counts, extraction indicator (opens Unpack Tasks), total speed, free space on the default download folder (`fdownly_core::disk::disk_space` via `get_disk_space`, refreshed every 30 s, amber below 5%, "—" when unknown), speed-limit shortcut to Settings.
- Activity log (`stores/activity.ts`): download and extraction lifecycle events, recorded from store changes, persisted locally for 14 days / 2000 entries. Inspector Activity tab filtered to the package, download or selection, with "Copy details" (URLs and secrets redacted by `lib/redact.ts`).
- Batch extraction: "Extract N archives" for a multi-selection and "Extract all ready archives" on package rows; partial failures are reported per archive. Desktop notifications for extraction outcomes reuse the completion/error notification settings.
- Keyboard: Ctrl+1/Ctrl+2 view mode, Ctrl+I inspector, Ctrl+F search, Alt+Enter inspector Download tab; shortcut help corrected.
- Accessibility: polite live region with throttled announcements (completed, failed, extraction outcomes; bursts summarized), row labels "name, status, progress", search field labelled with its shortcut.
- Upgrade regression test (`engine/upgrade_tests.rs`): a database without any v2.0 tables opens with every download intact, new features at defaults, migrations idempotent.

Performance (browser preview, 10,000 downloads):
- Download store persistence serialized the whole list on every progress tick (~63 ms per update). It is now coalesced to at most once per second and flushed on page hide: ~0.5 ms per update, and 0 long tasks across 320 progress updates in 4.5 s.
- Detailed view: ~28 rows in the DOM (virtualized). The per-row priority picker was the scroll hotspot; it now renders a plain button and mounts the picker only when opened. Fast-scroll test (40 × 3000 px jumps): 881 ms blocked → ~430 ms (~290 ms with the column hidden).
- Archive rescans run only when an archive-like download is added, removed, renamed or changes status, not on progress ticks.

Deferred:
- Link Collector, duplicate detection, clipboard monitoring, checksum verification, missing-file detection.
- Configurable activity retention; separate extraction notification toggles; backend-side activity log (events while the window is closed are not recorded).
- Drag-and-drop reordering (from phase 4); credential store (from phase 5).

### Format coverage (after phase 6)

Decision: support the common formats with pure-Rust, permissively licensed crates only. No external tools, no UnRAR source.

| Format | Detected as | Backend | Notes |
|--------|-------------|---------|-------|
| ZIP | `.zip`, `.zip.001`…, `.z01` + `.zip` | `zip` (MIT) | AES/ZipCrypto. Spanned/split sets (`.z01`…`.zip`, WinZip/Info-ZIP): volumes are joined and a single-volume central directory (ZIP64 when offsets pass 4 GiB) is rebuilt in memory; the volume count from the end record must match the files present. |
| 7z | `.7z`, `.7z.001`… | `sevenz-rust2` (Apache-2.0) | AES-256. |
| RAR | `.partN.rar`, `.rar` + `.r00`… | `rars` 0.13 (Apache-2.0) | RAR 1.3–7, multi-volume, encrypted data and headers. Young crate (2026), so the decoder's own checks are relied on: CRC/BLAKE2 verification, strict member sizes, output ceiling. A failure leaves no output (staging). Links/redirections are skipped. |
| tar | `.tar`, `.tar.gz`/`.tgz`, `.tar.bz2`/`.tbz2`/`.tbz`, `.tar.xz`/`.txz`, `.tar.zst`/`.tzst` | `tar` + `flate2` / `bzip2` / `lzma-rust2` / `ruzstd` | Streamed: no up-front total, so entry count, total bytes and the compression ratio are enforced while extracting. Links, devices and FIFOs skipped. |
| Split tarball / compressed file | `.tar.gz.001`, `.tar.gz.00`, `.tar.gz.aa` (any suffix above) | same decoders | Byte-split volumes, read end to end. A split set never shares a key with the unsplit file of the same name. |
| Single compressed file | `.gz`, `.bz2`, `.xz`, `.zst` | same decoders | Written under the archive name minus the suffix (`disk.img.xz` → `disk.img`). Multi-member gzip/bzip2/xz streams and multi-frame zstd are read to the end; a truncated stream fails. |

Not supported: `.lz`/`.lzma`/`.Z`, ISO/CAB and other containers. `UnsupportedReason` has no variants now; it stays for formats detected before they can be extracted.

Spanned ZIP is tested with sets produced by a test helper that writes the WinZip/Info-ZIP split layout (split signature, per-volume offsets, records straddling volumes), not with archives from WinZip itself; ZIP64 rewriting is not covered by a fixture.

Tests: RAR4 and RAR5 single, multi-volume (including a missing middle volume), encrypted data and headers (missing / wrong / right password), ratio limit; every tar variant with link and traversal entries; every single-file format including truncation; streaming bomb limit.
