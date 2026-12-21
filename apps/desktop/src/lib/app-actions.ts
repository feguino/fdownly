/**
 * Commands shared by the menu bar, the toolbar and keyboard shortcuts.
 * Each one works from the stores directly, so it can run outside React.
 */
import { useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import i18n from "@/i18n";
import { useUIStore } from "@/stores/ui";
import { useDownloadStore, selectFilteredDownloads } from "@/stores/downloads";
import { useQueueStore, selectQueuesArray, translateQueueName } from "@/stores/queues";
import { useCategoryStore } from "@/stores/categories";
import { useSettingsStore } from "@/stores/settings";
import { useUpdateStore } from "@/stores/update";
import { useViewPreferences } from "@/stores/view-preferences";
import { parseUrls } from "@/lib/utils";
import { setPendingClipboardUrls } from "@/lib/events";
import { checkForUpdates, getReleasesPageUrl } from "@/lib/version";
import { openExternal } from "@/lib/links";
import { openMagnetIn } from "@/lib/torrent";
import type { Download, Queue } from "@/types";

const t = i18n.t.bind(i18n);

export const isTauri = () =>
  typeof window !== "undefined" &&
  (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

/** macOS keeps its own native menu bar at the top of the screen. */
/** What the system calls the place deleted files go to. */
export const recycleBinKey = typeof navigator !== "undefined" && /Windows/i.test(navigator.userAgent)
  ? "recycleBin.windows" : "recycleBin.other";

export const isMac = typeof navigator !== "undefined" && /Mac/i.test(navigator.userAgent);

/** "Ctrl+N" on Windows and Linux, "⌘N" on macOS. */
export function shortcutLabel(keys: string): string {
  if (!isMac) return keys;
  return keys.replace(/Ctrl\+/g, "⌘").replace(/Shift\+/g, "⇧").replace(/Alt\+/g, "⌥");
}

function desktopOnly(): boolean {
  if (isTauri()) return false;
  toast.info(t("appMenu.desktopOnly"));
  return true;
}

// ---------------------------------------------------------------------------
// File
// ---------------------------------------------------------------------------

const DEFAULT_QUEUE_ID = "00000000-0000-0000-0000-000000000000";

const allDownloads = () => Array.from(useDownloadStore.getState().downloads.values());

/** File → Export Downloads: every download and queue as JSON (no cookies or passwords). */
export async function exportDownloads(): Promise<void> {
  if (desktopOnly()) return;
  try {
    const { save } = await import("@tauri-apps/plugin-dialog");
    const { writeTextFile } = await import("@tauri-apps/plugin-fs");
    const filePath = await save({ filters: [{ name: "JSON", extensions: ["json"] }], defaultPath: "fdownly-export.json" });
    if (!filePath) return;
    const data = {
      version: "1.0",
      exportedAt: new Date().toISOString(),
      downloads: allDownloads().map((d: Download) => ({
        url: d.url,
        filename: d.filename,
        destination: d.destination,
        status: d.status,
        size: d.size,
        queue_id: d.queue_id,
      })),
      queues: selectQueuesArray(useQueueStore.getState()),
    };
    await writeTextFile(filePath, JSON.stringify(data, null, 2));
    toast.success(t("toasts.dataExported"));
  } catch (error) {
    console.error("Failed to export data:", error);
    toast.error(t("toasts.exportFailed"));
  }
}

/**
 * File → Import Downloads: adds the downloads of an exported JSON file. The
 * file picks the links and folders, so it asks first and starts nothing.
 */
export async function importDownloads(): Promise<void> {
  if (desktopOnly()) return;
  try {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const { readTextFile } = await import("@tauri-apps/plugin-fs");
    const filePath = await open({ filters: [{ name: "JSON", extensions: ["json"] }], multiple: false });
    if (!filePath) return;
    const data = JSON.parse(await readTextFile(filePath as string));
    if (!data.version || !Array.isArray(data.downloads)) {
      toast.error(t("toasts.invalidExportFormat"));
      return;
    }
    const items = (data.downloads as Partial<Download>[]).filter((d) => d?.url && d.destination);
    if (items.length === 0) {
      toast.error(t("toasts.invalidExportFormat"));
      return;
    }
    const folders = [...new Set(items.map((d) => d.destination))];
    const shown = folders.slice(0, 5).join(", ") + (folders.length > 5 ? ", …" : "");
    useUIStore.getState().openConfirmDialog({
      title: t("menu.confirmImport.title"),
      description: t("menu.confirmImport.description", { n: items.length, folders: shown }),
      confirmLabel: t("menu.confirmImport.confirm"),
      onConfirm: () => void addImported(items),
    });
  } catch (error) {
    console.error("Failed to import data:", error);
    toast.error(t("toasts.importFailed"));
  }
}

async function addImported(items: Partial<Download>[]): Promise<void> {
  const queues = useQueueStore.getState().queues;
  let added = 0;
  // One at a time keeps the order of the file.
  for (const { url, destination, queue_id } of items) {
    const queue = queue_id && queues.has(queue_id) ? queue_id : DEFAULT_QUEUE_ID;
    try {
      // eslint-disable-next-line no-await-in-loop
      await invoke("add_download", { url, destination, queue_id: queue, start_later: true });
      added++;
    } catch (err) {
      console.error("Failed to import download:", err);
    }
  }
  if (added > 0) toast.success(t("toasts.imported", { n: added }));
  else toast.error(t("toasts.importFailed"));
}

/** Delete a queue; its downloads go to the Default queue. False if it failed. */
export async function deleteQueue(id: string): Promise<boolean> {
  try {
    if (isTauri()) await invoke("delete_queue", { id });
  } catch (err) {
    console.error("Failed to delete queue:", err);
    toast.error(t("toasts.queueDeleteFailed"), { description: String(err) });
    return false;
  }
  const members = allDownloads().filter((d) => d.queue_id === id);
  useDownloadStore.getState().moveToQueue(members.map((d) => d.id), DEFAULT_QUEUE_ID);
  useQueueStore.getState().removeQueue(id);
  return true;
}

export async function openDownloadFolder(): Promise<void> {
  if (desktopOnly()) return;
  const path = useSettingsStore.getState().settings.default_download_path;
  try {
    await invoke("open_folder", { path });
  } catch (err) {
    toast.error(String(err));
  }
}

export async function quitApp(): Promise<void> {
  if (desktopOnly()) return;
  const { exit } = await import("@tauri-apps/plugin-process");
  await exit(0);
}

/** Paste links from the clipboard into the Add dialog (one link) or Batch Import (several). */
export async function pasteUrlsFromClipboard(quiet = false): Promise<void> {
  try {
    const text = await navigator.clipboard.readText();
    if (openMagnetIn(text)) return;
    const urls = parseUrls(text);
    if (urls.length === 0) {
      if (!quiet) toast.info(t("toasts.noUrlsInClipboard"));
      return;
    }
    setPendingClipboardUrls(urls);
    useUIStore.getState().routeUrlIntake(urls.length);
  } catch (err) {
    console.error("Clipboard read failed:", err);
    if (!quiet) toast.error(t("toasts.clipboardReadFailed"));
  }
}

// ---------------------------------------------------------------------------
// Edit: act on the text field that had focus before the menu opened
// ---------------------------------------------------------------------------

export function isEditable(el: Element | null): el is HTMLElement {
  if (!el) return false;
  if (el instanceof HTMLTextAreaElement) return !el.readOnly && !el.disabled;
  if (el instanceof HTMLInputElement) {
    const textual = ["text", "search", "url", "email", "password", "number", "tel", ""].includes(el.type);
    return textual && !el.readOnly && !el.disabled;
  }
  return (el as HTMLElement).isContentEditable;
}

export function editCommand(command: "undo" | "redo" | "cut" | "copy"): void {
  // execCommand is deprecated but is still the only way to reach the field's own undo stack.
  document.execCommand(command);
}

export async function editPaste(target: Element | null): Promise<void> {
  if (!isEditable(target)) return pasteUrlsFromClipboard();
  try {
    const text = await navigator.clipboard.readText();
    target.focus();
    document.execCommand("insertText", false, text);
  } catch (err) {
    console.error("Clipboard read failed:", err);
    toast.error(t("toasts.clipboardReadFailed"));
  }
}

/** Select the downloads shown in the current queue, category and filters. */
export function selectAllVisible(): void {
  const store = useDownloadStore.getState();
  const queueId = useQueueStore.getState().selectedQueueId;
  const categoryId = useCategoryStore.getState().selectedCategoryId;
  const ids = selectFilteredDownloads(store)
    .filter((d) => (queueId === null || d.queue_id === queueId) && (categoryId === null || d.category_id === categoryId))
    .map((d) => d.id);
  store.selectAll(ids);
}

export function editSelectAll(target: Element | null): void {
  if (isEditable(target)) {
    target.focus();
    if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) target.select();
    else document.execCommand("selectAll");
  } else {
    selectAllVisible();
  }
}

// ---------------------------------------------------------------------------
// View and window
// ---------------------------------------------------------------------------

const ZOOM_MIN = 0.5;
const ZOOM_MAX = 2;
const ZOOM_STEP = 0.1;

export function zoomIn() {
  const { zoom, setZoom } = useViewPreferences.getState();
  setZoom(Math.min(ZOOM_MAX, Math.round((zoom + ZOOM_STEP) * 10) / 10));
}

export function zoomOut() {
  const { zoom, setZoom } = useViewPreferences.getState();
  setZoom(Math.max(ZOOM_MIN, Math.round((zoom - ZOOM_STEP) * 10) / 10));
}

export function resetZoom() {
  useViewPreferences.getState().setZoom(1);
}

/** Keeps the window's zoom in step with the saved preference. */
export function useApplyZoom() {
  const zoom = useViewPreferences((s) => s.zoom);
  useEffect(() => {
    if (!isTauri()) return;
    void import("@tauri-apps/api/webview")
      .then(({ getCurrentWebview }) => getCurrentWebview().setZoom(zoom))
      .catch((err) => console.error("Failed to set zoom:", err));
  }, [zoom]);
}

async function currentWindow() {
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  return getCurrentWindow();
}

export async function toggleFullscreen(): Promise<void> {
  if (!isTauri()) {
    if (document.fullscreenElement) await document.exitFullscreen();
    else await document.documentElement.requestFullscreen();
    return;
  }
  const win = await currentWindow();
  await win.setFullscreen(!(await win.isFullscreen()));
}

export async function minimizeWindow(): Promise<void> {
  if (desktopOnly()) return;
  await (await currentWindow()).minimize();
}

export async function toggleMaximize(): Promise<void> {
  if (desktopOnly()) return;
  await (await currentWindow()).toggleMaximize();
}

export async function hideWindowToTray(): Promise<void> {
  if (desktopOnly()) return;
  await (await currentWindow()).hide();
}

export function reloadApp(): void {
  window.location.reload();
}

// ---------------------------------------------------------------------------
// Queues
// ---------------------------------------------------------------------------

const waiting = (d: Download) => d.status === "paused" || d.status === "queued" || d.status === "pending";

export async function startQueue(queue: Queue): Promise<void> {
  const name = translateQueueName(queue.name);
  try {
    await invoke("start_queue", { id: queue.id });
    toast.success(t("toasts.queueStarted", { name }));
  } catch (error) {
    console.error("Failed to start queue:", error);
    toast.error(t("toasts.queueStartFailed"));
  }
}

export async function pauseQueue(queue: Queue): Promise<void> {
  const name = translateQueueName(queue.name);
  try {
    await invoke("stop_queue", { id: queue.id });
    toast.success(t("toasts.queueStopped", { name }));
  } catch (error) {
    console.error("Failed to pause queue:", error);
    toast.error(t("toasts.queueStopFailed"));
  }
}

/** Queues with downloads that can start, and ones with downloads running. */
export function queueActivity(downloads: Download[], queues: Queue[]) {
  return {
    startable: queues.filter((q) => downloads.some((d) => d.queue_id === q.id && waiting(d))),
    pausable: queues.filter((q) => downloads.some((d) => d.queue_id === q.id && d.status === "downloading")),
  };
}

export async function startAllQueues(): Promise<void> {
  const { startable } = queueActivity(allDownloads(), selectQueuesArray(useQueueStore.getState()));
  for (const q of startable) {
    // eslint-disable-next-line no-await-in-loop
    await startQueue(q);
  }
}

export async function pauseAllQueues(): Promise<void> {
  const { pausable } = queueActivity(allDownloads(), selectQueuesArray(useQueueStore.getState()));
  for (const q of pausable) {
    // eslint-disable-next-line no-await-in-loop
    await pauseQueue(q);
  }
}

// ---------------------------------------------------------------------------
// Help
// ---------------------------------------------------------------------------

export async function checkForUpdatesNow(): Promise<void> {
  const store = useUpdateStore.getState();
  store.setIsChecking(true);
  try {
    const info = await checkForUpdates();
    if (info.error) {
      toast.error(t("appMenu.updateCheckFailed"));
      return;
    }
    store.setUpdateInfo(info);
    if (info.hasUpdate && info.latestVersion) {
      toast.info(t("about.newVersion", { version: info.latestVersion }), {
        action: {
          label: t("update.download"),
          onClick: () => void openExternal(info.releaseUrl || getReleasesPageUrl()),
        },
      });
    } else {
      toast.success(t("about.upToDate"));
    }
  } catch (err) {
    console.warn("Update check failed:", err);
    toast.error(t("appMenu.updateCheckFailed"));
  } finally {
    store.setIsChecking(false);
  }
}
