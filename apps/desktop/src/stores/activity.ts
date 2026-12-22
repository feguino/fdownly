import { create } from "zustand";
import { persist } from "zustand/middleware";
import i18n from "@/i18n";
import { useDownloadStore } from "@/stores/downloads";
import { useExtractionStore } from "@/stores/extraction";
import { useQueueStore } from "@/stores/queues";
import { announce } from "@/lib/announce";
import { redact } from "@/lib/redact";
import type { DownloadStatus, ExtractionStatus } from "@/types";

/**
 * User-readable activity history (design.md §10.4). Recorded by diffing store
 * state, so backend events and local actions are captured the same way.
 * Bounded by count and age; details are redacted before they are stored.
 */

export type ActivityKind =
  | "added"
  | "queued"
  | "started"
  | "paused"
  | "resumed"
  | "retrying"
  | "completed"
  | "failed"
  | "cancelled"
  | "removed"
  | "moved"
  | "extraction_queued"
  | "extraction_started"
  | "extraction_completed"
  | "extraction_failed"
  | "extraction_needs_password"
  | "extraction_needs_decision"
  | "extraction_cancelled";

export type Severity = "info" | "success" | "warning" | "error";

export interface ActivityEntry {
  id: number;
  at: string;
  kind: ActivityKind;
  severity: Severity;
  /** Download filename or archive name at the time of the event. */
  name: string;
  downloadId: string | null;
  archiveKey: string | null;
  /** Redacted extra detail (error message, queue name). */
  detail: string | null;
}

export const ACTIVITY_MAX_ENTRIES = 2000;
export const ACTIVITY_RETENTION_DAYS = 14;
/** Downloads/tasks created longer ago than this are treated as loaded, not added. */
const FRESH_MS = 60_000;

const SEVERITY: Record<ActivityKind, Severity> = {
  added: "info",
  queued: "info",
  started: "info",
  paused: "info",
  resumed: "info",
  retrying: "warning",
  completed: "success",
  failed: "error",
  cancelled: "warning",
  removed: "info",
  moved: "info",
  extraction_queued: "info",
  extraction_started: "info",
  extraction_completed: "success",
  extraction_failed: "error",
  extraction_needs_password: "warning",
  extraction_needs_decision: "warning",
  extraction_cancelled: "warning",
};

const ANNOUNCED = new Set<ActivityKind>([
  "completed",
  "failed",
  "extraction_completed",
  "extraction_failed",
  "extraction_needs_password",
  "extraction_needs_decision",
]);

interface ActivityState {
  entries: ActivityEntry[];
  nextId: number;
  record: (e: Omit<ActivityEntry, "id" | "at" | "severity"> & { at?: string }) => void;
  clear: () => void;
}

function prune(entries: ActivityEntry[]): ActivityEntry[] {
  const cutoff = Date.now() - ACTIVITY_RETENTION_DAYS * 86_400_000;
  const fresh = entries.filter((e) => Date.parse(e.at) >= cutoff);
  return fresh.length > ACTIVITY_MAX_ENTRIES ? fresh.slice(fresh.length - ACTIVITY_MAX_ENTRIES) : fresh;
}

export const useActivityStore = create<ActivityState>()(
  persist(
    (set, get) => ({
      entries: [],
      nextId: 1,
      record: (e) => {
        const entry: ActivityEntry = {
          ...e,
          id: get().nextId,
          at: e.at ?? new Date().toISOString(),
          severity: SEVERITY[e.kind],
          detail: e.detail ? redact(e.detail) : null,
        };
        set({ entries: prune([...get().entries, entry]), nextId: entry.id + 1 });
        if (ANNOUNCED.has(entry.kind)) announce(describeActivity(entry));
      },
      clear: () => set({ entries: [] }),
    }),
    {
      name: "dlman-activity",
      version: 1,
      partialize: (s) => ({ entries: s.entries, nextId: s.nextId }),
      onRehydrateStorage: () => (state) => {
        if (state) state.entries = prune(state.entries);
      },
    }
  )
);

export function describeActivity(e: ActivityEntry): string {
  return i18n.t(`activity.kinds.${e.kind}`, { name: e.name });
}

/** Plain-text export for "Copy diagnostic details"; everything is already redacted. */
export function formatActivity(entries: ActivityEntry[]): string {
  return entries
    .map((e) => `${e.at}\t${e.severity.toUpperCase()}\t${describeActivity(e)}${e.detail ? ` — ${e.detail}` : ""}`)
    .join("\n");
}

function downloadTransition(from: DownloadStatus, to: DownloadStatus): ActivityKind | null {
  switch (to) {
    case "downloading":
      return from === "paused" ? "resumed" : from === "failed" || from === "cancelled" ? "retrying" : "started";
    case "paused":
      return "paused";
    case "queued":
    case "pending":
      return from === "failed" || from === "cancelled" ? "retrying" : from === "queued" || from === "pending" ? null : "queued";
    case "completed":
      return "completed";
    case "failed":
      return "failed";
    case "cancelled":
      return "cancelled";
    case "deleted":
      return "removed";
  }
}

const EXTRACTION_KIND: Record<ExtractionStatus, ActivityKind> = {
  queued: "extraction_queued",
  extracting: "extraction_started",
  extracted: "extraction_completed",
  failed: "extraction_failed",
  needs_password: "extraction_needs_password",
  needs_decision: "extraction_needs_decision",
  cancelled: "extraction_cancelled",
};

const isFresh = (iso: string) => Date.now() - Date.parse(iso) < FRESH_MS;

/** Start recording; returns an unsubscribe function. */
export function startActivityRecorder(): () => void {
  const record = useActivityStore.getState().record;

  const offDownloads = useDownloadStore.subscribe((state, prev) => {
    if (state.downloads === prev.downloads) return;
    for (const [id, d] of state.downloads) {
      const p = prev.downloads.get(id);
      if (!p) {
        if (isFresh(d.created_at)) record({ kind: "added", name: d.filename, downloadId: id, archiveKey: null, detail: null });
        continue;
      }
      if (p.status !== d.status) {
        const kind = downloadTransition(p.status, d.status);
        if (kind) {
          record({
            kind,
            name: d.filename,
            downloadId: id,
            archiveKey: null,
            detail: kind === "failed" ? d.error : null,
          });
        }
      }
      if (p.queue_id !== d.queue_id) {
        const queue = useQueueStore.getState().queues.get(d.queue_id);
        record({ kind: "moved", name: d.filename, downloadId: id, archiveKey: null, detail: queue?.name ?? null });
      }
    }
    for (const [id, p] of prev.downloads) {
      if (!state.downloads.has(id)) record({ kind: "removed", name: p.filename, downloadId: id, archiveKey: null, detail: null });
    }
  });

  const offExtraction = useExtractionStore.subscribe((state, prev) => {
    if (state.tasks === prev.tasks) return;
    for (const [id, task] of state.tasks) {
      const p = prev.tasks.get(id);
      if (p ? p.status === task.status : !isFresh(task.created_at)) continue;
      record({
        kind: EXTRACTION_KIND[task.status],
        name: task.name,
        downloadId: null,
        archiveKey: task.archive_key,
        detail: task.status === "failed" || task.status === "needs_password" ? task.error : null,
      });
    }
  });

  return () => {
    offDownloads();
    offExtraction();
  };
}
