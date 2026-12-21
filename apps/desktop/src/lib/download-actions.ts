import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import i18n from "i18next";
import { useDownloadStore } from "@/stores/downloads";
import { recycleBinKey } from "@/lib/app-actions";
import { useSettingsStore } from "@/stores/settings";
import { useUIStore } from "@/stores/ui";
import type { Download } from "@/types";

/**
 * Shared download commands (design.md §12, "action registry").
 * View components call these instead of talking to Tauri directly so List and
 * Detailed views behave identically. Behaviour mirrors DownloadItem's handlers.
 */

const isTauri = () =>
  typeof window !== "undefined" &&
  (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

const t = (key: string) => i18n.t(key);
const store = () => useDownloadStore.getState();

/** A finished torrent still uploading (it stays "completed"). */
export function isSeeding(d: Download): boolean {
  return d.status === "completed" && !!d.torrent?.seeding;
}

/** A finished torrent waiting for a free sharing slot. */
export function isWaitingToShare(d: Download): boolean {
  return d.status === "completed" && !d.torrent?.seeding && !!d.torrent?.share_queued;
}

/** Sharing now or waiting to: the Stop action applies to both. */
export function wantsToShare(d: Download): boolean {
  return isSeeding(d) || isWaitingToShare(d);
}

/** Stop uploading a finished torrent (or its wait to); its files stay where they are. */
export async function stopSeeding(d: Download) {
  if (!d.torrent) return;
  store().updateDownload(d.id, { torrent: { ...d.torrent, seeding: false, share_queued: false, peers: 0, upload_speed: 0 } });
  if (!isTauri()) return;
  try {
    await invoke("pause_download", { id: d.id });
    toast.success(t("torrent.seedingStopped"));
  } catch (err) {
    console.error("Failed to stop seeding:", err);
    store().updateDownload(d.id, { torrent: d.torrent });
    toast.error(t("toasts.pauseFailed"));
  }
}

/** A live stream being recorded right now. */
export function isRecording(d: Download): boolean {
  return !!d.live && d.status === "downloading";
}

/** There is a recording that can be made into its file, running or not. */
export function canFinishRecording(d: Download): boolean {
  return !!d.live && d.downloaded > 0 && ["downloading", "queued", "pending", "paused", "failed"].includes(d.status);
}

/** Stop recording and keep what there is. */
export async function finishRecording(d: Download) {
  if (!isTauri()) return;
  try {
    toast.info(t("live.finishing"));
    await invoke("finish_recording", { id: d.id });
  } catch (err) {
    console.error("Failed to finish the recording:", err);
    toast.error(t("live.finishFailed"), { description: String(err) });
  }
}

/** Can the toolbar's Stop act on this download? */
export function isStoppable(d: Download): boolean {
  return d.status === "downloading" || wantsToShare(d);
}

/**
 * Toolbar Stop: pause what is downloading and stop sharing what is seeding,
 * with one summary message instead of one per download.
 */
export async function stopDownloads(list: Download[]) {
  const targets = list.filter(isStoppable);
  if (targets.length === 0) {
    toast.info(t("toasts.nothingToStop"));
    return;
  }
  for (const d of targets) {
    if (wantsToShare(d) && d.torrent) {
      store().updateDownload(d.id, { torrent: { ...d.torrent, seeding: false, share_queued: false, peers: 0, upload_speed: 0 } });
    } else {
      store().updateStatus(d.id, "paused", null);
    }
  }
  if (!isTauri()) return;
  let failed = 0;
  for (const d of targets) {
    try {
      // eslint-disable-next-line no-await-in-loop
      await invoke("pause_download", { id: d.id });
    } catch (err) {
      console.error(`Failed to stop download ${d.id}:`, err);
      failed += 1;
      if (wantsToShare(d)) store().updateDownload(d.id, { torrent: d.torrent });
      else store().updateStatus(d.id, d.status, null);
    }
  }
  const stopped = targets.length - failed;
  if (stopped > 0) toast.success(i18n.t("toasts.downloadsStopped", { count: stopped }));
  if (failed > 0) toast.error(t("toasts.pauseFailed"));
}

export async function pauseDownload(d: Download) {
  store().updateStatus(d.id, "paused", null);
  if (!isTauri()) return;
  try {
    await invoke("pause_download", { id: d.id });
    toast.success(t("toasts.downloadPaused"));
  } catch (err) {
    console.error("Failed to pause download:", err);
    store().updateStatus(d.id, "downloading", null);
    toast.error(t("toasts.pauseFailed"));
  }
}

export async function resumeDownload(d: Download) {
  store().updateStatus(d.id, "downloading", null);
  if (!isTauri()) return;
  try {
    await invoke("resume_download", { id: d.id });
    toast.success(t("toasts.downloadResumed"));
  } catch (err) {
    console.error("Failed to resume download:", err);
    store().updateStatus(d.id, "paused", null);
    toast.error(t("toasts.resumeFailed"));
  }
}

export async function cancelDownload(d: Download) {
  if (isTauri()) {
    try {
      await invoke("cancel_download", { id: d.id });
      toast.success(t("toasts.downloadCancelled"));
    } catch (err) {
      console.error("Failed to cancel download:", err);
      toast.error(t("toasts.cancelFailed"));
    }
  }
  store().updateStatus(d.id, "cancelled", null);
}

export async function retryDownload(d: Download) {
  if (!isTauri()) {
    store().updateStatus(d.id, "pending", null);
    toast.info(t("toasts.queuedForRetry"));
    return;
  }
  try {
    await invoke("retry_download", { id: d.id });
    toast.success(t("toasts.downloadRestarted"));
  } catch (err) {
    console.error("Failed to retry download:", err);
    toast.error(t("toasts.restartFailed"));
  }
}

export async function copyDownloadUrl(d: Download) {
  try {
    await navigator.clipboard.writeText(d.url);
    toast.success(t("toasts.urlCopied"));
  } catch {
    toast.error(t("toasts.copyUrlFailed"));
  }
}

export async function openDownloadFolder(d: Download) {
  if (!isTauri()) {
    toast.info(t("toasts.openFolderDesktopOnly"));
    return;
  }
  try {
    await invoke("open_folder", { path: d.destination });
  } catch (err) {
    console.error("Failed to open folder:", err);
    toast.error(t("toasts.openFolderFailed"));
  }
}

/** Full path of a download's file, using the separator its folder uses. */
export function filePathOf(d: Pick<Download, "destination" | "filename">): string {
  const sep = d.destination.includes("\\") && !d.destination.includes("/") ? "\\" : "/";
  return d.destination.replace(/[\\/]+$/, "") + sep + d.filename;
}

/** Map a file-action error code from the backend (file_actions.rs) to a toast. */
function reportFileError(err: unknown, d: Download, fallbackKey: string) {
  const code = String(err);
  if (code === "not_found") {
    toast.error(t("fileActions.missing"), {
      description: d.filename,
      action: { label: t("fileActions.openFolder"), onClick: () => void openDownloadFolder(d) },
    });
    return;
  }
  console.error("File action failed:", err);
  toast.error(t(fallbackKey));
}

/** Open the finished file with its default app (B1). Executables ask first. */
export async function openDownloadedFile(d: Download, allowExecutable = false): Promise<void> {
  if (!isTauri() || d.status !== "completed") {
    toast.info(t("toasts.fileNotAvailable"));
    return;
  }
  try {
    await invoke("open_file", { path: filePathOf(d), allow_executable: allowExecutable });
  } catch (err) {
    if (String(err) === "executable") {
      useUIStore.getState().openConfirmDialog({
        title: i18n.t("fileActions.confirmExecutable.title", { name: d.filename }),
        description: t("fileActions.confirmExecutable.description"),
        confirmLabel: t("fileActions.confirmExecutable.confirm"),
        cancelLabel: t("common.cancel"),
        variant: "destructive",
        onConfirm: () => openDownloadedFile(d, true),
      });
      return;
    }
    reportFileError(err, d, "toasts.openFileFailed");
  }
}

/** Select the file in Explorer / Finder / the file manager. */
export async function showDownloadInFolder(d: Download) {
  if (!isTauri() || d.status !== "completed") {
    toast.info(t("toasts.fileNotAvailable"));
    return;
  }
  try {
    await invoke("show_in_folder", { path: filePathOf(d) });
  } catch (err) {
    reportFileError(err, d, "toasts.openFolderFailed");
  }
}

export async function copyFilePath(d: Download) {
  try {
    await navigator.clipboard.writeText(filePathOf(d));
    toast.success(t("fileActions.pathCopied"));
  } catch {
    toast.error(t("fileActions.copyPathFailed"));
  }
}

export async function removeDownload(d: Download, deleteFile: boolean) {
  return removeDownloads([d], deleteFile);
}

/** Keep the real rows (including segments, validators and package links) until
 * Undo expires. If the process exits during the grace period, keep the rows. */
export async function removeDownloads(list: Download[], deleteFiles: boolean) {
  const pending: Download[] = [];
  let deleted = 0;
  const results = await Promise.all(list.map(async (d) => {
    try {
      if (deleteFiles && d.status === "completed") {
        if (isTauri()) await invoke("delete_download", { id: d.id, delete_file: true });
        return { d, type: "deleted" as const };
      } else {
        const running = d.status === "downloading" || d.status === "queued" || wantsToShare(d);
        if (running && isTauri()) await invoke("pause_download", { id: d.id });
        const download: Download = running && d.status !== "completed"
          ? { ...d, status: "paused" }
          : store().downloads.get(d.id) ?? d;
        return { d, type: "pending" as const, download };
      }
    } catch (error) {
      return { d, type: "failed" as const, error };
    }
  }));
  for (const result of results) {
    if (result.type === "deleted") {
      deleted++;
      store().removeDownload(result.d.id);
    } else if (result.type === "pending") {
      pending.push(result.download);
      store().removeDownload(result.d.id);
    } else {
      toast.error(t("toasts.removeFailed"), { description: String(result.error) });
    }
  }
  if (deleted) {
    const permanently = useSettingsStore.getState().settings.delete_permanently;
    toast.success(permanently
      ? i18n.t("toasts.bulkRemovedWithFiles", { n: deleted, files: deleted })
      : i18n.t("toasts.bulkRemovedRecycled", { n: deleted, bin: t(recycleBinKey) }));
  }
  if (!pending.length) return;

  let settled = false;
  const commit = async () => {
    if (settled) return;
    settled = true;
    toast.dismiss(notification);
    if (!isTauri()) return;
    await Promise.all(pending.map(async (d) => {
      try {
        await invoke("delete_download", { id: d.id, delete_file: false });
      } catch {
        store().addDownload(d);
        toast.error(t("toasts.removeFailed"));
      }
    }));
  };
  const timer = setTimeout(commit, 10000);
  const notification = toast(pending.length === 1 ? t("toasts.downloadRemoved")
    : i18n.t("toasts.bulkRemoved", { n: pending.length }), {
    duration: 10000,
    action: {
      label: "Undo",
      onClick: () => {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        for (const d of pending) store().addDownload(d);
      },
    },
  });
}

/** Move downloads to a queue: update the UI immediately, persist, and revert on failure. */
export async function moveDownloadsToQueue(ids: string[], queueId: string) {
  const previous = ids.map((id) => [id, store().downloads.get(id)?.queue_id] as const);
  store().moveToQueue(ids, queueId);
  if (!isTauri()) return true;
  try {
    await invoke("move_downloads", { download_ids: ids, queue_id: queueId });
    return true;
  } catch (err) {
    console.error("Failed to move downloads:", err);
    for (const [id, q] of previous) if (q) store().moveToQueue([id], q);
    toast.error(t("toasts.moveToQueueFailed"));
    return false;
  }
}

/** Status-appropriate primary command, shared by row double-click and menus. */
export function primaryActionFor(d: Download): "pause" | "resume" | "retry" | "open" | null {
  switch (d.status) {
    case "downloading":
      return "pause";
    case "paused":
    case "queued":
    case "pending":
      return "resume";
    case "failed":
    case "cancelled":
      return "retry";
    case "completed":
      return "open";
    default:
      return null;
  }
}

export function canRenew(d: Download) {
  return d.status === "failed" && !d.torrent && /^https:\/\/[^?]+\?/.test(d.url)
    && !/\.(m3u8|mpd)\?/i.test(d.url);
}

export async function renewLink(d: Download) {
  const notice = toast.loading("Looking for a fresh link on the open browser page…");
  try {
    await invoke("renew_download_link", { id: d.id });
    toast.success("Link renewed", { id: notice });
  } catch (error) {
    toast.error(String(error), { id: notice });
  }
}
