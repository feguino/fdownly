// Tauri event listener setup

import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { toast } from "sonner";
import i18n from "@/i18n";
import { useDownloadStore } from "@/stores/downloads";
import { useQueueStore, translateQueueName } from "@/stores/queues";
import { useUIStore } from "@/stores/ui";
import { useCredentialsStore } from "@/stores/credentials";
import { forgetSpeedHistory, pauseSpeedHistory, recordSpeed } from "@/lib/speed-history";
import { useMirrorStore } from "@/stores/mirrors";
import { useExtractionStore } from "@/stores/extraction";
import { useViewPreferences } from "@/stores/view-preferences";
import { useLinkCollector } from "@/stores/link-collector";
import { collectUrls } from "@/lib/link-collector";
import { syncClipboardWatch } from "@/components/collector/LinkCollectorView";
import { CoreEvent, type Download } from "@/types";
import { detectCategoryFromFilename } from "@/lib/download-path";
import { usePowerActionStore } from "@/stores/power-action";
import { isMac } from "@/lib/app-actions";
import {
  notifyDownloadComplete,
  notifyExtraction,
  notifyDownloadFailed,
  notifyQueueComplete,
  notifyQueueStarted,
} from "./notifications";

// Check if we're running in Tauri context
const isTauri = () => typeof window !== 'undefined' && window.__TAURI_INTERNALS__ !== undefined;

// Update app dock/taskbar badge with active download count
async function updateAppBadge() {
  if (!isTauri()) return;
  
  try {
    const downloads = useDownloadStore.getState().downloads;
    const activeCount = Array.from(downloads.values()).filter(
      d => d.status === 'downloading'
    ).length;
    
    const window = getCurrentWindow();
    if (activeCount > 0) {
      await window.setBadgeCount(activeCount);
    } else {
      await window.setBadgeCount(undefined);
    }
  } catch (e) {
    // Badge API might not be available on all platforms
    console.debug('Badge update failed:', e);
  }
}

// Store for drag-drop URLs to pass to dialog
let pendingDropUrls: string[] = [];
// Store for clipboard URLs to pass to dialog
let pendingClipboardUrls: string[] = [];
/** What the browser sends with a link. Only for the site of `url`. */
export interface BrowserSession {
  url: string;
  cookies?: string;
  referrer?: string;
  /** The file name the browser knew (Content-Disposition, the link's download attribute). */
  filename?: string;
}
// Store for the session passed from browser extension
let pendingSession: BrowserSession | undefined = undefined;
// Store for media metadata from browser extension (HLS/DASH streaming)
let pendingMediaMeta: {
  protocol: string;
  master_url: string;
  page_title?: string;
  variant_index?: number;
  referrer?: string;
} | undefined = undefined;

export function getPendingDropUrls(): string[] {
  const urls = [...pendingDropUrls];
  pendingDropUrls = [];
  return urls;
}

export function setPendingDropUrls(urls: string[]) {
  pendingDropUrls = urls;
}

export function getPendingClipboardUrls(): string[] {
  const urls = [...pendingClipboardUrls];
  pendingClipboardUrls = [];
  return urls;
}

export function setPendingClipboardUrls(urls: string[]) {
  pendingClipboardUrls = urls;
}

export function getPendingSession(): BrowserSession | undefined {
  const session = pendingSession;
  pendingSession = undefined;
  return session;
}

export function setPendingSession(session: BrowserSession | undefined) {
  pendingSession = session;
}

/** The session if it belongs to `url`: the link can be edited in the dialog. */
/**
 * Give a download without a category the one its file extension belongs to.
 * Every way of adding a download ends here, so links whose name was not
 * known when they were added (extension, batch, collector) are filed too.
 */
function autoCategorize(id: string) {
  const download: Download | undefined = useDownloadStore.getState().downloads.get(id);
  if (!download || download.category_id) return;
  const category = detectCategoryFromFilename(download.filename);
  if (!category) return;
  useDownloadStore.getState().updateDownload(id, { category_id: category.id });
  invoke("update_download", { id, updates: { category_id: category.id } }).catch((err) => {
    console.error("Failed to set download category:", err);
    useDownloadStore.getState().updateDownload(id, { category_id: null });
  });
}

export function sessionFor(session: BrowserSession | undefined, url: string): BrowserSession | undefined {
  try {
    return session && new URL(session.url).origin === new URL(url.trim()).origin ? session : undefined;
  } catch {
    return undefined;
  }
}

export function getPendingMediaMeta() {
  const meta = pendingMediaMeta;
  pendingMediaMeta = undefined;
  return meta;
}

export function setPendingMediaMeta(meta: typeof pendingMediaMeta) {
  pendingMediaMeta = meta;
}

export function setupEventListeners(): () => void {
  // Track cleanup state - if true, any newly resolved listeners should immediately unsubscribe
  let isCleanedUp = false;
  const unlisten: Array<() => void> = [];

  // Helper to register a listener that respects cleanup state
  const registerListener = (promise: Promise<() => void>) => {
    promise.then((fn) => {
      if (isCleanedUp) {
        // Already cleaned up - immediately unsubscribe
        fn();
      } else {
        unlisten.push(fn);
      }
    }).catch(console.error);
  };

  // Don't set up listeners if not in Tauri context
  if (!isTauri()) {
    console.warn("Not running in Tauri context, skipping event listeners");
    return () => {};
  }

  // Listen for download progress
  registerListener(listen<CoreEvent>("download-progress", (event) => {
    if (isCleanedUp) return;
    const data = event.payload;
    if (data.type === "DownloadProgress") {
      useDownloadStore.getState().updateProgress(
        data.payload.id,
        data.payload.downloaded,
        data.payload.total ?? null,
        data.payload.speed,
        data.payload.eta
      );
      const download = useDownloadStore.getState().downloads.get(data.payload.id);
      // Progress also comes from torrents that only share.
      if (download?.status === "downloading") {
        recordSpeed(download.id, data.payload.downloaded, download.torrent ? data.payload.speed : undefined);
      }
    }
  }));

  // Listen for core errors
  registerListener(listen<CoreEvent>("core-error", (event) => {
    if (isCleanedUp) return;
    const data = event.payload;
    if (data.type === "Error") {
      useUIStore.getState().addConsoleLog({
        level: "error",
        message: data.payload.context
          ? `${data.payload.message} (${data.payload.context})`
          : data.payload.message,
        data: data.payload.context ? { context: data.payload.context } : undefined,
      });
    }
  }));

  // Listen for backend logs (Rust tracing)
  registerListener(listen<{
    level: "info" | "warn" | "error" | "debug";
    message: string;
    target?: string;
    module?: string | null;
    file?: string | null;
    line?: number | null;
    fields?: Record<string, unknown>;
  }>("backend-log", (event) => {
    if (isCleanedUp) return;
    const p = event.payload;
    useUIStore.getState().addConsoleLog({
      level: p.level,
      message: p.target ? `[${p.target}] ${p.message}` : p.message,
      data: {
        module: p.module,
        file: p.file,
        line: p.line,
        fields: p.fields,
      },
    });
  }));

  // Listen for segment progress
  registerListener(listen<CoreEvent>("segment-progress", (event) => {
    if (isCleanedUp) return;
    const data = event.payload;
    if (data.type === "SegmentProgress") {
      useDownloadStore.getState().updateSegmentProgress(
        data.payload.downloadId,
        data.payload.segmentIndex,
        data.payload.downloaded
      );
    }
  }));

  // Listen for status changes
  registerListener(listen<CoreEvent>("download-status", (event) => {
    if (isCleanedUp) return;
    const data = event.payload;
    if (data.type === "DownloadStatusChanged") {
      const before = useDownloadStore.getState().downloads.get(data.payload.id);
      useDownloadStore.getState().updateStatus(
        data.payload.id,
        data.payload.status,
        data.payload.error
      );
      if (data.payload.status === "completed") forgetSpeedHistory(data.payload.id);
      else if (data.payload.status !== "downloading") pauseSpeedHistory(data.payload.id);

      // Update app badge when download status changes
      updateAppBadge();
      
      // Show toast notification for completed/failed downloads
      if (data.payload.status === "completed") {
        const download = useDownloadStore.getState().downloads.get(data.payload.id);
        const filename = download?.filename || i18n.t('toasts.unknownFile');
        toast.success(i18n.t('toasts.downloadCompletedNamed', { filename }));
        // Also send OS notification if app not focused
        if (document.hidden && download) {
          notifyDownloadComplete(filename, download.destination);
        }
        
        // Check if all downloads in this queue are complete
        if (download) {
          checkQueueCompletion(download.queue_id);
        }
      } else if (data.payload.status === "failed" && data.payload.error) {
        const download = useDownloadStore.getState().downloads.get(data.payload.id);
        const filename = download?.filename || i18n.t('toasts.unknownFile');
        toast.error(i18n.t('toasts.downloadFailedNamed', { filename }), {
          description: data.payload.error,
        });
        // Also send OS notification if app not focused
        if (document.hidden) {
          notifyDownloadFailed(filename, data.payload.error);
        }
      }
      // A failed download can be the last one of its queue, too.
      if (data.payload.status === "failed" && before && before.status !== "failed") {
        checkQueueCompletion(before.queue_id);
      }
    }
  }));

  // Listen for new downloads
  registerListener(listen<CoreEvent>("download-added", (event) => {
    if (isCleanedUp) return;
    const data = event.payload;
    if (data.type === "DownloadAdded") {
      useDownloadStore.getState().addDownload(data.payload.download);
      autoCategorize(data.payload.download.id);
    }
  }));

  // Listen for updated downloads
  registerListener(listen<CoreEvent>("download-updated", (event) => {
    if (isCleanedUp) return;
    const data = event.payload;
    if (data.type === "DownloadUpdated") {
      // Running tasks emit their own in-memory copy, whose queue and category can be stale
      // after a move. Those changes only originate from the UI, so keep the store's values.
      const { queue_id: _staleQueue, category_id: _staleCategory, ...updates } = data.payload.download;
      const before = useDownloadStore.getState().downloads.get(updates.id)?.filename;
      useDownloadStore.getState().updateDownload(updates.id, updates);
      // The real name often arrives only once the server answers (e.g. "videoplayback" → "clip.mp4").
      if (before !== undefined && before !== updates.filename) autoCategorize(updates.id);
    }
  }));

  // Listen for removed downloads
  registerListener(listen<CoreEvent>("download-removed", (event) => {
    if (isCleanedUp) return;
    const data = event.payload;
    if (data.type === "DownloadRemoved") {
      useDownloadStore.getState().removeDownload(data.payload.id);
      forgetSpeedHistory(data.payload.id);
    }
  }));

  // Listen for queue started events (scheduled starts)
  registerListener(listen<CoreEvent>("queue-started", (event) => {
    if (isCleanedUp) return;
    const data = event.payload;
    if (data.type === "QueueStarted") {
      const queues = useQueueStore.getState().queues;
      const queue = queues.get(data.payload.id);
      if (queue) {
        toast.info(i18n.t('toasts.queueStarted', { name: translateQueueName(queue.name) }));
        // Send OS notification
        notifyQueueStarted(translateQueueName(queue.name));
      }
    }
  }));

  // Listen for queue completed events
  registerListener(listen<CoreEvent>("queue-completed", (event) => {
    if (isCleanedUp) return;
    const data = event.payload;
    if (data.type === "QueueCompleted") {
      const queues = useQueueStore.getState().queues;
      const queue = queues.get(data.payload.id);
      if (queue) {
        toast.success(i18n.t('toasts.queueStopped', { name: translateQueueName(queue.name) }));
        // Send OS notification if app not focused
        if (document.hidden) {
          notifyQueueComplete(translateQueueName(queue.name));
        }
      }
    }
  }));

  // Listen for credential required events (401/403 from server)
  registerListener(listen<CoreEvent>("credential-required", (event) => {
    if (isCleanedUp) return;
    const data = event.payload;
    if (data.type === "CredentialRequired") {
      toast.info(i18n.t('toasts.authRequiredFor', { domain: data.payload.domain }), {
        description: i18n.t('toasts.authRequiredDesc'),
      });
      // Set the pending request to open the credential prompt dialog
      useCredentialsStore.getState().setPendingRequest(data.payload);
    }
  }));

  // Mirrors (issue #23): list changes and live per-source activity
  registerListener(listen<CoreEvent>("mirrors-changed", (event) => {
    if (isCleanedUp) return;
    const data = event.payload;
    if (data.type === "MirrorsChanged") useMirrorStore.getState().setSet(data.payload.downloadId, data.payload.set);
  }));
  registerListener(listen<CoreEvent>("mirror-activity", (event) => {
    if (isCleanedUp) return;
    const data = event.payload;
    if (data.type === "MirrorActivity") useMirrorStore.getState().setActivity(data.payload.downloadId, data.payload.sources);
  }));

  // Archive extraction tasks (design.md §11): status and progress
  registerListener(listen<CoreEvent>("extraction-updated", (event) => {
    if (isCleanedUp) return;
    const data = event.payload;
    if (data.type !== "ExtractionUpdated") return;
    const task = data.payload.task;
    const store = useExtractionStore.getState();
    const previous = store.tasks.get(task.id)?.status;
    store.upsertTask(task);
    if (previous === task.status) return;
    if (task.status === "extracted" || task.status === "failed" || task.status === "needs_password" || task.status === "needs_decision") {
      void notifyExtraction(task.status, task.name);
    }
    if (task.status === "extracted") {
      toast.success(i18n.t("extraction.toasts.extracted", { name: task.name }));
    } else if (task.status === "failed") {
      toast.error(i18n.t("extraction.toasts.failed", { name: task.name }), { description: task.error ?? undefined });
    } else if (task.status === "needs_password") {
      // ArchivePasswordDialog asks for it instead when that preference is on.
      if (!useViewPreferences.getState().askArchivePassword) {
        toast.info(i18n.t("extraction.toasts.needsPassword", { name: task.name }));
      }
      // A wrong password may have been dropped
      void store.refreshSets();
      void useCredentialsStore.getState().loadRememberedArchives();
    }
  }));

  registerListener(listen<CoreEvent>("extraction-removed", (event) => {
    if (isCleanedUp) return;
    const data = event.payload;
    if (data.type === "ExtractionRemoved") useExtractionStore.getState().removeTask(data.payload.id);
  }));

  // Note: there is intentionally no `tauri://drop` listener. The window is
  // configured with `dragDropEnabled: false`, so the webview handles drops via
  // native HTML5 DnD (see DropZoneOverlay + lib/url-intake). A Tauri file-drop
  // listener here would never fire and only invite confusion.

  // Listen for show-new-download-dialog event (from deep links / extension)
  // Payload can be a plain URL string (legacy) or structured object with url, referrer, filename, cookies
  // For HLS/DASH media, also includes media_protocol, media_master_url, etc.
  registerListener(listen<string | { url: string; referrer?: string; filename?: string; cookies?: string; media_protocol?: string; media_master_url?: string; media_page_title?: string; variant_index?: number } | null>(
    "show-new-download-dialog",
    (event) => {
      if (isCleanedUp) return;
      const payload = event.payload;
      
      // Parse payload - can be string (URL) or structured object
      if (payload) {
        if (typeof payload === 'string') {
          // Legacy: plain URL string
          setPendingClipboardUrls([payload]);
          setPendingSession(undefined);
          setPendingMediaMeta(undefined);
        } else if (typeof payload === 'object' && payload.url) {
          // Structured payload from browser extension
          setPendingClipboardUrls([payload.url]);
          setPendingSession({
            url: payload.url,
            cookies: payload.cookies ?? undefined,
            referrer: payload.referrer ?? undefined,
            filename: payload.filename ?? undefined,
          });
          // Store media metadata if this is an HLS/DASH stream
          if (payload.media_protocol && payload.media_protocol !== 'direct') {
            setPendingMediaMeta({
              protocol: payload.media_protocol,
              master_url: payload.media_master_url || payload.url,
              page_title: payload.media_page_title,
              variant_index: payload.variant_index,
              referrer: payload.referrer,
            });
          } else {
            setPendingMediaMeta(undefined);
          }
        }
      }
      
      // Open (or re-fill, if already open) the new download dialog.
      useUIStore.getState().routeUrlIntake(1);
    }
  ));

  // "Whole playlist" in the browser extension's video menu.
  registerListener(listen<string>("open-video", (event) => {
    if (isCleanedUp) return;
    useUIStore.getState().openVideo({ page: event.payload, playlist: true, whole: true });
  }));

  // Clipboard watching (DL-011): file links copied anywhere go to the Link Collector.
  void syncClipboardWatch(useLinkCollector.getState().watchClipboard);
  registerListener(listen<string[]>("clipboard-links", (event) => {
    if (isCleanedUp) return;
    if (!useLinkCollector.getState().watchClipboard) return;
    collectUrls(event.payload ?? [], "clipboard", { quiet: true });
  }));

  // Listen for show-batch-download-dialog event (from extension bulk download)
  registerListener(listen<string[]>(
    "show-batch-download-dialog",
    (event) => {
      if (isCleanedUp) return;
      const urls = event.payload;
      
      if (urls && urls.length > 0) {
        setPendingDropUrls(urls);
        useUIStore.getState().routeUrlIntake(urls.length);
      }
    }
  ));

  // Cleanup function - marks as cleaned up and unsubscribes all already-resolved listeners
  return () => {
    isCleanedUp = true;
    unlisten.forEach((fn) => fn());
  };
}

/**
 * Check if all downloads in a queue are complete and execute post-action if so
 */
async function checkQueueCompletion(queueId: string) {
  const downloadStore = useDownloadStore.getState();
  const queueStore = useQueueStore.getState();
  const downloads = Array.from(downloadStore.downloads.values());
  const queueDownloads = downloads.filter((d) => d.queue_id === queueId);
  
  // Check if there are any non-completed, non-failed downloads
  const pendingDownloads = queueDownloads.filter(
    (d) => d.status !== 'completed' && d.status !== 'failed'
  );
  
  if (pendingDownloads.length > 0 || queueDownloads.length === 0) {
    return; // Still have pending downloads or no downloads in queue
  }
  
  // All downloads complete/failed - check for post-action
  const queue = queueStore.queues.get(queueId);
  if (!queue) return;
  
  const postAction = queue.post_action;
  if (!postAction || postAction === 'none') return;
  const queueName = translateQueueName(queue.name);

  // Power actions get the same 60-second countdown as Settings ▸ General ▸ Sleep ▸
  // When all downloads finish (AfterDownloadsDialog), which also notifies.
  // Like there, not when everything failed: the connection may be down.
  if (postAction === 'shutdown' || postAction === 'sleep' || postAction === 'hibernate') {
    if (!queueDownloads.some((d) => d.status === 'completed')) return;
    // macOS has no hibernate command; it sleeps instead, as before.
    const action = isMac && postAction === 'hibernate' ? 'sleep' : postAction;
    usePowerActionStore.getState().request({ action, queueName });
    return;
  }

  // Notify about queue completion
  notifyQueueComplete(queueName);

  // Notify, or run the queue's command
  try {
    if (typeof postAction === 'object' && 'run_command' in postAction) {
      await invoke('execute_post_action', { 
        action: 'run_command', 
        command: postAction.run_command 
      });
      toast.info(i18n.t('toasts.executedCommand', { name: queueName }));
    }
  } catch (err) {
    console.error('Failed to execute post-action:', err);
    toast.error(i18n.t('toasts.executeActionFailed', { action: i18n.t('queueDialog.postAction.runCommand'), error: String(err) }));
  }
}
