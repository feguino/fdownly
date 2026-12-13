import { useMemo } from "react";
import { useDownloadStore } from "@/stores/downloads";

/** Downloads per queue and per category, for the sidebar's item counts. */
export function useSidebarCounts() {
  const downloads = useDownloadStore((s) => s.downloads);
  return useMemo(() => {
    const byQueue = new Map<string, number>();
    const byCategory = new Map<string, number>();
    for (const d of downloads.values()) {
      byQueue.set(d.queue_id, (byQueue.get(d.queue_id) ?? 0) + 1);
      if (d.category_id) byCategory.set(d.category_id, (byCategory.get(d.category_id) ?? 0) + 1);
    }
    return { total: downloads.size, byQueue, byCategory };
  }, [downloads]);
}
