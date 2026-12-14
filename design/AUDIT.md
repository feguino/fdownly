# FDownly desktop redesign audit

Reviewed **14 December 2026** against `c081b00` (desktop manifest 1.13.0, including unreleased changes). This review follows [the design roadmap and acceptance criteria](design.md#17-implementation-roadmap). It covers source code and desktop static checks. Live UI behavior, platform integrations and Rust tests remain unverified in this review.

## Roadmap at a glance

| Phase | Current implementation | Remaining verification or gap |
| --- | --- | --- |
| 1. Foundation | React 19.1.5, TypeScript, Tailwind, Radix, Zustand 5 and Tauri. Six translation catalogs include Russian. | Check translation coverage and right-to-left layout in Persian. |
| 2. Views | List and Detailed share download selection and filters. Detailed has virtualized rows, configurable columns and density. | Switch views with an active filter and selection, then restart to check saved preferences. |
| 3. Packages and inspector | Detailed groups packages and places a resizable inspector beside the table. List expands details inline. | Test narrow windows, mixed selections and edits during progress updates. |
| 4. Ordering | Queue moves, priority and manual ranks persist. Buttons and keyboard shortcuts move a selection. | Drag-to-reorder is still missing. Sidebar drops assign a queue or category. |
| 5. Extraction | Multipart detection, manual and automatic extraction, task recovery and remembered passwords are implemented. | Exercise interrupted extraction and unavailable credential stores on each platform. |
| 6. Productivity | Link Collector, optional clipboard monitoring, duplicate warnings, checksums, activity history and batch extraction are present. | Repeat accessibility and large-list checks with the side inspector open. |

## Workspace and selection

[MainContent](../apps/desktop/src/components/layout/MainContent.tsx) places the Detailed table and inspector in one horizontal panel group. The inspector starts at 28% with a 22–50% range and an 18 rem minimum width. The split is saved under `fdownly-inspector-split`. The header toggle controls visibility. The Name column displays the filename and shrinks to its minimum before horizontal scrolling begins.

[View preferences](../apps/desktop/src/stores/view-preferences.ts) default to List, with package grouping and the inspector enabled for Detailed. The existing `dlman-view-preferences` key stores mode, density, columns, grouping, inspector visibility and tab. The proposed `inspector_height` field in §16 no longer matches the horizontal layout. Test width persistence instead.

[Inspector](../apps/desktop/src/components/inspector/Inspector.tsx) exposes Package, Download, Mirrors, Torrent, Archive and Activity according to the selection and download type. The Download tab puts progress and actions above Transfer, Organize, Location and Checksum. The separate selection toolbar was removed. Check bulk actions in the main toolbar and context menu, and Select all in Edit.

Desktop notifications use Sonner with custom icons and a three-toast limit. The [extension toast](../apps/extension/src/lib/page-toast.ts) is a separate implementation with a hover-paused timer and six-second errors. Test each surface independently.

## Packages, scheduling and upgrades

- [Package membership](../crates/fdownly-core/src/engine/package_store.rs) lives in `package_members`. Assigning an existing download changes its logical group without moving the file. The Package tab exposes queue and folder defaults. [Package aggregates](../apps/desktop/src/lib/package-aggregate.ts) weight progress by bytes. Check unknown sizes and partially filtered packages separately.
- [Manual ordering](../apps/desktop/src/hooks/useReorder.ts) requires Manual order, one queue and no package grouping or narrowing filters. Filtering to a single queue is allowed. Alt+Up/Down/Home/End and the toolbar move the selection as a block.
- [Scheduling](../crates/fdownly-core/src/ordering.rs) uses priority first, then rank (ranked before unranked), then oldest first. [Slot allocation](../crates/fdownly-core/src/slots.rs) uses this order when starting eligible downloads. Changing rank leaves active transfers running. Test with competing priorities before and after a restart.
- **Upgrade scope matters.** The [database regression test](../crates/fdownly-core/src/engine/upgrade_tests.rs) covers opening an older database in place. [Switching from DLMan](../docs/REBRANDING.md) creates a separate profile. Queues and history do not transfer automatically. Restore trusted settings, check destinations, re-enter credentials and pair the extension again.

## Extraction and credentials

[Archive detection](../crates/fdownly-core/src/archive/detect.rs) combines tracked downloads and sibling files, grouping by folder, base name and volume scheme. Missing parts can block extraction. [Extraction](../crates/fdownly-core/src/archive/extract.rs) validates paths, stages output and limits entry counts, expanded size and compression ratio.

[Task handling](../crates/fdownly-core/src/archive/mod.rs) supports manual extraction, retry, cancellation and optional automatic extraction. Automatic extraction defaults to off. Originals are retained. Check that interrupted work becomes retryable, pending work resumes only once and failed tasks leave no partial output at the destination.

[Secret storage](../crates/fdownly-core/src/secrets.rs) uses Windows Credential Manager, macOS Keychain or Linux Secret Service. Settings → Packages manages saved archive passwords. When the credential store is unavailable, archive passwords cannot be remembered. Saved site logins have a separate database fallback. Verify both paths and check that activity exports omit credentials.

## Verification record

Both commands passed from `apps/desktop` at the reviewed commit.

| Check | Scope |
| --- | --- |
| `tsc --noEmit` | Desktop TypeScript |
| `eslint src --quiet` | Desktop source errors only. The project now has [an ESLint configuration](../apps/desktop/eslint.config.mjs). |

The earlier DASH test failure was reported against the initial import. Rerun `cargo test -p fdownly-core` before classifying it as current or resolved.

For the next UI pass, use the configured 800 × 600 minimum window and common Windows display scales. Check keyboard focus through the table, splitter and tabs, then repeat with 10,000 downloads, simultaneous progress updates and a running extraction. Record scroll blocking and input latency with the inspector open and closed. The earlier browser preview measured about 430 ms of blocking across 40 large scroll jumps after optimization. That measurement predates the current layout.

## Archive format coverage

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
