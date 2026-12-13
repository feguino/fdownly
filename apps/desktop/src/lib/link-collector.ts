/**
 * Link Collector actions (DL-009), bulk import/export (DL-010).
 */
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { toast } from "sonner";
import i18n from "@/i18n";
import type { Download, LinkInfo } from "@/types";
import { useLinkCollector, type CollectedLink, type LinkSource } from "@/stores/link-collector";
import { useDownloadStore } from "@/stores/downloads";
import { useUIStore } from "@/stores/ui";
import { detectCategoryFromFilename, getCategoryDownloadPath } from "@/lib/download-path";
import { urlKey } from "@/lib/add-preflight";

const isTauri = () =>
  typeof window !== "undefined" && (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

/** Checks running at once. */
const PROBE_CONCURRENCY = 4;

// ---------------------------------------------------------------------------
// Probing
// ---------------------------------------------------------------------------

/** Check links (size, name, type, reachable). Only ids not already checking. */
export async function probeLinks(ids: string[]): Promise<void> {
  const store = useLinkCollector.getState();
  const wanted = new Set(ids);
  const links = store.links.filter((l) => wanted.has(l.id) && l.probe !== "checking");
  if (links.length === 0) return;
  store.setProbing(links.map((l) => l.id));
  if (!isTauri()) {
    // Browser preview: pretend every link answered.
    for (const l of links) {
      useLinkCollector.getState().applyProbe(
        l.id,
        { url: l.url, final_url: null, filename: l.filename, size: null, content_type: null, resumable: true, error: null },
        null
      );
    }
    return;
  }
  let next = 0;
  const worker = async () => {
    while (next < links.length) {
      const link = links[next++];
      // Removed while waiting? Skip it.
      if (!useLinkCollector.getState().links.some((l) => l.id === link.id)) continue;
      try {
        // eslint-disable-next-line no-await-in-loop
        const [info] = await invoke<LinkInfo[]>("probe_links", { urls: [link.url] });
        useLinkCollector.getState().applyProbe(link.id, info ?? null, info ? null : i18n.t("collector.probeFailed"));
      } catch (err) {
        useLinkCollector.getState().applyProbe(link.id, null, String(err));
      }
    }
  };
  await Promise.all(Array.from({ length: Math.min(PROBE_CONCURRENCY, links.length) }, worker));
}

/** Add URLs to the collector, tell the user, and start checking the new ones. */
export function collectUrls(urls: string[], source: LinkSource, { quiet = false } = {}): number {
  const before = new Set(useLinkCollector.getState().links.map((l) => l.id));
  const result = useLinkCollector.getState().addUrls(urls, source);
  if (!quiet || result.added > 0) {
    if (result.added > 0) {
      toast.success(i18n.t("collector.collected", { count: result.added }), {
        description: result.duplicates > 0 ? i18n.t("collector.skippedDuplicates", { count: result.duplicates }) : undefined,
      });
    } else if (result.duplicates > 0) {
      toast.info(i18n.t("collector.allDuplicates", { count: result.duplicates }));
    } else {
      toast.error(i18n.t("toasts.noUrlsFound"));
    }
  }
  const freshLinks = useLinkCollector.getState().links.filter((l) => !before.has(l.id));
  // Links that are already downloads start unticked (DL-009 duplicate check).
  const index = existingDownloadIndex(useDownloadStore.getState().downloads.values());
  const known = freshLinks.filter((l) => existingDownloadFor(l, index)).map((l) => l.id);
  if (known.length > 0) useLinkCollector.getState().setChecked(known, false);
  void probeLinks(freshLinks.map((l) => l.id));
  return result.added;
}

// ---------------------------------------------------------------------------
// Duplicates against the download list
// ---------------------------------------------------------------------------

/** Map from URL key to the download that already has it. */
export function existingDownloadIndex(downloads: Iterable<Download>): Map<string, Download> {
  const index = new Map<string, Download>();
  for (const d of downloads) {
    index.set(urlKey(d.url), d);
    if (d.final_url) index.set(urlKey(d.final_url), d);
  }
  return index;
}

export function existingDownloadFor(link: CollectedLink, index: Map<string, Download>): Download | null {
  return index.get(urlKey(link.url)) ?? (link.finalUrl ? index.get(urlKey(link.finalUrl)) : undefined) ?? null;
}

// ---------------------------------------------------------------------------
// Sending links to the download list
// ---------------------------------------------------------------------------

/**
 * Add the given links as downloads. Each goes to its category's folder (from
 * its file name), like the New Download dialog. Returns how many were added.
 */
export async function addLinksAsDownloads(
  links: CollectedLink[],
  opts: { queueId: string; start: boolean }
): Promise<number> {
  if (links.length === 0) return 0;
  if (!isTauri()) {
    toast.info(i18n.t("toasts.browseDesktopOnly"));
    return 0;
  }
  // Group by category, so one batch call per destination folder.
  const groups = new Map<string, { categoryId: string | null; links: CollectedLink[] }>();
  for (const link of links) {
    const categoryId = detectCategoryFromFilename(link.filename)?.id ?? null;
    const key = categoryId ?? "";
    if (!groups.has(key)) groups.set(key, { categoryId, links: [] });
    groups.get(key)!.links.push(link);
  }
  let added = 0;
  const done: string[] = [];
  for (const group of groups.values()) {
    // eslint-disable-next-line no-await-in-loop
    const destination = await getCategoryDownloadPath(group.categoryId);
    // eslint-disable-next-line no-await-in-loop
    const downloads = await invoke<Download[]>("add_downloads_batch", {
      downloads: group.links.map((l) => ({
        url: l.url,
        probed_info: {
          filename: l.filename || undefined,
          size: l.size ?? undefined,
          final_url: l.finalUrl ?? undefined,
        },
      })),
      destination,
      queue_id: opts.queueId,
      category_id: group.categoryId ?? undefined,
      start_immediately: opts.start,
    });
    for (const d of downloads) useDownloadStore.getState().addDownload(d);
    added += downloads.length;
    // The batch command skips URLs it cannot add; only drop the ones that made it.
    const addedKeys = new Set(downloads.map((d) => urlKey(d.url)));
    for (const l of group.links) if (addedKeys.has(urlKey(l.url))) done.push(l.id);
  }
  useLinkCollector.getState().remove(done);
  return added;
}

// ---------------------------------------------------------------------------
// Import / export (DL-010)
// ---------------------------------------------------------------------------

/** Split one CSV line into cells (RFC 4180 quotes). */
function csvCells(line: string): string[] {
  const cells: string[] = [];
  let cur = "";
  let quoted = false;
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (quoted) {
      if (c === '"' && line[i + 1] === '"') {
        cur += '"';
        i++;
      } else if (c === '"') quoted = false;
      else cur += c;
    } else if (c === '"') quoted = true;
    else if (c === ",") {
      cells.push(cur);
      cur = "";
    } else cur += c;
  }
  cells.push(cur);
  return cells;
}

const URL_IN_TEXT = /\b(?:https?|ftp):\/\/[^\s"'<>]+/gi;

/**
 * URLs in an imported file: CSV cells that are URLs, or every URL in plain
 * text (one per line, or mixed with other text). Trailing punctuation from
 * prose is dropped. Validation and de-duplication happen when collecting.
 */
export function parseLinkFile(text: string, name: string): string[] {
  const out: string[] = [];
  if (name.toLowerCase().endsWith(".csv")) {
    for (const line of text.split(/\r?\n/)) {
      for (const cell of csvCells(line)) {
        const v = cell.trim();
        if (/^(?:https?|ftp):\/\//i.test(v)) out.push(v);
      }
    }
    return out;
  }
  for (const m of text.matchAll(URL_IN_TEXT)) {
    out.push(m[0].replace(/[),.;:!?\]]+$/, ""));
  }
  return out;
}

/** A CSV cell, quoted when needed; formulas are neutralized for spreadsheets. */
function csvCell(value: string | number | null | undefined): string {
  let v = value === null || value === undefined ? "" : String(value);
  if (/^[=+\-@\t\r]/.test(v)) v = `'${v}`;
  return /[",\r\n]/.test(v) ? `"${v.replace(/"/g, '""')}"` : v;
}

export interface ExportRow {
  url: string;
  filename: string;
  size: number | null;
  status?: string;
}

/**
 * Text for an export file. `.txt`: one URL per line; `.csv`: url, filename,
 * size, status. Only URLs and names: never cookies, saved logins or paths.
 */
export function buildExport(rows: ExportRow[], format: "txt" | "csv"): string {
  if (format === "txt") return rows.map((r) => r.url).join("\n") + "\n";
  const lines = ["url,filename,size,status"];
  for (const r of rows) lines.push([r.url, r.filename, r.size ?? "", r.status ?? ""].map(csvCell).join(","));
  return lines.join("\r\n") + "\r\n";
}

const LINK_LIST_EXTENSIONS = ["txt", "csv", "lst", "list"];

/**
 * Ask for link lists (.txt/.csv/.lst) and/or .torrent files. Links in the
 * lists go to the Link Collector; each .torrent opens Add Torrent, one
 * after another.
 */
export async function importLinksFromFile(): Promise<void> {
  if (!isTauri()) {
    toast.info(i18n.t("toasts.browseDesktopOnly"));
    return;
  }
  const picked = await open({
    multiple: true,
    directory: false,
    filters: [
      { name: i18n.t("collector.linkFilesAndTorrents"), extensions: [...LINK_LIST_EXTENSIONS, "torrent"] },
      { name: i18n.t("collector.linkFiles"), extensions: LINK_LIST_EXTENSIONS },
      { name: i18n.t("torrent.fileFilter"), extensions: ["torrent"] },
    ],
  });
  const paths = picked === null ? [] : Array.isArray(picked) ? picked : [picked];
  if (paths.length === 0) return;

  const torrents = paths.filter((p) => p.toLowerCase().endsWith(".torrent"));
  const lists = paths.filter((p) => !p.toLowerCase().endsWith(".torrent"));
  for (const filePath of torrents) useUIStore.getState().openTorrent({ filePath });

  if (lists.length === 0) return;
  const urls: string[] = [];
  for (const path of lists) {
    try {
      // eslint-disable-next-line no-await-in-loop
      urls.push(...parseLinkFile(await invoke<string>("read_link_file", { path }), path));
    } catch (err) {
      toast.error(i18n.t("collector.importFailed"), { description: `${path.split(/[\\/]/).pop()}: ${err}` });
    }
  }
  // A list with no links is only worth a "no links found" toast when no
  // torrent was opened alongside it.
  if (urls.length > 0 || torrents.length === 0) collectUrls(urls, "import");
}

/** Ask where to save, then write the rows as .txt or .csv (by extension). */
export async function exportLinksToFile(rows: ExportRow[], defaultName: string): Promise<void> {
  if (rows.length === 0) {
    toast.error(i18n.t("toasts.nothingSelected"));
    return;
  }
  if (!isTauri()) {
    toast.info(i18n.t("toasts.browseDesktopOnly"));
    return;
  }
  const path = await save({
    defaultPath: defaultName,
    filters: [
      { name: i18n.t("collector.textFile"), extensions: ["txt"] },
      { name: "CSV", extensions: ["csv"] },
    ],
  });
  if (!path) return;
  const format = path.toLowerCase().endsWith(".csv") ? "csv" : "txt";
  try {
    await invoke("write_link_file", { path, contents: buildExport(rows, format) });
    toast.success(i18n.t("collector.exported", { count: rows.length }));
  } catch (err) {
    toast.error(i18n.t("collector.exportFailed"), { description: String(err) });
  }
}
