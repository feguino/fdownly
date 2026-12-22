import { useEffect, useState } from "react";
import type { ArchiveSet, ExtractionTask } from "@/types";
import type { UnpackState } from "./ExtractionStatus";

/** What the user sees for one archive: the newest task if any, else the detected set state. */
export function unpackStateOf(set: ArchiveSet | undefined, latest: ExtractionTask | undefined): UnpackState {
  if (latest) return latest.status;
  return set?.state ?? "waiting_for_parts";
}

export const isActiveTask = (t: ExtractionTask | undefined) =>
  t?.status === "queued" || t?.status === "extracting" || t?.status === "needs_decision";

/** Reason Extract is unavailable, or null when it can run (design.md §10.3: disable with reasons). */
export function extractBlocker(
  set: ArchiveSet | undefined,
  latest: ExtractionTask | undefined,
  t: (key: string) => string
): string | null {
  if (!set) return t("extraction.blocked.notFound");
  if (set.unsupported) return t(`extraction.unsupported.${set.unsupported}`);
  if (set.missing_parts.length) return t("extraction.blocked.missingParts");
  if (set.state !== "ready") return t("extraction.blocked.waiting");
  if (isActiveTask(latest)) return t("extraction.blocked.running");
  return null;
}

export function taskProgress(task: ExtractionTask | undefined): number | null {
  if (!task) return null;
  if (task.status === "extracted") return 100;
  if (!task.total_bytes) return task.status === "extracting" ? null : 0;
  return Math.min(100, (task.extracted_bytes / task.total_bytes) * 100);
}

/** Seconds between start and finish (or now while running). */
export function elapsedSeconds(task: ExtractionTask | undefined, now: number): number | null {
  if (!task?.started_at) return null;
  const end = task.finished_at ? Date.parse(task.finished_at) : now;
  return Math.max(0, Math.round((end - Date.parse(task.started_at)) / 1000));
}

/** Current time, ticking every second while `active`. */
export function useNow(active: boolean): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!active) return;
    setNow(Date.now());
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, [active]);
  return now;
}
