# FDownly — Main Window Design Specification

**Version:** 1.13.0 proposal  
**Status:** Proposed design; not an implementation audit  
**Project:** [feguino/fdownly](https://github.com/feguino/fdownly)
**Scope:** Desktop main window, download organization, scheduling controls, archive extraction, contextual inspector, and related interaction states.

## 1. Vision and design principles

FDownly should remain a lightweight, modern download manager while supporting the organizational power associated with JDownloader, IDM and MiPony. The redesign extends the existing application rather than replacing its visual identity. Existing queues, categories, download operations and settings should remain accessible.

- Preserve a native desktop appearance, light surfaces, restrained borders, familiar menus and recognizable FDownly branding.
- Support both comfortable browsing and high-density management; neither view should sacrifice functionality.
- Use progressive disclosure: essential commands are visible; advanced commands belong in contextual menus, inspector tabs and settings.
- Use icons with tooltips for familiar compact actions; reserve visible labels for primary commands and ambiguous operations.
- Separate packages, categories, queues and download execution priorities; they are different concepts.
- Never let an ordinary click unexpectedly start a download, move a file, extract an archive or delete data.
- Make keyboard navigation, multi-selection and batch operations first-class capabilities.
- Keep the UI responsive during transfers, disk operations, extraction and large-list updates.

## 2. Main window architecture

```text
┌───────────────────────────────────────────────────────────────────────────────┐
│ FDownly – Download Manager                                           ─  □  ×  │
├───────────────────────────────────────────────────────────────────────────────┤
│ File   Edit   Queues   View   Window   Help                                   │
├───────────────────────────────────────────────────────────────────────────────┤
│ + Add ▾   Start   Pause   Remove   Queues ▾ │ ⇈  ↑  ↓  ⇊ │ Tools ▾ Settings   │
├───────────────────┬───────────────────────────────────────────────────────────┤
│ QUEUES            │ Status ▾  Queue ▾  Category ▾  Group by package           │
│ ACTIVE            │ Search…                         List | Detailed           │
│                   ├────────────────────────────────────┬──────────────────────┤
│ CATEGORIES        │ Name | Size | Progress | Status    │ File.part1.rar     × │
│ All Categories    │ ▾ Package A                        │ ▓▓▓▓▓░░ 62%  Pause   │
│ Music             │    File.part1.rar                  │ Details | Mirrors    │
│ Videos            │    File.part2.rar                  │ Archive | Activity   │
│ Documents         │ ▸ Package B                        │                      │
│ Images            │   Standalone download              │ Transfer, Organize,  │
│ Archives          │                                    │ Location, Checksum   │
│ Programs          │                                    │                      │
│ PACKAGES          │                                    │                      │
│ All Packages      │                                    │                      │
│ Unpack Tasks      │                                    │                      │
├───────────────────┴────────────────────────────────────┴──────────────────────┤
│ Active | Queued | Completed          Total speed | Disk free | Speed limit    │
└───────────────────────────────────────────────────────────────────────────────┘
```

The diagram is schematic: actual controls should reflow with window width. The existing list-card layout remains available. The generated detailed-view mockup is a visual reference, not a source of valid transfer statistics or a pixel-perfect implementation contract.

### 2.1 Regions and sizing

| Region | Proposed sizing at 100% display scale | Behavior |
|---|---|---|
| Title bar | Native platform metrics | Existing window controls; retain application icon |
| Menu bar | 24–30 logical px | Conventional desktop commands and shortcuts |
| Main toolbar | 48–56 px | Primary operations, order controls, overflow |
| Sidebar | 240–280 px default; 190–340 px adjustable | Resizable, collapsible, independent scrolling |
| Filter bar | 44–48 px | Filters, grouping, search and view mode |
| Workspace | Remaining width and height | Virtualized scrolling; sticky detailed-view headers |
| Inspector | About 28% of the workspace width; 288 px minimum | Detailed view only; right of the table in the same card; resizable, closable; cap at half the workspace width |
| Status bar | 28–32 px | Global aggregate information and quick speed-limit access |

Suggested baseline window size: 1280 × 800 logical px. Target minimum: 900 × 600, subject to testing with the existing framework. At narrow widths, move secondary toolbar commands into overflow, collapse sidebar if requested, and allow horizontal table scrolling. Do not compress text to illegibility.

## 3. Visual system

### 3.1 Color tokens (light theme)

These values are proposed starting points, not extracted from the existing application's theme files. Reuse existing compatible theme tokens where available.

| Token | Value | Purpose |
|---|---|---|
| Window background | `#F5F7FA` | App shell |
| Surface | `#FFFFFF` | Workspace, inspector, toolbar |
| Subtle surface | `#F8FAFC` | Headers and hover surfaces |
| Border | `#DDE2E8` | Dividers, inputs, table separators |
| Text primary | `#18212F` | Names and labels |
| Text secondary | `#596579` | Metadata |
| Accent | `#2563EB` | Focus, selection, active download progress |
| Selected surface | `#E8F0FF` | Selected row |
| Success | `#15803D` | Completed / extracted |
| Warning | `#B45309` | Paused / attention needed |
| Danger | `#DC2626` | Failed / destructive actions |
| Neutral | `#64748B` | Queued / canceled / inactive |

Use lighter tints for status backgrounds and darker foregrounds for readability. Do not rely on color alone: combine status text, icon and progress value. Support the existing dark/system theme if present; define semantic dark equivalents rather than inverting colors mechanically.

### 3.2 Typography, spacing and controls

- Windows: Segoe UI or the current native/system UI font; platform fallback elsewhere.
- Main text 13–14 px; metadata 11–12 px; toolbar labels 12–13 px; section titles 13 px semibold; inspector title 15–16 px semibold.
- Use tabular digits for speeds, sizes, ETAs and percentages. Keep text scaling enabled.
- Spacing scale: 4, 8, 12, 16, 24 px. Input/button height 30–34 px; icon 16–20 px; common radius 4–6 px.
- Avoid heavy shadows, oversized rounded cards, excessive badges and decorative gradients.
- Use visible focus indicators, hover states, disabled states and tooltips with shortcut hints.
- Preserve system high-contrast support where the framework permits. Target WCAG AA contrast for readable text and meaningful controls.

## 4. Menu and main toolbar

### 4.1 Toolbar actions

| Control | Behavior |
|---|---|
| Add ▾ | Default: add URL(s). Dropdown: add links from clipboard, add batch links, create package, import supported link list |
| Start | Start/resume selected eligible items; package selection targets eligible descendants |
| Pause | Pause selected active items; do not reset progress |
| Remove | Open removal confirmation when required; distinguish record removal from disk deletion |
| Queues ▾ | Existing queue controls: start/stop queue, schedule, manage queues, move selection |
| Move to top / up / down / bottom | Change manual order within the relevant queue/package scope |
| Tools ▾ | Proposed link collector, archive extraction manager, clipboard monitoring toggle, network/speed controls |
| Settings | Open settings dialog; preserve current configuration organization |

Order buttons are icon-only with tooltips. Disable unavailable commands and explain why. On narrow windows, hide secondary controls in an overflow menu. Do not add permanent toolbar buttons for every archive operation.

### 4.2 Menu organization

| Menu | Proposed commands |
|---|---|
| File | Add URL(s), Add from clipboard, Import links, Create package, Exit |
| Edit | Select all, Rename, Edit properties, Copy link, Find, Remove |
| Queues | Existing queue management, Move to queue, Manual ordering, Priority |
| View | List, Detailed, Columns, Density, Group by package, Sidebar, Inspector, Reset layout |
| Window | Existing window behavior, Show main window, Show extraction manager |
| Help | Documentation, shortcuts, About |

Keep existing supported commands even if not explicitly listed. Menu and context-menu commands must share action handlers, eligibility rules and shortcut definitions.

## 5. Sidebar

Retain the original FDownly sidebar structure, with a new Packages section.

- **Queues:** queue names, state and optional counts; selection filters workspace. Preserve current queue scheduling and configuration.
- **Active:** compact live download summaries (name, progress, speed). Clicking selects/reveals the corresponding row. Limit visible items or collapse this section when many downloads are active.
- **Categories:** All Categories, Music, Videos, Documents, Images, Archives, Programs and custom categories. Retain Add Category access. Counts, if shown, must have a consistent definition.
- **Packages:** All Packages, Unpack Tasks, optionally user-pinned packages. All Packages switches to package-grouped workspace; Unpack Tasks opens extraction task list.

Sidebar filters and top filters represent the same state; avoid conflicting duplicate filters. Selecting a category in the sidebar updates its dropdown. Preserve expanded/collapsed sections and width between sessions. A collapsed sidebar should remain recoverable through View or a visible toggle.

## 6. Workspace, filters and search

Top filter bar: status, queue, category, Group by package toggle, search, List/Detailed segmented selector. A compact sort control is retained in List mode; Detailed mode uses column headers and an explicit manual-order option.

Status filter options: All, Active, Queued, Paused, Completed, Failed, Canceled, and Waiting/Retrying where supported. Extraction state is separate; provide an archive filter later if useful. Filters combine using AND; multi-value choices within one filter use OR. Search matches file and package names; optionally source host and destination path via advanced search. Search updates without blocking the UI, and a clear button restores the current unsearched filter state.

In grouped mode, show a package if any descendant matches; show matching children only, with a visible match count and indication of hidden children. Package-level operations must explicitly communicate whether they affect all descendants, not only visible matches. Keep selection if the item remains visible; otherwise clear or visibly explain hidden selection. Provide empty states for no downloads, no filter results and empty queue/package.

## 7. Display modes

### 7.1 List view (existing card-based mode)

Preserve the current visual style: expandable download cards, filename, compact status, category, size, progress, speed, ETA, quick action and overflow. Add optional package header cards with folder icon, package name, child count, aggregate progress and state. Children are indented modestly. Standalone files remain top-level items.

Card height approximately 64–76 px; compact card option may use 52–60 px. Avoid duplicating metadata already visible. Selected cards use a subtle accent border/surface. Expand/collapse changes hierarchy only; inspector visibility is controlled independently.

### 7.2 Detailed view (new)

Use a virtualized hierarchical data grid with expandable package rows, sticky headers, compact file rows and user-configurable columns. Default row height 34 px; compact 28 px; comfortable 40 px. Package rows may use semibold names and a slightly tinted background.

| Column | Default | Width (approx.) | Notes |
|---|---|---|---|
| Name | Yes | 300+, flexible | File icon, hierarchy, name; ellipsis + full-name tooltip |
| Status | Yes | 110 | Icon and label |
| Size | Yes | 95 | Expected total size; unknown represented by — |
| Progress | Yes | 150 | Bar + percentage; optional transferred bytes |
| Speed | Yes | 105 | Current measured rate |
| ETA | Yes | 100 | Estimated remaining time; — when unknown |
| Priority | Yes | 100 | Inherited/explicit priority; inline edit or menu |
| Actions | Yes | 36 | Context menu |
| Downloaded | Optional | 110 | Actual transferred bytes |
| Queue | Optional | 110 | Queue name |
| Category | Optional | 110 | Category name |
| Source host | Optional | 140 | Hostname, not entire signed URL |
| Destination | Optional | 220 | Effective path |
| Added / Completed | Optional | 150 each | Local date/time |
| Connections | Optional | 90 | Active/allowed, if supported |
| Archive status | Optional | 130 | Detection/extraction status |
| Order | Optional | 60 | Manual order rank within scope |

Allow resize, reorder, hide/show and reset columns. Keep Name visible; horizontal scrolling at narrower widths. Offer a column-header context menu and density submenu. Persist column layout and view preference. Clicking headers sorts; manual order must be explicitly selected before dragging to reorder. Package hierarchy must remain intact under sorting, with sibling sorting within scope. Numeric columns sort numerically; unknown values remain distinct from zero.

### 7.3 Shared selection and navigation

Single click selects a row and opens inspector by default (configurable). Ctrl-click toggles selection; Shift-click selects a range of visible rows. Right-click an already selected row preserves multi-selection; right-click an unselected row selects that row. Arrow keys navigate, Space can expand/collapse package when focused on its expander, and Enter opens properties by default. Double-click behavior is configurable; safe default is properties, not running an executable. Switching display modes retains filters, selected IDs and inspector state whenever possible.

## 8. Packages

A package is a logical collection of downloads sharing configurable properties. It is not a category or a queue and need not correspond to an archive.

| Concept | Purpose |
|---|---|
| Package | Organize related files and shared destination/extraction settings |
| Category | Classification and filtering by content type |
| Queue | Scheduling and execution constraints |
| Priority | Relative scheduler preference within eligible downloads |

### 8.1 Creation and membership

Create packages from Add dialog, selected downloads, clipboard/batch-link workflow or package manager. The Add dialog offers existing package, new package or no package. New package fields: name, parent download folder, create subfolder, queue default, priority default and optional archive settings. Allow standalone downloads. A file belongs to at most one package in this initial design; nested packages are deliberately excluded.

Context menu supports Add to package, Move to package, Create package from selection, Remove from package and Rename package. Moving membership is a logical change by default; it must not silently move completed files. Show a preview and confirmation if the user requests physical relocation. For active transfers, defer any destination change until a safe pause/restart boundary supported by the engine. Preserve existing partial data and explain restrictions.

### 8.2 Folder resolution and inheritance

Example: parent path `D:\Downloads`, package folder `Android development`, file `platform-tools.zip` → `D:\Downloads\Android development\platform-tools.zip` when subfolder is enabled. If disabled, files download directly under the selected parent path. Allow per-download destination override where supported, with clear inherited/overridden indication and a Reset to inherited action.

Sanitize invalid platform path characters, reserved names and traversal sequences. Validate writable paths and collisions. Distinguish package display name from folder name; renaming a package does not automatically rename an existing disk folder. Display effective path in inspector. Prefer a single resolved path operation so package subfolder is never appended twice.

Queue and priority may be inherited by new/eligible members, with optional explicit file overrides. Package changes must show scope and preserve explicit overrides unless the user chooses to replace them. If members occupy multiple queues, display Mixed; moving an entire package to one queue is an explicit operation.

### 8.3 Aggregate status and progress

- Total size: sum known expected file sizes; indicate if unknown sizes exist.
- Progress: sum transferred bytes divided by sum known expected bytes, capped visually at 100%; indicate partial aggregate if unknown sizes make percentage unreliable. Do not average individual percentages.
- Speed: sum current measured rates of active children.
- ETA: approximate only when a defensible estimate is possible; account for queued children, concurrency and effective scheduling. Otherwise show —.
- Package state: active if any child active; completed only when all intended downloads complete; show failed/paused/queued counts for mixed states. Extraction status remains independent of download completion.
- Expand/collapse state persists. Package removal offers keep downloads as standalone, remove records, or explicitly delete files, with clear consequences.

## 9. Download ordering and priorities

### 9.1 Manual ordering

Support drag handle on hover/focus, drag-and-drop and four movement buttons (top, up, down, bottom). Enable only when Manual order is the active sort and the scope is unambiguous. Show insertion indicator, multi-item drag preview and invalid-drop feedback. In a filtered list, disable manual reordering initially to avoid ambiguous hidden positions; explain how to clear filters. Reorder selected rows as a stable block; preserve their relative order.

Package headers can be reordered among peer groups in manual grouped view. Reordering files inside a package changes sibling order. In ungrouped manual queue view, file order is the actual queue order. Define package movement as a bulk scheduler-order operation only for members in a single queue; mixed-queue packages cannot be bulk-reordered without resolving queue scope. Cross-package movement is a separate explicit membership operation (e.g., modifier/drop confirmation), not an accidental reorder.

### 9.2 Scheduler semantics

Suggested priority levels: Lowest, Low, Normal, High, Highest, with Normal default. Within a queue, eligible higher-priority items are considered first; ties follow persisted manual order. Respect queue schedules, concurrency, host constraints, retries, paused states and existing global limits. Changing order or priority does not preempt active transfers by default. An explicit Start now action may request immediate scheduling within configured safety/concurrency limits; it must not silently exceed them. Preserve existing queue-level priority rules as the outer scheduling policy, subject to engine verification.

Show inherited priority in the inspector and table. Offer batch priority changes and Reset to inherited. Persist rank transactionally, avoid duplicates, and reconcile ranks after add/remove/move operations. Keep UI order separate from transient sort order.

## 10. Contextual inspector (right panel)

The inspector is part of the detailed view: it sits to the right of the table, inside the same card, separated by a one-pixel splitter. The list view has no inspector; a list card opens its details in place. A toggle in the filter bar is always present: pressed when the inspector is open, disabled in the list view. If manually closed, respect that preference until explicitly reopened. Persist visibility, width and selected tab. Content is one column; with nothing selected, the panel says to select a download.

Header: file-type tile, filename, source host, progress bar with the one-line state summary, the state's primary action (Pause, Resume, Retry, Open file, Stop sharing), Open folder and Copy URL. Tabs for a download: **Details | Mirrors (Torrent for torrents) | Archive | Activity**; for a package or a multi-selection: **Details | Activity**. Disable irrelevant tabs with explanation. The download's package is a field in Details (Organize); selecting a package header shows its shared settings. Multi-selection offers package actions; only explicitly changed fields are applied.

### 10.1 Package details

Header: folder icon, name, child count, compact aggregate state. Fields:

| Field | Behavior |
|---|---|
| Package name | Editable; validated; display name independent of disk folder |
| Download path | Parent folder input + Browse; effective folder preview |
| Create subfolder | Checkbox; optional editable folder name |
| Queue | Default queue dropdown; explicit apply-to-members action |
| Priority | Inherited/default priority dropdown |
| Auto extract archives | Inherit global / On / Off |
| Archive password | Masked input, reveal control, clear action; optional |
| Extraction destination | Same as download / package subfolder / custom path |

### 10.2 Download details

The header carries filename, host, progress, speed and ETA. Details groups the rest in sections: Transfer (size, downloaded bytes, segments and their bar, retries, timestamps, last error), Organize (package, priority, queue, category), Location (destination, source host, original/source URL masked or shortened when sensitive) and Checksum. Offer copy URL, open folder, edit destination, rename, and connection settings if supported. Active-state limitations must be visible; prevent unsafe mid-transfer changes.

### 10.3 Archive tab

Detected format, archive set membership, missing parts, extraction state, destination, password availability (never display plaintext by default), auto-extraction policy, overwrite policy, post-extraction cleanup, extraction progress and last error. Actions: Extract, Cancel extraction, Retry, Change password, Open extracted folder. Disable unsupported actions with reasons.

### 10.4 Activity tab

Chronological events: added, queued, started, paused, resumed, retry, completed, moved, extraction started/completed/failed. Show timestamp, event, concise message and severity. Allow copy diagnostic details with secrets redacted. Keep logs bounded according to a configurable retention policy. Separate user-readable events from verbose debug logs.

### 10.5 Editing behavior

For safe metadata fields, save on Enter, blur or explicit Apply; show Saving / Saved / Error unobtrusively. For path changes, queue changes affecting children, physical moves, password persistence and destructive cleanup, use explicit confirmation or Apply. Escape cancels an uncommitted field edit. Validate inline and keep unsaved values visible after errors. Do not claim changes saved until persistence succeeds. Avoid overwriting an actively edited value during background refresh.

## 11. Archive extraction

### 11.1 Supported scope

Initial proposed formats: ZIP, RAR/RAR5, 7z and multipart variants supported by the chosen backend. Optional later formats: TAR, GZIP, BZIP2, XZ. Verify format and encryption support, licensing, platform packaging and deployment before selecting a backend. Do not assume an existing extraction library is available in FDownly.

An archive set is separate from a package: one package may contain multiple independent archives and ordinary files. Detect multipart patterns such as `.part1.rar`, `.part01.rar`, `.rar` + `.r00`, `.7z.001` and `.zip.001` where supported. Use filename pattern plus archive metadata when available; avoid grouping unrelated files solely by a common prefix. If uncertain, let the user select/confirm parts.

### 11.2 Workflow and state machine

```text
Detected → Waiting for parts → Ready → Queued for extraction → Extracting
                                              ↓                     ↓
                                      Needs password         Extracted / Failed
                                              ↓                     ↓
                                      Password provided         Retry / Cancel
```

Actual task state also supports Canceled and Unsupported. Extraction starts only when required parts are present, completed and readable. Trigger automatically if effective policy enables it; otherwise show Ready to extract. Never report extraction success until backend verification succeeds. Wrong password produces Needs password, not an endless retry loop. Display missing parts and allow rescan. Cancel stops work safely and identifies incomplete outputs; do not delete original archives.

### 11.3 Password and destination policy

Password resolution: explicit archive-set password → package password → saved password store (every password the user saved is tried) → ask the user. No password guessing or brute force beyond the saved list. Store secrets using platform credential storage when available, or session-only memory by default. Do not write plaintext passwords to ordinary settings, logs, exports or analytics. Offer clear/forget and reveal controls; do not expose secrets in activity messages. If secure persistent storage cannot be implemented, disclose that and provide session-only storage.

Extraction destination options: alongside archive, dedicated archive-named subfolder, package folder, custom folder. Show effective destination before extraction. Default conflict policy: Ask; for unattended extraction default Skip or Rename rather than silently overwrite. Optional explicit Overwrite policy requires warning. For auto-extraction, default off until user opts in globally or per package. Delete source archives after successful extraction is off by default and only applies after all expected outputs are verified and no task still references the source parts.

### 11.4 Security and robustness

Validate each output path against destination root; reject absolute paths, traversal, unsafe symlinks/hardlinks and device paths. Enforce reasonable limits on expanded bytes, entry count, nesting and disk availability; guard against decompression bombs. Do not automatically execute extracted files. Treat archive content and filenames as untrusted. If using an external extractor, pass structured arguments without shell interpolation, redact credentials, verify executable origin and handle cancellation/exit codes. Prefer staging output and safe commit where feasible. Handle corrupt archives, insufficient disk, permission errors, missing parts, unsupported encryption, collisions and interruption with actionable errors. Separate extraction worker concurrency from network transfer concurrency.

### 11.5 Unpack Tasks workspace

Show archive name, package, status, destination, progress, elapsed time and error. Provide queue controls for eligible tasks, retry, cancel, open destination, clear completed records. Keep download and extraction progress independent. Persist task metadata without secrets, recover interrupted tasks safely on restart, and avoid duplicating successful extractions.

## 12. Context menus

Context menus adapt to selected entity, state and number of items. Avoid long flat menus by grouping related actions into submenus. Use a shared action registry with label, icon, shortcut, eligibility predicate, scope, confirmation rule and handler. Hide irrelevant actions; disable temporarily unavailable but useful actions with explanatory tooltip where supported.

### 12.1 File context menu

```text
Start / Resume
Pause
Cancel download…
Restart download…
────────────────────────
Open file                       (completed, safe file exists)
Open containing folder
Copy download link
Copy destination path
────────────────────────
Move order                    ▸ Top / Up / Down / Bottom
Priority                      ▸ Lowest / Low / Normal / High / Highest / Inherit
Move to queue                 ▸ Available queues
Package                       ▸ Move to / Create from selection / Remove membership
Category                      ▸ Existing categories / Auto-detect
────────────────────────
Archive                       ▸ Extract / Extract to… / Set password… / Retry
Rename…
Change download destination…
Properties
────────────────────────
Remove from list…
Delete file and remove…        (destructive, explicit confirmation)
```

For failed items show Retry as the primary operation. Restart must explain whether it discards partial data; prefer Resume/Retry when possible. Open file never automatically runs following completion. Existing automatic post-download actions should remain opt-in and visibly configurable. Copy URL must be an explicit user action; avoid leaking URLs containing authentication tokens through logs or previews.

### 12.2 Package context menu

Start eligible downloads, Pause active downloads, Cancel eligible downloads, Add links to package, Rename package, Expand/Collapse, Move order (eligible scope), Priority, Move to queue, Set category for children, Change package destination, Open package folder, Extract all ready archives, Set archive password, Package properties, Dissolve package (keep files as standalone), Remove package/download records, Delete package files (explicit scope and confirmation).

### 12.3 Multi-selection and empty workspace

Multi-selection: start/pause/retry eligible items, move order, batch priority, queue/category assignment, create or move to package, extract eligible archive sets (deduplicated), copy links, remove records, delete selected files with confirmation. Show affected count and report partial failures. Do not apply a package operation twice when both parent and child are selected.

Empty workspace: Add URL(s), Add from clipboard, Create package, Paste links, Refresh/rescan where meaningful, View mode, Columns, Group by package. Header context menu: show/hide columns, density, reset columns, sort and manual order.

## 13. Additional useful capabilities

These are proposed enhancements inspired by common download-manager workflows, not claims that FDownly or a specific competitor implements them in exactly this way. Prioritize compatibility with existing features.

| Feature | Priority | UX placement |
|---|---|---|
| Batch add and duplicate detection | P1 | Add dialog; show duplicate decision before adding |
| Clipboard monitoring (opt-in) | P2 | Tools + settings; capture only supported links while enabled |
| Link Collector / staging | P2 | Tools or separate workspace; review links, names, package assignment before enqueue |
| Per-download/queue limits | P2 | Inspector/queue settings; reuse existing global controls |
| Retry and backoff visibility | P1 | Download tab and status tooltip; reuse current retry engine |
| Checksum verification | P2 | Download tab; optional expected hash and explicit verification result |
| Completed file missing detection | P1 | Status/inspector; locate moved file or redownload explicitly |
| Notifications | P2 | System notifications and activity; configurable completion/error/extraction alerts |
| Export/import links and metadata | P2 | File menu; exclude passwords and sensitive URLs by default |
| Bandwidth scheduling | P3 | Queue/settings; extend existing scheduler only if required |
| Browser integration | P3 | Settings; separate implementation/security review |

P1 = core/high-value; P2 = next increment; P3 = later. Link Collector is a staging area, not another name for the download queue. Automatic clipboard capture must not start downloads without user approval unless explicitly configured.

## 14. Status bar and feedback

Left: active, queued and completed counts (global, independent of current filters; tooltip explains scope). Right: aggregate transfer speed, available disk space for selected/default download destination, global speed limit toggle/quick popover. If multiple disks are used, identify which volume is shown and expose other destination volumes in tooltip. Use — for unknown metrics rather than invented numbers. Extraction may add a compact active-task indicator when relevant.

Use unobtrusive inline notifications for noncritical successes; actionable warnings for failed tasks, missing paths and insufficient disk. Modal dialogs are reserved for destructive operations, decisions that block progress and sensitive settings. Support copyable error details and explicit retry actions.

## 15. Dialogs and keyboard navigation

Add dialog: multiline URL entry, clipboard paste, validation, duplicate detection, inferred filename, category, queue, package choice, destination preview and Add / Add and start options. Package dialog: shared defaults and folder preview. Extraction dialog: archive set, destination, password, conflict policy and source cleanup (off by default). Removal dialog: affected count, keep local files vs delete local files; default keep local files. Confirm irreversible deletion and list partial-file consequences.

Proposed shortcuts (resolve against existing mappings before implementation):

| Shortcut | Action |
|---|---|
| Ctrl+N | Add download(s) |
| Ctrl+V | Paste links when workspace focused; normal paste in inputs |
| Ctrl+F | Focus search |
| Ctrl+A | Select visible rows when workspace focused |
| F2 | Rename selected item |
| Delete | Open remove dialog; never silently delete disk files |
| Alt+Enter | Properties |
| Alt+Up / Alt+Down | Move selection up/down in manual order |
| Ctrl+1 / Ctrl+2 | List / Detailed view |
| Ctrl+I | Toggle inspector |
| Esc | Close menu/dialog or cancel field edit |

Keyboard shortcuts must not interfere with text editing. All drag operations need keyboard alternatives. Preserve focus after updates and dialogs. Screen readers should receive row name, status, progress, expanded state and selection. Do not announce every speed update; announce meaningful changes at a controlled rate.

## 16. Proposed data and application architecture

The following is a conceptual model, not a migration script. Adapt field names and storage to the actual repository after inspecting current schemas and engine APIs.

```text
Package
  id, name, parent_download_path, create_subfolder, folder_name
  default_queue_id?, default_priority, auto_extract_policy
  extraction_destination_policy, extraction_custom_path?
  archive_secret_ref?, created_at, updated_at

Download (extend existing entity)
  existing fields + package_id?, destination_override?, priority_override?
  manual_order_rank, queue_id, archive_set_id? (or membership relation)

ArchiveSet
  id, package_id?, format, detection_state, primary_download_id?
  expected_parts_metadata, secret_ref?, destination_policy_override?

ArchivePart
  archive_set_id, download_id, part_number?, required

ExtractionTask
  id, archive_set_id, state, destination, progress?, conflict_policy
  cleanup_policy, created_at, started_at?, completed_at?, error_code?

UIPreferences
  view_mode, density, visible_columns, column_order, column_widths
  sort_mode, group_by_package, sidebar_width, expanded_sections
  inspector_height, inspector_visibility, auto_open_inspector, active_tab
```

Use stable IDs; never rely on filenames or row indices as identity. Keep package membership separate from physical paths. Existing downloads migrate as standalone downloads with preserved queue, category, file path and progress. Introduce nullable fields and safe defaults. Reconcile archive-set membership when files move or are removed. Use a credential reference, not password text, in persistent entities.

Suggested services/adapters: existing download engine, package service, order/scheduler adapter, archive detector, extraction worker, credential store, action registry, preference store, activity service. UI invokes commands rather than mutating worker state directly. Use asynchronous operations, cancellation tokens and event/state updates appropriate to the current stack. Throttle high-frequency visual progress updates (e.g., 250–500 ms initially), avoid full-table rebuilds and preserve scroll position. Worker updates are not allowed to overwrite pending user edits. Use transactional changes for membership/order updates and test interrupted operations.

## 17. Implementation roadmap

1. **Repository audit and UI foundation:** inspect current UI components, state/store, queue semantics, database, theme, shortcuts and capabilities. Establish migration/backward compatibility plan. Keep original List mode working.
2. **Detailed view and shared commands:** virtualized table, configurable columns, shared selection, filters, manual sort, context menu registry, layout persistence.
3. **Package model and inspector:** package creation/membership, path inheritance, aggregate state, grouped list/table, editable inspector, safe move operations.
4. **Ordering and priority integration:** persist ranks, connect to existing scheduler, add drag/drop and movement buttons, handle multi-selection and mixed queues.
5. **Archive extraction:** backend selection/licensing review, multipart detection, secure passwords, extraction worker, task view, error recovery and security tests.
6. **Polish and productivity:** batch workflows, optional Link Collector, notification controls, accessibility, performance and upgrade regression testing.

Implementation order may change after repository audit. Do not replace the existing download engine merely to support the redesigned UI.

## 18. Acceptance criteria

- [ ] Existing downloads, queues, categories and settings survive upgrade; original List mode is still available.
- [ ] List and Detailed views share identical selection and filter state; mode and column preferences survive restart.
- [ ] Detailed view supports adjustable columns, density, hierarchical packages and independent scrolling.
- [ ] Package creation, assignment, removal and rename work without implicit physical file moves.
- [ ] Effective destination is predictable, validated and displayed before download; overrides are explicit.
- [ ] Package progress is byte-weighted and unknown sizes are handled honestly.
- [ ] Manual ordering works by drag/drop, buttons and keyboard, persists, and affects eligible scheduler order without unexpectedly preempting active transfers.
- [ ] Sorted/filtered or mixed-queue contexts prevent ambiguous reordering and explain why.
- [ ] Inspector opens on selection according to preference, resizes/collapses, handles standalone/package/multi-selection and validates edits.
- [ ] Context menus reflect state, preserve selection and never silently delete files.
- [ ] Supported single and multipart archives extract manually and automatically according to effective policy; incomplete sets wait.
- [ ] Wrong passwords, missing parts, corrupt files, disk errors and cancellation produce recoverable states.
- [ ] Passwords are absent from plaintext settings, logs and exports; path-traversal and expansion-limit tests pass.
- [ ] Originals remain intact by default; cleanup occurs only after verified successful extraction when explicitly enabled.
- [ ] Restart recovers persisted ordering and interrupted extraction safely without duplicate work.
- [ ] Keyboard-only operation, focus visibility, scaling and accessible status labels work.
- [ ] Large lists (test with 10,000 records), simultaneous transfer updates and extraction do not freeze the workspace; establish measured performance budgets on target hardware.
- [ ] The application remains usable at minimum window size and common Windows display scales.

## 19. Decisions and open questions

**Proposed design decisions:** detailed mode defaults to grouped packages when enabled; no nested packages initially; standalone files remain supported; order and priority are distinct; active transfers are not preempted by ordinary reorder; auto-extraction and archive deletion are off by default; inspector edits use safe autosave with explicit confirmation for high-impact changes; advanced tools are progressively disclosed.

**Requires verification before coding:** actual UI framework and reusable components; existing queue priority and scheduling behavior; current database and migration mechanism; archive backend availability and licensing; platform credential storage; supported resume/relocation behavior; shortcuts and existing post-download operations. Exact icon set, dark-theme tokens and minimum dimensions should be validated against current implementation. The visual mockup contains illustrative filenames, paths, transfer metrics and states, not authoritative download data. No repository source files have been changed by this specification.

## 20. Definition of done

The redesigned main window should feel like FDownly, not a clone of another manager. A user who only downloads a few files can continue using the original simple List experience. A user managing hundreds of links, multipart archives and multiple queues can use Detailed view, packages, ordering, the inspector and contextual commands without leaving the main workflow. All new operations must preserve data integrity and clearly communicate their effects.
