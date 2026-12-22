import { DownloadSelectionMenu } from "./DetailedRowMenu";
import { selectionMembers, clearWorkspaceSelection, isWorkspaceBackground, selectContextDownload } from "@/lib/workspace-selection";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useTranslation } from "react-i18next";
import { useDownloadStore } from "@/stores/downloads";
import { useUIStore } from "@/stores/ui";
import { NAME_MIN_WIDTH, getColumnWidth, useViewPreferences } from "@/stores/view-preferences";
import { DownloadInfoDialog } from "@/components/dialogs/DownloadInfoDialog";
import { DetailedHeader, MENU_COLUMN_WIDTH } from "./DetailedHeader";
import { DetailedRow } from "./DetailedRow";
import { PackageHeaderRow } from "./PackageHeaderRow";
import type { DetailedDownload } from "./DetailedCells";
import { usePackageStore } from "@/stores/packages";
import { buildWorkspaceRows, navigableDownloads } from "@/lib/workspace-rows";
import type { Download, Package } from "@/types";
import { useReorder } from "@/hooks/useReorder";
import type { MoveOp } from "@/lib/manual-order";
import { toast } from "sonner";

const ALT_MOVES: Record<string, MoveOp> = { ArrowUp: "up", ArrowDown: "down", Home: "top", End: "bottom" };

const ROW_HEIGHT = { comfortable: 48, compact: 32 } as const;
const HEADER_HEIGHT = 36;

/**
 * Detailed (table) view — design.md §7.2. Shares the filtered list, sort and
 * selection state with the card List view; only presentation differs.
 */
export function DetailedView({ downloads: visible }: { downloads: DetailedDownload[] }) {
  const { t } = useTranslation();
  const scrollRef = useRef<HTMLDivElement>(null);
  const density = useViewPreferences((s) => s.density);
  const columns = useViewPreferences((s) => s.visibleColumns);
  const savedWidths = useViewPreferences((s) => s.columnWidths);
  const selectedIds = useDownloadStore((s) => s.selectedIds);
  const focusedId = useDownloadStore((s) => s.focusedId);
  const [infoDownload, setInfoDownload] = useState<Download | null>(null);
  const rowHeight = ROW_HEIGHT[density];
  const reorder = useReorder();

  const allDownloads = useDownloadStore((s) => s.downloads);
  const packages = usePackageStore((s) => s.packages);
  const membership = usePackageStore((s) => s.membership);
  const selectedPackageIds = usePackageStore((s) => s.selectedPackageIds);
  const groupByPackage = useViewPreferences((s) => s.groupByPackage);
  const collapsed = useViewPreferences((s) => s.collapsedPackages);

  const packageTargets = useMemo(() => {
    if (!selectedPackageIds.size || selectedPackageIds.size + selectedIds.size < 2) return [];
    return selectionMembers(selectedIds, selectedPackageIds, packages)
      .map((id) => allDownloads.get(id))
      .filter((d): d is Download => !!d);
  }, [selectedIds, selectedPackageIds, packages, allDownloads]);

  const rows = useMemo(
    () =>
      buildWorkspaceRows({
        visible,
        all: allDownloads,
        packages,
        membership,
        grouped: groupByPackage && packages.size > 0,
        collapsed,
      }),
    [visible, allDownloads, packages, membership, groupByPackage, collapsed]
  );
  // Selection and keyboard navigation work over on-screen download rows only.
  const downloads = useMemo(() => navigableDownloads(rows), [rows]);

  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => rowHeight,
    overscan: 10,
    scrollMargin: HEADER_HEIGHT,
  });

  // Fit the default columns beside the inspector. Keep explicit user widths.
  const width = virtualizer.scrollRect?.width ?? 0;
  const columnWidths = useMemo(() => {
    if (width >= 860) return savedWidths;
    const defaults = width < 740
      ? { size: 70, progress: 100, speed: 82, eta: 60, status: 94 }
      : { size: 82, progress: 126, speed: 96, eta: 86, status: 106 };
    return { ...defaults, ...savedWidths };
  }, [width, savedWidths]);
  const totalWidth = useMemo(
    () => columns.reduce((sum, id) => sum + (id === "name" ? NAME_MIN_WIDTH : getColumnWidth(columnWidths, id)), MENU_COLUMN_WIDTH),
    [columns, columnWidths]
  );

  useEffect(() => virtualizer.measure(), [rowHeight, virtualizer]);

  const indexOf = useCallback((id: string | null) => (id ? downloads.findIndex((d) => d.id === id) : -1), [downloads]);
  const focusedIndex = indexOf(focusedId);
  const focusedRowIndex = useMemo(
    () => (focusedId ? rows.findIndex((r) => r.kind === "download" && r.download.id === focusedId) : -1),
    [rows, focusedId]
  );

  useEffect(() => {
    if (focusedRowIndex >= 0) virtualizer.scrollToIndex(focusedRowIndex, { align: "auto" });
  }, [focusedRowIndex, virtualizer]);

  /** Select from the anchor to `toIndex`, keeping the anchor as the range origin. */
  const selectRangeTo = useCallback(
    (toIndex: number) => {
      const { lastSelectedId, setSelected } = useDownloadStore.getState();
      const anchorIndex = Math.max(0, indexOf(lastSelectedId));
      const [lo, hi] = anchorIndex < toIndex ? [anchorIndex, toIndex] : [toIndex, anchorIndex];
      const ids = downloads.slice(lo, hi + 1).map((d) => d.id);
      const anchor = downloads[anchorIndex]?.id;
      // setSelected stores the last id as the anchor, so put the anchor last.
      setSelected(anchor ? [...ids.filter((id) => id !== anchor), anchor] : ids);
    },
    [downloads, indexOf]
  );

  const handleRowClick = useCallback(
    (e: React.MouseEvent, d: Download) => {
      const store = useDownloadStore.getState();
      if (!e.ctrlKey && !e.metaKey) usePackageStore.getState().setActivePackageId(null);
      store.setFocusedId(d.id);
      scrollRef.current?.focus({ preventScroll: true });
      if (e.shiftKey && store.lastSelectedId) {
        selectRangeTo(indexOf(d.id));
      } else if (e.ctrlKey || e.metaKey) {
        store.toggleSelected(d.id);
      } else {
        store.setSelected([d.id]);
      }
    },
    [indexOf, selectRangeTo]
  );

  const handleSelectPackage = useCallback((pkg: Package, additive = false) => {
    const packages = usePackageStore.getState();
    if (additive) {
      packages.togglePackageSelection(pkg.id);
    } else {
      packages.setActivePackageId(pkg.id);
      useDownloadStore.getState().clearSelection();
    }
    scrollRef.current?.focus({ preventScroll: true });
  }, []);

  const handleRowContextMenu = useCallback((d: Download) => selectContextDownload(d.id), []);

  const moveFocus = useCallback(
    (index: number, extend: boolean) => {
      const target = downloads[Math.max(0, Math.min(downloads.length - 1, index))];
      if (!target) return;
      const store = useDownloadStore.getState();
      store.setFocusedId(target.id);
      if (extend) selectRangeTo(indexOf(target.id));
      else store.setSelected([target.id]);
    },
    [downloads, indexOf, selectRangeTo]
  );

  const handleKeyDown = useCallback(
    (e: React.KeyboardEvent) => {
      const target = e.target as HTMLElement;
      if (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable) return;
      if (downloads.length === 0) return;
      // Alt+arrows/Home/End reorder the selection (manual order only; explain otherwise).
      if (e.altKey && ALT_MOVES[e.key]) {
        e.preventDefault();
        if (reorder.reason) toast.info(reorder.reason);
        else void reorder.move(ALT_MOVES[e.key]);
        return;
      }
      if (e.key.startsWith("Arrow") || e.key.startsWith("Page") || e.key === "Home" || e.key === "End") {
        usePackageStore.getState().setActivePackageId(null);
      }
      const store = useDownloadStore.getState();
      const page = Math.max(1, Math.floor((scrollRef.current?.clientHeight ?? 0) / rowHeight) - 1);

      const keyActions: Record<string, () => void> = {
        ArrowDown: () => moveFocus(focusedIndex + 1, e.shiftKey),
        ArrowUp: () => moveFocus(focusedIndex < 0 ? downloads.length - 1 : focusedIndex - 1, e.shiftKey),
        PageDown: () => moveFocus(focusedIndex + page, e.shiftKey),
        PageUp: () => moveFocus(focusedIndex - page, e.shiftKey),
        Home: () => moveFocus(0, e.shiftKey),
        End: () => moveFocus(downloads.length - 1, e.shiftKey),
        " ": () => focusedId && store.toggleSelected(focusedId),
        Enter: () => {
          const d = downloads[focusedIndex];
          if (d) setInfoDownload(d);
        },
        Delete: () => {
          if (store.selectedIds.size > 0) useUIStore.getState().setShowBulkDeleteDialog(true);
        },
      };

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "a") {
        e.preventDefault();
        usePackageStore.getState().setActivePackageId(null);
        store.setSelected(downloads.map((d) => d.id));
        return;
      }
      const action = keyActions[e.key];
      if (action) {
        e.preventDefault();
        action();
      }
    },
    [downloads, focusedId, focusedIndex, moveFocus, rowHeight, reorder]
  );

  return (
    <>
      <div
        ref={scrollRef}
        role="grid"
        aria-label={t("detailedView.label")}
        aria-rowcount={rows.length + 1}
        aria-multiselectable
        tabIndex={0}
        className="h-full overflow-auto focus:outline-none select-none"
        onKeyDown={handleKeyDown}
        onClick={(e) => { if (isWorkspaceBackground(e)) clearWorkspaceSelection(); }}
        onContextMenu={(e) => { if (isWorkspaceBackground(e)) clearWorkspaceSelection(); }}
      >
        <div style={{ width: totalWidth, minWidth: "100%" }}>
          <DetailedHeader columnWidths={columnWidths} height={HEADER_HEIGHT} />
          <div className="relative w-full" style={{ height: virtualizer.getTotalSize() }}>
            {virtualizer.getVirtualItems().map((item) => {
              const row = rows[item.index];
              const style = { transform: `translateY(${item.start - virtualizer.options.scrollMargin}px)` };
              if (row.kind === "package") {
                return (
                  <div key={row.key} className="absolute left-0 top-0 w-full" style={style}>
                    <PackageHeaderRow
                      pkg={row.pkg}
                      aggregate={row.aggregate}
                      visibleCount={row.visibleCount}
                      expanded={row.expanded}
                      columns={columns}
                      columnWidths={columnWidths}
                      height={rowHeight}
                      active={selectedPackageIds.has(row.pkg.id)}
                      onSelect={handleSelectPackage}
                      selectionMenu={selectedPackageIds.has(row.pkg.id) && packageTargets.length > 1
                        ? <DownloadSelectionMenu targets={packageTargets} onShowInfo={setInfoDownload} />
                        : null}
                    />
                  </div>
                );
              }
              const d = row.download;
              return (
                <div key={row.key} className="absolute left-0 top-0 w-full" style={style}>
                  <DetailedRow
                    download={d}
                    index={item.index}
                    depth={row.depth}
                    columns={columns}
                    columnWidths={columnWidths}
                    height={rowHeight}
                    selected={selectedIds.has(d.id)}
                    focused={d.id === focusedId}
                    onRowClick={handleRowClick}
                    onRowContextMenu={handleRowContextMenu}
                    onShowInfo={setInfoDownload}
                  />
                </div>
              );
            })}
          </div>
        </div>
      </div>

      {infoDownload && (
        <DownloadInfoDialog
          open
          onOpenChange={(open) => !open && setInfoDownload(null)}
          download={infoDownload}
        />
      )}
    </>
  );
}
