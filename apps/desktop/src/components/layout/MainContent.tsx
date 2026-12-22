import { clearWorkspaceSelection, isWorkspaceBackground } from "@/lib/workspace-selection";
import { useMemo } from "react";
import { FilterBar, type FilterCounts } from "./FilterBar";
import { useTranslation } from "react-i18next";
import { translateQueueName } from "@/stores/queues";
import { translateCategoryName } from "@/stores/categories";
import { cn } from "@/lib/utils";
import { PanelGroup, Panel, PanelResizeHandle } from "react-resizable-panels";
import { Inspector, useInspectorTarget } from "@/components/inspector/Inspector";
import { DownloadList } from "@/components/downloads/DownloadList";
import { EmptyState } from "@/components/downloads/EmptyState";
import { DetailedView } from "@/components/downloads/detailed/DetailedView";
import { useViewPreferences } from "@/stores/view-preferences";
import { usePackageStore } from "@/stores/packages";
import { useSchedulingStore } from "@/stores/scheduling";
import { compareManual } from "@/lib/manual-order";
import { useDownloadStore, selectFilteredDownloads } from "@/stores/downloads";
import { useQueueStore } from "@/stores/queues";
import { useCategoryStore } from "@/stores/categories";
import { useShallow } from "zustand/react/shallow";
import { useGlobalContextMenu } from "@/components/ContextMenu";

export function MainContent() {
  const { t } = useTranslation();
  const allDownloads = useDownloadStore((s) => s.downloads);
  const queuesMap = useQueueStore((s) => s.queues);
  const packagesMap = usePackageStore((s) => s.packages);
  const hasDownloads = useDownloadStore((s) => s.downloads.size > 0);
  const baseFilteredDownloads = useDownloadStore(useShallow(selectFilteredDownloads));
  const handleContextMenu = useGlobalContextMenu();
  const viewMode = useViewPreferences((s) => s.viewMode);
  const inspectorOpen = useViewPreferences((s) => s.inspectorOpen);
  const keepEmpty = useViewPreferences((s) => s.inspectorPinned || s.keepEmptyInspector);
  const inspectorTarget = useInspectorTarget();
  const inspectorVisible = inspectorOpen && (!!inspectorTarget || keepEmpty);

  // Get selected queue and category
  const selectedQueueId = useQueueStore((s) => s.selectedQueueId);
  const selectedCategoryId = useCategoryStore((s) => s.selectedCategoryId);
  const categories = useCategoryStore((s) => s.categories);
  const packageFilter = usePackageStore((s) => s.packageFilter);
  const membership = usePackageStore((s) => s.membership);
  const sortBy = useDownloadStore((s) => s.sortBy);
  const sortOrder = useDownloadStore((s) => s.sortOrder);
  const scheduling = useSchedulingStore((s) => s.meta);

  // Filter by queue and category
  const downloads = useMemo(() => {
    let filtered = baseFilteredDownloads;

    // Filter by queue
    if (selectedQueueId !== null) {
      filtered = filtered.filter((d) => d.queue_id === selectedQueueId);
    }

    // Filter by category (based on assigned category_id)
    if (selectedCategoryId !== null) {
      filtered = filtered.filter((d) => d.category_id === selectedCategoryId);
    }

    // Filter by package ("all" = any packaged download)
    if (packageFilter === "all") {
      filtered = filtered.filter((d) => membership.has(d.id));
    } else if (packageFilter !== null) {
      filtered = filtered.filter((d) => membership.get(d.id) === packageFilter);
    }

    // Manual order: persisted queue rank (ascending order shows the actual queue order)
    if (sortBy === "manual") {
      filtered = [...filtered].sort((a, b) => compareManual(a, b, scheduling));
      if (sortOrder === "desc") filtered.reverse();
    }

    return filtered;
  }, [baseFilteredDownloads, selectedQueueId, selectedCategoryId, packageFilter, membership, sortBy, sortOrder, scheduling]);

  // Scope (sidebar) without the status filter: what the chips count.
  const counts = useMemo<FilterCounts>(() => {
    const c: FilterCounts = { all: 0, active: 0, seeding: 0, queued: 0, paused: 0, completed: 0, failed: 0 };
    for (const d of allDownloads.values()) {
      if (selectedQueueId !== null && d.queue_id !== selectedQueueId) continue;
      if (selectedCategoryId !== null && d.category_id !== selectedCategoryId) continue;
      if (packageFilter === "all" && !membership.has(d.id)) continue;
      if (packageFilter !== null && packageFilter !== "all" && membership.get(d.id) !== packageFilter) continue;
      c.all++;
      if (d.status === "downloading") c.active++;
      else if (d.status === "queued" || d.status === "pending") c.queued++;
      else if (d.status === "paused") c.paused++;
      else if (d.status === "failed") c.failed++;
      else if (d.status === "completed") {
        c.completed++;
        if (d.torrent?.seeding) c.seeding++;
      }
    }
    return c;
  }, [allDownloads, selectedQueueId, selectedCategoryId, packageFilter, membership]);

  const title = useMemo(() => {
    const queue = selectedQueueId ? queuesMap.get(selectedQueueId) : undefined;
    if (queue) return translateQueueName(queue.name);
    const category = selectedCategoryId ? categories.get(selectedCategoryId) : undefined;
    if (category) return translateCategoryName(category.name);
    const pkg = packageFilter && packageFilter !== "all" ? packagesMap.get(packageFilter) : undefined;
    if (pkg) return pkg.name;
    if (packageFilter === "all") return t("packages.title");
    return t("sidebar.allDownloads");
  }, [selectedQueueId, selectedCategoryId, packageFilter, queuesMap, categories, packagesMap, t]);

  const clearEmpty = (e: React.MouseEvent) => {
    if (isWorkspaceBackground(e)) clearWorkspaceSelection();
  };
  const empty = (
    <div className="h-full" onClick={clearEmpty} onContextMenu={clearEmpty}>
      <EmptyState hasAnyDownloads={hasDownloads} />
    </div>
  );

  return (
    <div 
      className="flex flex-col h-full min-w-0 bg-ground" 
      data-global-context-area
      onContextMenu={handleContextMenu}
    >
      {/* Filter Bar */}
      <FilterBar title={title} counts={counts} downloads={downloads} inspectorVisible={inspectorVisible} />

      {/* Download List: the table and its inspector share one card; list cards sit on the ground */}
      <div
        className={cn(
          "mx-1.5 mb-1.5 flex-1 overflow-hidden min-h-0 min-w-0",
          viewMode === "detailed" && downloads.length > 0 && "rounded-md border bg-card"
        )}
      >
        {viewMode === "detailed" ? (
          // autoSaveId keeps the inspector's width between sessions.
          <PanelGroup direction="horizontal" className="h-full" autoSaveId="fdownly-inspector-split">
            <Panel id="table" order={1} minSize={40} className="min-w-0">
              {downloads.length ? <DetailedView downloads={downloads} /> : empty}
            </Panel>
            {/* The inspector belongs to the detailed view only; the list view opens details in place. */}
            {inspectorVisible && (
              <>
                <PanelResizeHandle
                  hitAreaMargins={{ coarse: 15, fine: 5 }}
                  className="w-px shrink-0 bg-border transition-colors data-[resize-handle-state=hover]:bg-primary/40 data-[resize-handle-active]:bg-primary/60 focus-visible:bg-ring focus-visible:outline-none"
                  aria-label={t("inspector.resize")}
                />
                <Panel id="inspector" order={2} defaultSize={31} minSize={24} maxSize={50} className="min-w-[min(20rem,45vw)]">
                  <Inspector target={inspectorTarget} />
                </Panel>
              </>
            )}
          </PanelGroup>
        ) : downloads.length ? (
          <DownloadList downloads={downloads} />
        ) : empty}
      </div>
    </div>
  );
}
