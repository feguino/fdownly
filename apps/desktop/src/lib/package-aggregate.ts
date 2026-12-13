import type { Download, DownloadStatus } from "@/types";

type Member = Download & { speed?: number; eta?: number | null };

export interface PackageAggregate {
  count: number;
  /** Sum of known expected sizes. */
  totalSize: number;
  /** True when at least one member's size is unknown, so totals/progress are partial. */
  hasUnknownSize: boolean;
  /** Byte-weighted progress over known sizes (0–100), null when nothing is known. */
  progress: number | null;
  speed: number;
  /** Seconds; only when every unfinished member is actively transferring with a known size. */
  eta: number | null;
  status: DownloadStatus;
  counts: Partial<Record<DownloadStatus, number>>;
  /** Single shared queue id, or "mixed", or null when empty. */
  queueId: string | null | "mixed";
}

/** Aggregate package state per design.md §8.3. Never averages per-file percentages. */
export function aggregatePackage(members: Member[]): PackageAggregate {
  const counts: Partial<Record<DownloadStatus, number>> = {};
  let totalSize = 0;
  let doneBytes = 0;
  let hasUnknownSize = false;
  let speed = 0;
  let remainingBytes = 0;
  let etaDefensible = true;
  const queues = new Set<string>();

  for (const d of members) {
    counts[d.status] = (counts[d.status] ?? 0) + 1;
    queues.add(d.queue_id);
    if (d.status === "downloading") speed += d.speed ?? 0;

    if (d.size == null) {
      hasUnknownSize = true;
      if (d.status !== "completed") etaDefensible = false;
      continue;
    }
    totalSize += d.size;
    const done = d.status === "completed" ? d.size : Math.min(d.downloaded, d.size);
    doneBytes += done;
    if (d.status !== "completed") {
      remainingBytes += d.size - done;
      if (d.status !== "downloading") etaDefensible = false;
    }
  }

  const status = aggregateStatus(counts, members.length);
  return {
    count: members.length,
    totalSize,
    hasUnknownSize,
    progress: totalSize > 0 ? Math.min(100, (doneBytes / totalSize) * 100) : status === "completed" ? 100 : null,
    speed,
    eta: etaDefensible && speed > 0 && remainingBytes > 0 ? Math.ceil(remainingBytes / speed) : null,
    status,
    counts,
    queueId: queues.size === 0 ? null : queues.size === 1 ? [...queues][0] : "mixed",
  };
}

function aggregateStatus(counts: Partial<Record<DownloadStatus, number>>, total: number): DownloadStatus {
  const n = (s: DownloadStatus) => counts[s] ?? 0;
  if (total === 0) return "pending";
  if (n("downloading") > 0) return "downloading";
  if (n("completed") === total) return "completed";
  if (n("failed") > 0) return "failed";
  if (n("paused") > 0) return "paused";
  if (n("queued") + n("pending") > 0) return "queued";
  if (n("cancelled") > 0) return "cancelled";
  return "pending";
}
