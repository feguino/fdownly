/**
 * How a download is described on screen, shared by the Detailed table and the
 * List cards so both say the same thing (docs: List and Detailed are two
 * presentations of the same state).
 */
import type { TFunction } from "i18next";
import type { Download } from "@/types";
import { formatBytes, formatDuration, formatSpeed } from "@/lib/utils";
import { isSeeding, isWaitingToShare } from "@/lib/download-actions";

type Live = Download & { speed?: number; eta?: number | null };

/** Whole-file progress in percent, or null when the size is unknown. */
export function progressPct(d: Download): number | null {
  if (d.status === "completed") return 100;
  if (!d.size) return null;
  return Math.min(100, (d.downloaded / d.size) * 100);
}

/** Uploaded over size, for a torrent. */
export function shareRatio(d: Download): number {
  if (!d.torrent || !d.size) return 0;
  return d.torrent.uploaded / d.size;
}

/** Text colour for the status word. */
export function statusTone(d: Download): string {
  if (isSeeding(d)) return "text-success";
  if (isWaitingToShare(d)) return "text-muted-foreground";
  switch (d.status) {
    case "downloading":
      return "text-flow-foreground";
    case "completed":
      return "text-success";
    case "failed":
    case "deleted":
      return "text-destructive";
    default:
      return "text-muted-foreground";
  }
}

/** The status word, with the seed target for a sharing torrent. */
export function statusText(d: Download, t: TFunction, seedRatio: number): string {
  if (isSeeding(d)) return t("workspace.seedingTo", { ratio: seedRatio.toFixed(1) });
  if (isWaitingToShare(d)) return t("workspace.waitingToShare");
  return t(`status.${d.status}`);
}

/** The short second line under a name in the table (never the error: that is the Status cell's tooltip). */
export function nameSubline(d: Download): { key: string; count?: number } | null {
  if (d.torrent) return { key: "workspace.torrentPeers", count: d.torrent.peers };
  if (d.status === "downloading" && d.segments.length > 1) {
    return { key: "workspace.connections", count: d.segments.filter((s) => !s.complete).length };
  }
  return null;
}

/** The one-sentence summary a List card shows under its bar. */
export function detailSentence(d: Live, t: TFunction, seedRatio: number): string {
  const total = d.size ?? 0;
  if (isSeeding(d) && d.torrent) {
    return t("workspace.detailSeeding", {
      size: formatBytes(total),
      shared: formatBytes(d.torrent.uploaded),
      target: formatBytes(total * seedRatio),
    });
  }
  if (isWaitingToShare(d)) return t("workspace.detailWaitingToShare", { size: formatBytes(total) });
  if (d.status === "failed") return d.error ?? t("status.failed");
  if (d.status === "completed") return t("workspace.detailSaved", { size: formatBytes(total), path: d.destination });
  const done = formatBytes(d.downloaded);
  const totalText = d.size ? formatBytes(d.size) : "?";
  if (d.status === "downloading" && d.speed && d.eta) {
    return t("workspace.detailActive", { done, total: totalText, speed: formatSpeed(d.speed), eta: formatDuration(d.eta) });
  }
  return t("workspace.detailProgress", { done, total: totalText });
}
