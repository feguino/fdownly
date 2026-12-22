import { memo } from "react";
import { useTranslation } from "react-i18next";
import { ChevronDown, ChevronRight, Folder, FolderOpen, Settings2, CheckSquare, Trash2, PackageOpen } from "@/components/ui/icons";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { useQueueStore } from "@/stores/queues";
import { columnFlex, getColumnWidth, useViewPreferences, type ColumnId } from "@/stores/view-preferences";
import { usePackageStore } from "@/stores/packages";
import { useDownloadStore } from "@/stores/downloads";
import { formatBytes, formatSpeed, formatDuration, cn } from "@/lib/utils";
import type { PackageAggregate } from "@/lib/package-aggregate";
import type { Package } from "@/types";
import { StatusPill } from "./DetailedCells";
import { MENU_COLUMN_WIDTH } from "./DetailedHeader";
import { confirmDeletePackage } from "./package-commands";
import { useExtractionStore } from "@/stores/extraction";
import { extractAllFor, extractableSets } from "@/components/extraction/extraction-commands";

interface PackageHeaderRowProps {
  pkg: Package;
  aggregate: PackageAggregate;
  visibleCount: number;
  expanded: boolean;
  columns: ColumnId[];
  columnWidths: Partial<Record<ColumnId, number>>;
  height: number;
  active: boolean;
  selectionMenu: React.ReactNode;
  onSelect: (pkg: Package, additive?: boolean) => void;
}

function QueueSummary({ queueId }: { queueId: PackageAggregate["queueId"] }) {
  const { t } = useTranslation();
  const queue = useQueueStore((s) => (queueId && queueId !== "mixed" ? s.queues.get(queueId) : undefined));
  if (queueId === "mixed") return <span className="italic text-muted-foreground">{t("packages.mixed")}</span>;
  return <>{queue?.name ?? "—"}</>;
}

function HeaderCell({ column, props }: { column: ColumnId; props: PackageHeaderRowProps }) {
  const { t } = useTranslation();
  const { pkg, aggregate: a, visibleCount, expanded } = props;
  const toggle = useViewPreferences((s) => s.togglePackageCollapsed);
  switch (column) {
    case "name": {
      const hidden = a.count - visibleCount;
      return (
        <span className="flex items-center gap-1.5 min-w-0">
          <button
            type="button"
            className="rounded p-0.5 hover:bg-accent"
            aria-label={expanded ? t("packages.collapse") : t("packages.expand")}
            aria-expanded={expanded}
            onClick={(e) => {
              e.stopPropagation();
              toggle(pkg.id);
            }}
          >
            {expanded ? <ChevronDown className="h-3.5 w-3.5" /> : <ChevronRight className="h-3.5 w-3.5" />}
          </button>
          <Folder className="h-4 w-4 shrink-0 fill-amber-300/70 text-warning" aria-hidden />
          <span className="truncate font-semibold" title={pkg.name}>
            {pkg.name}
          </span>
          <span className="shrink-0 text-muted-foreground">
            ({hidden > 0 ? t("packages.shownOf", { shown: visibleCount, total: a.count }) : a.count})
          </span>
        </span>
      );
    }
    case "status":
      return <StatusPill status={a.status} />;
    case "size":
      return (
        <span title={a.hasUnknownSize ? t("packages.unknownSizes") : undefined}>
          {a.totalSize > 0 ? formatBytes(a.totalSize) : "—"}
          {a.hasUnknownSize && "+"}
        </span>
      );
    case "progress":
      return (
        <div className="flex items-center gap-2 w-full">
          <div className="relative h-1.5 flex-1 overflow-hidden rounded-full bg-track">
            {a.progress !== null && (
              <div
                className={cn("h-full rounded-full", a.status === "completed" ? "bg-success" : "bg-flow")}
                style={{ width: `${a.progress}%` }}
              />
            )}
          </div>
          <span className="w-9 shrink-0 text-right tabular-nums text-muted-foreground">
            {a.progress === null ? "—" : `${Math.floor(a.progress)}%${a.hasUnknownSize ? "*" : ""}`}
          </span>
        </div>
      );
    case "speed":
      return <>{a.speed > 0 ? formatSpeed(a.speed) : "—"}</>;
    case "eta":
      return <>{a.eta ? formatDuration(a.eta) : "—"}</>;
    case "queue":
      return <QueueSummary queueId={a.queueId} />;
    case "category":
    case "priority":
      return <>—</>;
    case "added":
      return <>{new Date(pkg.created_at).toLocaleString(undefined, { dateStyle: "short", timeStyle: "short" })}</>;
  }
}

export const PackageHeaderRow = memo(function PackageHeaderRow(props: PackageHeaderRowProps) {
  const { t } = useTranslation();
  const { pkg, columns, columnWidths, height, active, onSelect } = props;

  const selectMembers = () => {
    const ids = pkg.member_ids.filter((id) => useDownloadStore.getState().downloads.has(id));
    useDownloadStore.getState().setSelected(ids);
    usePackageStore.getState().setActivePackageId(null);
  };
  useExtractionStore((s) => s.sets);
  useExtractionStore((s) => s.tasks);
  const readyArchives = extractableSets(pkg.member_ids).length;

  const openSettings = () => {
    onSelect(pkg);
    const prefs = useViewPreferences.getState();
    prefs.setInspectorOpen(true);
    prefs.setInspectorTab("package");
  };

  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>
        <div
          role="row"
          aria-selected={active}
          aria-expanded={props.expanded}
          className={cn(
            "flex items-center border-b border-border/50 bg-muted/30 text-xs cursor-default hover:bg-accent/50",
            active && "bg-primary/10 hover:bg-primary/15"
          )}
          style={{ height }}
          onClick={(e) => onSelect(pkg, e.ctrlKey || e.metaKey)}
          onDoubleClick={() => useViewPreferences.getState().togglePackageCollapsed(pkg.id)}
          onContextMenu={() => { if (!active) onSelect(pkg); }}
        >
          {columns.map((id) => (
            <div
              key={id}
              role="gridcell"
              className="flex items-center px-3 shrink-0 min-w-0 overflow-hidden whitespace-nowrap"
              style={{ width: getColumnWidth(columnWidths, id), ...columnFlex(id), paddingInlineStart: id === "name" ? 4 : undefined }}
            >
              <HeaderCell column={id} props={props} />
            </div>
          ))}
          <div className="shrink-0" style={{ width: MENU_COLUMN_WIDTH }} />
        </div>
      </ContextMenuTrigger>
      {props.selectionMenu ?? <ContextMenuContent className="w-56">
        <ContextMenuItem onClick={openSettings}>
          <Settings2 className="me-2 h-4 w-4" />
          {t("packages.settings")}
        </ContextMenuItem>
        <ContextMenuItem onClick={selectMembers}>
          <CheckSquare className="me-2 h-4 w-4" />
          {t("packages.selectAllMembers", { n: props.aggregate.count })}
        </ContextMenuItem>
        <ContextMenuItem onClick={() => useViewPreferences.getState().togglePackageCollapsed(pkg.id)}>
          <FolderOpen className="me-2 h-4 w-4" />
          {props.expanded ? t("packages.collapse") : t("packages.expand")}
        </ContextMenuItem>
        <ContextMenuItem disabled={readyArchives === 0} onClick={() => void extractAllFor(pkg.member_ids)}>
          <PackageOpen className="me-2 h-4 w-4" />
          {t("extraction.actions.extractAllReady", { count: readyArchives })}
        </ContextMenuItem>
        <ContextMenuSeparator />
        <ContextMenuItem className="text-destructive focus:text-destructive" onClick={() => confirmDeletePackage(pkg)}>
          <Trash2 className="me-2 h-4 w-4" />
          {t("packages.removePackage")}
        </ContextMenuItem>
      </ContextMenuContent>}
    </ContextMenu>
  );
});
