import { FolderOpen, Pause, Play, RefreshCw, Stop, type AppIcon } from "@/components/ui/icons";
import {
  canFinishRecording,
  finishRecording,
  isRecording,
  wantsToShare,
  openDownloadFolder,
  pauseDownload,
  primaryActionFor,
  resumeDownload,
  retryDownload,
  stopSeeding,
} from "@/lib/download-actions";
import type { Download } from "@/types";

export interface PrimaryAction {
  Icon: AppIcon;
  labelKey: string;
  run: () => void;
}

/** The one action a row or card offers for its state (pause, resume, retry, open, stop sharing). */
export function primaryActionOf(d: Download): PrimaryAction | null {
  if (wantsToShare(d)) return { Icon: Stop, labelKey: "torrent.stopSeeding", run: () => void stopSeeding(d) };
  if (isRecording(d) && canFinishRecording(d)) return { Icon: Stop, labelKey: "live.finish", run: () => void finishRecording(d) };
  switch (primaryActionFor(d)) {
    case "pause":
      return { Icon: Pause, labelKey: "common.pause", run: () => void pauseDownload(d) };
    case "resume":
      return { Icon: Play, labelKey: "common.resume", run: () => void resumeDownload(d) };
    case "retry":
      return { Icon: RefreshCw, labelKey: "common.retry", run: () => void retryDownload(d) };
    case "open":
      return { Icon: FolderOpen, labelKey: "categories.openFolder", run: () => void openDownloadFolder(d) };
    default:
      return null;
  }
}

/** Open the row's own context menu from a button (keeps one menu definition). */
export function openRowMenu(button: HTMLElement) {
  const row = button.closest<HTMLElement>("[data-download-item]");
  if (!row) return;
  const r = button.getBoundingClientRect();
  row.dispatchEvent(
    new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: r.left, clientY: r.bottom, button: 2 })
  );
}
