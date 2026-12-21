import { memo } from "react";
import { useTranslation } from "react-i18next";
import { ContextMenu, ContextMenuTrigger } from "@/components/ui/context-menu";
import { DraggableDownloadItem } from "@/components/dnd/DraggableDownloadItem";
import { columnFlex, getColumnWidth, type ColumnId } from "@/stores/view-preferences";
import { cn } from "@/lib/utils";
import { DetailedCell, type DetailedDownload } from "./DetailedCells";
import { DetailedRowMenu } from "./DetailedRowMenu";
import { MENU_COLUMN_WIDTH } from "./DetailedHeader";
import type { Download } from "@/types";
import { isRecording } from "@/lib/download-actions";
import { MoreVertical } from "@/components/ui/icons";
import { openRowMenu, primaryActionOf } from "@/components/downloads/primary-action";

/** The state's main action and a button for the row menu, as on the artboard. */
function RowActions({ download }: { download: Download }) {
  const { t } = useTranslation();
  const action = primaryActionOf(download);
  const btn =
    "inline-flex h-7 w-7 items-center justify-center rounded-md text-foreground/80 hover:bg-accent hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring";
  return (
    <div className="flex shrink-0 items-center justify-end gap-1 pe-3" style={{ width: MENU_COLUMN_WIDTH }}>
      {action && (
        <button
          type="button"
          className={btn}
          title={t(action.labelKey)}
          aria-label={t(action.labelKey)}
          onClick={(e) => {
            e.stopPropagation();
            action.run();
          }}
        >
          <action.Icon className="h-4 w-4" />
        </button>
      )}
      <button
        type="button"
        className={btn}
        title={t("detailedView.moreActions")}
        aria-label={t("detailedView.moreActions")}
        aria-haspopup="menu"
        onClick={(e) => {
          e.stopPropagation();
          openRowMenu(e.currentTarget);
        }}
      >
        <MoreVertical className="h-4 w-4" />
      </button>
    </div>
  );
}

interface DetailedRowProps {
  download: DetailedDownload;
  index: number;
  /** 1 for package children (indented under the header). */
  depth?: 0 | 1;
  columns: ColumnId[];
  columnWidths: Partial<Record<ColumnId, number>>;
  height: number;
  selected: boolean;
  focused: boolean;
  onRowClick: (e: React.MouseEvent, d: Download) => void;
  onRowContextMenu: (d: Download) => void;
  onShowInfo: (d: Download) => void;
}

export const DetailedRow = memo(function DetailedRow({
  download,
  index,
  depth = 0,
  columns,
  columnWidths,
  height,
  selected,
  focused,
  onRowClick,
  onRowContextMenu,
  onShowInfo,
}: DetailedRowProps) {
  const { t } = useTranslation();
  // One concise label for screen readers: name, status, progress (design.md §15).
  const pct =
    download.status === "completed" ? 100 : download.size ? Math.floor((download.downloaded / download.size) * 100) : null;
  const rowLabel = [download.filename, t(isRecording(download) ? "live.recording" : `status.${download.status}`), pct === null ? null : `${pct}%`]
    .filter(Boolean)
    .join(", ");
  return (
    <DraggableDownloadItem id={download.id} data={download}>
      <ContextMenu>
        <ContextMenuTrigger asChild>
          <div
            role="row"
            aria-label={rowLabel}
            aria-selected={selected}
            aria-rowindex={index + 2}
            data-download-item="true"
            className={cn(
              "flex items-center border-b border-border/50 text-sm cursor-default",
              "hover:bg-accent/40",
              selected && "bg-selected hover:bg-selected",
              // The fill already marks a selected row; the ring shows the cursor elsewhere (Shift/Ctrl selection).
              focused && !selected && "outline outline-1 -outline-offset-1 outline-ring/50"
            )}
            style={{ height }}
            onClick={(e) => onRowClick(e, download)}
            onDoubleClick={() => onShowInfo(download)}
            onContextMenu={() => onRowContextMenu(download)}
          >
            {columns.map((id) => (
              <div
                key={id}
                role="gridcell"
                className={cn("flex items-center px-3 shrink-0 min-w-0 overflow-hidden whitespace-nowrap text-[13px] tabular-nums",
                  getColumnWidth(columnWidths, id) <= 106 && "px-1.5 text-xs",
                  ["size", "speed", "eta"].includes(id) && "justify-end")}
                style={{
                  width: getColumnWidth(columnWidths, id),
                  ...columnFlex(id),
                  paddingInlineStart: id === "name" && depth ? 36 : undefined,
                }}
              >
                <DetailedCell column={id} download={download} />
              </div>
            ))}
            <RowActions download={download} />
          </div>
        </ContextMenuTrigger>
        <DetailedRowMenu download={download} onShowInfo={onShowInfo} />
      </ContextMenu>
    </DraggableDownloadItem>
  );
});
