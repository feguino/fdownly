import { useCallback, useRef } from "react";
import { useTranslation } from "react-i18next";
import { ChevronDown, ChevronUp, Columns3 } from "@/components/ui/icons";
import { useDownloadStore, type SortField } from "@/stores/downloads";
import {
  COLUMNS,
  columnFlex,
  getColumnWidth,
  useViewPreferences,
  type ColumnId,
} from "@/stores/view-preferences";
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { cn } from "@/lib/utils";

/** Columns that map onto the store's existing sort fields. */
const SORT_FIELD: Partial<Record<ColumnId, SortField>> = {
  name: "name",
  status: "status",
  size: "size",
  progress: "progress",
  added: "date",
};

/** The row-actions column (header: the column picker). */
export const MENU_COLUMN_WIDTH = 84;

export function DetailedHeader({ height, columnWidths }: { height: number; columnWidths: Partial<Record<ColumnId, number>> }) {
  const { t } = useTranslation();
  const visibleColumns = useViewPreferences((s) => s.visibleColumns);
  const density = useViewPreferences((s) => s.density);
  const { toggleColumn, setColumnWidth, resetColumns, setDensity } = useViewPreferences.getState();
  const sortBy = useDownloadStore((s) => s.sortBy);
  const sortOrder = useDownloadStore((s) => s.sortOrder);
  const resizeRef = useRef<{ id: ColumnId; startX: number; startWidth: number } | null>(null);

  const handleSort = useCallback(
    (id: ColumnId) => {
      const field = SORT_FIELD[id];
      if (!field) return;
      const { setSortBy, setSortOrder } = useDownloadStore.getState();
      if (sortBy === field) {
        setSortOrder(sortOrder === "asc" ? "desc" : "asc");
      } else {
        setSortBy(field);
        setSortOrder(field === "date" ? "desc" : "asc");
      }
    },
    [sortBy, sortOrder]
  );

  const startResize = (e: React.PointerEvent, id: ColumnId) => {
    e.preventDefault();
    e.stopPropagation();
    resizeRef.current = { id, startX: e.clientX, startWidth: getColumnWidth(columnWidths, id) };
    (e.target as HTMLElement).setPointerCapture(e.pointerId);
  };
  const onResizeMove = (e: React.PointerEvent) => {
    const r = resizeRef.current;
    if (!r) return;
    // RTL layouts grow columns to the left.
    const dir = document.documentElement.dir === "rtl" ? -1 : 1;
    setColumnWidth(r.id, r.startWidth + (e.clientX - r.startX) * dir);
  };
  const endResize = () => {
    resizeRef.current = null;
  };

  return (
    <div
      role="row"
      className="sticky top-0 z-10 flex border-b bg-ground text-[13px] font-medium text-muted-foreground select-none"
      style={{ height }}
    >
      {visibleColumns.map((id) => {
        const col = COLUMNS.find((c) => c.id === id)!;
        const field = SORT_FIELD[id];
        const sorted = field !== undefined && sortBy === field;
        return (
          <div
            key={id}
            role="columnheader"
            aria-sort={sorted ? (sortOrder === "asc" ? "ascending" : "descending") : undefined}
            className={cn(
              "relative flex items-center gap-1 px-3 shrink-0",
              getColumnWidth(columnWidths, id) <= 106 && "px-1.5 text-xs",
              ["size", "speed", "eta"].includes(id) && "justify-end",
              field && "cursor-pointer hover:text-foreground"
            )}
            style={{ width: getColumnWidth(columnWidths, id), ...columnFlex(id) }}
            onClick={() => handleSort(id)}
            title={field ? t("detailedView.sortBy", { column: t(col.labelKey) }) : t(col.labelKey)}
          >
            <span className="truncate">{id === "eta" && getColumnWidth(columnWidths, id) < 80 ? t("detailedView.shortEta") : t(col.labelKey)}</span>
            {sorted &&
              (sortOrder === "asc" ? (
                <ChevronUp className="h-3 w-3 shrink-0" />
              ) : (
                <ChevronDown className="h-3 w-3 shrink-0" />
              ))}
            <div
              role="separator"
              aria-orientation="vertical"
              aria-label={t("detailedView.resizeColumn")}
              className="absolute end-0 top-1 bottom-1 w-1.5 cursor-col-resize border-e border-border hover:border-primary hover:border-e-2"
              onPointerDown={(e) => startResize(e, id)}
              onPointerMove={onResizeMove}
              onPointerUp={endResize}
              onPointerCancel={endResize}
              onClick={(e) => e.stopPropagation()}
              onDoubleClick={(e) => {
                e.stopPropagation();
                setColumnWidth(id, col.defaultWidth);
              }}
            />
          </div>
        );
      })}

      <div className="flex items-center justify-end pe-3 shrink-0" style={{ width: MENU_COLUMN_WIDTH }}>
        <DropdownMenu>
          <DropdownMenuTrigger
            className="rounded p-1 hover:bg-accent hover:text-foreground"
            title={t("detailedView.columnsMenu")}
            aria-label={t("detailedView.columnsMenu")}
          >
            <Columns3 className="h-3.5 w-3.5" />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" className="w-48">
            <DropdownMenuLabel className="text-xs">{t("detailedView.columnsMenu")}</DropdownMenuLabel>
            {COLUMNS.map((col) => (
              <DropdownMenuCheckboxItem
                key={col.id}
                className="text-xs"
                checked={visibleColumns.includes(col.id)}
                disabled={!col.hideable}
                onSelect={(e) => e.preventDefault()}
                onCheckedChange={() => toggleColumn(col.id)}
              >
                {t(col.labelKey)}
              </DropdownMenuCheckboxItem>
            ))}
            <DropdownMenuSeparator />
            <DropdownMenuLabel className="text-xs">{t("detailedView.density")}</DropdownMenuLabel>
            <DropdownMenuRadioGroup value={density} onValueChange={(v) => setDensity(v as typeof density)}>
              <DropdownMenuRadioItem value="comfortable" className="text-xs">
                {t("detailedView.comfortable")}
              </DropdownMenuRadioItem>
              <DropdownMenuRadioItem value="compact" className="text-xs">
                {t("detailedView.compact")}
              </DropdownMenuRadioItem>
            </DropdownMenuRadioGroup>
            <DropdownMenuSeparator />
            <DropdownMenuItem className="text-xs" onClick={resetColumns}>
              {t("detailedView.resetColumns")}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
    </div>
  );
}
