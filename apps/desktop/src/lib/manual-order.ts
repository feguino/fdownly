import type { Download, DownloadScheduling } from "@/types";

/**
 * Manual ordering (design.md §9.1). Pure helpers so the rules are testable
 * without the UI.
 */

export type MoveOp = "top" | "up" | "down" | "bottom";

type Meta = Map<string, Pick<DownloadScheduling, "rank">>;

/** Comparator for "Manual order": persisted rank, unranked after ranked, then oldest first. */
export function compareManual(a: Download, b: Download, meta: Meta): number {
  const ra = meta.get(a.id)?.rank ?? null;
  const rb = meta.get(b.id)?.rank ?? null;
  if (ra !== null && rb !== null && ra !== rb) return ra - rb;
  if (ra !== null && rb === null) return -1;
  if (ra === null && rb !== null) return 1;
  return new Date(a.created_at).getTime() - new Date(b.created_at).getTime();
}

/**
 * Move the selected ids as a stable block (relative order preserved).
 * "up"/"down" shift the block by one position past the nearest unselected
 * neighbour; "top"/"bottom" move it to the ends. Returns the input order
 * unchanged when nothing can move.
 */
export function moveBlock(order: string[], selected: Set<string>, op: MoveOp): string[] {
  const picked = order.filter((id) => selected.has(id));
  if (picked.length === 0 || picked.length === order.length) return order;
  const rest = order.filter((id) => !selected.has(id));

  if (op === "top") return [...picked, ...rest];
  if (op === "bottom") return [...rest, ...picked];

  // Position the block relative to the unselected items: it currently sits
  // after `before` of them (measured at its first item).
  const firstIndex = order.findIndex((id) => selected.has(id));
  const before = order.slice(0, firstIndex).filter((id) => !selected.has(id)).length;
  const target = op === "up" ? Math.max(0, before - 1) : Math.min(rest.length, before + 1);
  return [...rest.slice(0, target), ...picked, ...rest.slice(target)];
}

export type ReorderBlocker =
  | "notManualSort"
  | "filtered"
  | "grouped"
  | "noSelection"
  | "mixedQueues"
  | null;

/** Why reordering is unavailable in the current view, or null when it is allowed. */
export function reorderBlocker(opts: {
  sortIsManual: boolean;
  filtersActive: boolean;
  groupedWithPackages: boolean;
  selected: Download[];
}): ReorderBlocker {
  if (!opts.sortIsManual) return "notManualSort";
  if (opts.filtersActive) return "filtered";
  if (opts.groupedWithPackages) return "grouped";
  if (opts.selected.length === 0) return "noSelection";
  const queues = new Set(opts.selected.map((d) => d.queue_id));
  if (queues.size > 1) return "mixedQueues";
  return null;
}
