import { useCallback, useMemo } from "react";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";
import { useDownloadStore } from "@/stores/downloads";
import { useCategoryStore } from "@/stores/categories";
import { usePackageStore } from "@/stores/packages";
import { useSchedulingStore } from "@/stores/scheduling";
import { useViewPreferences } from "@/stores/view-preferences";
import { compareManual, moveBlock, reorderBlocker, type MoveOp, type ReorderBlocker } from "@/lib/manual-order";

const FLIP: Record<MoveOp, MoveOp> = { top: "bottom", up: "down", down: "up", bottom: "top" };

/**
 * Manual reordering of the selection (design.md §9.1). Only allowed when the
 * scope is unambiguous: Manual order sort, no filters (a queue filter is fine,
 * it narrows to exactly that queue), no package grouping, and every selected
 * download in one queue.
 */
export function useReorder() {
  const { t } = useTranslation();
  const sortBy = useDownloadStore((s) => s.sortBy);
  const sortOrder = useDownloadStore((s) => s.sortOrder);
  const filter = useDownloadStore((s) => s.filter);
  const searchQuery = useDownloadStore((s) => s.searchQuery);
  const selectedIds = useDownloadStore((s) => s.selectedIds);
  const downloads = useDownloadStore((s) => s.downloads);
  const selectedCategoryId = useCategoryStore((s) => s.selectedCategoryId);
  const packageFilter = usePackageStore((s) => s.packageFilter);
  const hasPackages = usePackageStore((s) => s.packages.size > 0);
  const groupByPackage = useViewPreferences((s) => s.groupByPackage);
  const viewMode = useViewPreferences((s) => s.viewMode);

  const selected = useMemo(
    () => Array.from(selectedIds).map((id) => downloads.get(id)).filter((d) => d !== undefined),
    [selectedIds, downloads]
  );

  const blocker: ReorderBlocker = reorderBlocker({
    sortIsManual: sortBy === "manual",
    filtersActive: filter !== "all" || searchQuery !== "" || selectedCategoryId !== null || packageFilter !== null,
    groupedWithPackages: viewMode === "detailed" && groupByPackage && hasPackages,
    selected,
  });

  const move = useCallback(
    async (op: MoveOp) => {
      if (blocker) return;
      const queueId = selected[0].queue_id;
      const meta = useSchedulingStore.getState().meta;
      const order = Array.from(useDownloadStore.getState().downloads.values())
        .filter((d) => d.queue_id === queueId)
        .sort((a, b) => compareManual(a, b, meta))
        .map((d) => d.id);
      // In descending view, "up" on screen is later in the queue.
      const next = moveBlock(order, new Set(selected.map((d) => d.id)), sortOrder === "desc" ? FLIP[op] : op);
      if (next.every((id, i) => id === order[i])) return;
      try {
        await useSchedulingStore.getState().reorderQueue(queueId, next);
      } catch (err) {
        toast.error(t("ordering.failed", { error: String(err) }));
      }
    },
    [blocker, selected, sortOrder, t]
  );

  const reason = blocker ? t(`ordering.blocked.${blocker}`) : null;
  return { blocker, reason, move };
}
