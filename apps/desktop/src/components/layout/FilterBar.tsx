import { useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { FilterRemove, Search, SlidersHorizontal, SortAsc, SortDesc, LayoutList, Table2, PanelRight, X } from "@/components/ui/icons";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { Input } from "@/components/ui/input";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { useViewPreferences, type ViewMode } from "@/stores/view-preferences";
import { useDownloadStore, type DownloadFilter, type SortField } from "@/stores/downloads";
import { SidebarToggleButton } from "./SidebarToggleButton";
import { useQueueStore } from "@/stores/queues";
import { useCategoryStore } from "@/stores/categories";
import { usePackageStore } from "@/stores/packages";
import { useElementWidth } from "@/hooks/useElementWidth";
import { cn } from "@/lib/utils";

/** Narrower than this, the search box shrinks to its icon until it is used. */
const COMPACT_WIDTH = 860;
/** Narrower than this, an open search box takes the status filter's place. */
const TIGHT_WIDTH = 620;

export type FilterCounts = Record<DownloadFilter, number>;

/** Status filter options in display order. */
const STATUS_OPTIONS: { value: DownloadFilter; labelKey: string }[] = [
  { value: "all", labelKey: "filters.all" },
  { value: "active", labelKey: "status.downloading" },
  { value: "seeding", labelKey: "filters.seeding" },
  { value: "queued", labelKey: "filters.queued" },
  { value: "paused", labelKey: "filters.paused" },
  { value: "completed", labelKey: "filters.completed" },
  { value: "failed", labelKey: "filters.failed" },
];

/**
 * The workspace header: what is shown (title), a status filter with counts,
 * search, and the view switch. Queue and category scope come from the sidebar.
 * Everything stays on one row: when space runs out the search box becomes an
 * icon that opens on focus (click or Ctrl+F) and stays open while it has text.
 */
interface FilterBarProps {
  title: string;
  counts: FilterCounts;
  downloads: { id: string; filename: string }[];
  inspectorVisible: boolean;
}

export function FilterBar({ title, counts, downloads, inspectorVisible }: FilterBarProps) {
  const { t } = useTranslation();
  const { filter, searchQuery, sortBy, sortOrder, setFilter, setSearchQuery, setSortBy, setSortOrder, selectedIds, focusedId } = useDownloadStore();
  const viewMode = useViewPreferences((s) => s.viewMode);
  const setViewMode = useViewPreferences((s) => s.setViewMode);
  const groupByPackage = useViewPreferences((s) => s.groupByPackage);
  const setGroupByPackage = useViewPreferences((s) => s.setGroupByPackage);
  const setInspectorOpen = useViewPreferences((s) => s.setInspectorOpen);

  const selectedQueueId = useQueueStore((s) => s.selectedQueueId);
  const selectedCategoryId = useCategoryStore((s) => s.selectedCategoryId);
  const packageFilter = usePackageStore((s) => s.packageFilter);
  const hasFilters =
    filter !== "all" || searchQuery !== "" || !!selectedQueueId || !!selectedCategoryId || !!packageFilter;
  /** Back to every download: status, search, and the sidebar's queue, category and package. */
  const clearFilters = () => {
    setFilter("all");
    setSearchQuery("");
    useQueueStore.getState().setSelectedQueue(null);
    useCategoryStore.getState().setSelectedCategory(null);
    usePackageStore.getState().setPackageFilter(null);
  };

  const detailed = viewMode === "detailed";
  const target = !detailed && selectedIds.size > 0
    ? downloads.find((d) => d.id === focusedId && selectedIds.has(d.id)) ?? downloads.find((d) => selectedIds.has(d.id))
    : undefined;
  const expanded = useViewPreferences((s) => !!target && s.openDetails.includes(target.id));
  const inspectorShown = detailed ? inspectorVisible : expanded;
  const inspectorTitle = detailed
    ? t(inspectorShown ? "inspector.close" : "inspector.open")
    : target
      ? t(expanded ? "downloadItem.details.hide" : "downloadItem.details.show") + " · " + target.filename
      : t("inspector.empty");

  const [headerRef, width] = useElementWidth();
  const [searchFocused, setSearchFocused] = useState(false);
  const blurTimer = useRef<number | undefined>(undefined);
  const compact = width !== null && width < COMPACT_WIDTH;
  const searchOpen = !compact || searchFocused || searchQuery !== "";
  const searchTakesOver = searchOpen && width !== null && width < TIGHT_WIDTH;

  const SORT_OPTIONS: { value: SortField; label: string }[] = [
    { value: "manual", label: t("sort.manual") },
    { value: "date", label: t("sort.date") },
    { value: "name", label: t("sort.name") },
    { value: "size", label: t("sort.size") },
    { value: "progress", label: t("sort.progress") },
    { value: "status", label: t("sort.status") },
  ];

  return (
    <div ref={headerRef} className="flex min-w-0 items-center gap-x-3 max-[900px]:gap-x-1.5 px-1.5 pb-1.5 pt-2">
      <SidebarToggleButton />
      <h1 className={cn("min-w-0 truncate text-xl font-semibold tracking-tight", searchTakesOver && "sr-only")} title={title}>
        {title}
      </h1>

      {/* Fixed width, so the header doesn't shift as counts or languages change */}
      <Select value={filter} onValueChange={(v) => setFilter(v as DownloadFilter)}>
        <SelectTrigger
          className={cn(
            "h-8 shrink-0 rounded-lg bg-card text-[13px] [&>span]:w-full",
            compact ? "w-32" : "w-48",
            searchTakesOver && "hidden"
          )}
          aria-label={t("workspace.statusFilter")}
        >
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {STATUS_OPTIONS.map(({ value, labelKey }) => (
            <SelectItem key={value} value={value} className="text-[13px] [&>span:last-child]:flex-1">
              <span className="flex w-full items-center justify-between gap-4">
                <span className="truncate">{t(labelKey)}</span>
                <span className="tabular-nums text-muted-foreground">{counts[value]}</span>
              </span>
            </SelectItem>
          ))}
        </SelectContent>
      </Select>

      {/* Always present (disabled when there is nothing to clear) so the header doesn't shift */}
      <Button
        variant="outline"
        size="icon"
        className={cn("h-8 w-8 shrink-0 rounded-lg bg-card", searchTakesOver && "hidden")}
        onClick={clearFilters}
        disabled={!hasFilters}
        title={t("workspace.clearFilters")}
        aria-label={t("workspace.clearFilters")}
      >
        <FilterRemove className="h-4 w-4" />
      </Button>

      <div className={cn("ms-auto flex shrink-0 items-center gap-2", searchTakesOver && "min-w-0 flex-1")}>
        {/* Closed, the box is a 32 px button made of the input itself, so a click, Tab and Ctrl+F all open it */}
        <div
          className={cn(
            "relative",
            compact && searchFocused && "transition-[width] duration-150",
            searchTakesOver ? "min-w-0 flex-1" : !searchOpen ? "w-8" : compact ? "w-52" : "w-64"
          )}
          title={searchOpen ? undefined : t("common.searchPlaceholder")}
        >
          <Search
            className={cn(
              "pointer-events-none absolute top-1/2 h-4 w-4 -translate-y-1/2",
              searchOpen ? "start-2.5 text-muted-foreground" : "start-2 text-foreground"
            )}
          />
          <Input
            id="workspace-search"
            aria-label={t("common.searchPlaceholder")}
            aria-keyshortcuts="Control+F"
            placeholder={t("common.searchPlaceholder")}
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            onFocus={() => {
              window.clearTimeout(blurTimer.current);
              setSearchFocused(true);
            }}
            // Close a moment later, so a click on a neighbouring button lands before things move.
            onBlur={() => {
              blurTimer.current = window.setTimeout(() => setSearchFocused(false), 150);
            }}
            onKeyDown={(e) => {
              if (e.key !== "Escape") return;
              setSearchQuery("");
              e.currentTarget.blur();
            }}
            className={cn(
              "h-8 rounded-lg bg-card text-[13px]",
              searchOpen ? "ps-8 pe-7" : "cursor-pointer px-0 text-transparent placeholder:text-transparent hover:bg-accent"
            )}
          />
          {searchQuery && (
            <button
              type="button"
              className="absolute end-1.5 top-1/2 -translate-y-1/2 rounded p-0.5 text-muted-foreground hover:text-foreground"
              onClick={() => setSearchQuery("")}
              aria-label={t("common.clear")}
            >
              <X className="h-3.5 w-3.5" />
            </button>
          )}
        </div>

        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="outline" size="icon" className="h-8 w-8 shrink-0 rounded-lg" title={t("workspace.viewOptions")} aria-label={t("workspace.viewOptions")}>
              <SlidersHorizontal className="h-4 w-4" />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" className="w-56">
            <DropdownMenuLabel className="text-xs text-muted-foreground">{t("workspace.sortBy")}</DropdownMenuLabel>
            <DropdownMenuRadioGroup value={sortBy} onValueChange={(v) => setSortBy(v as SortField)}>
              {SORT_OPTIONS.map(({ value, label }) => (
                <DropdownMenuRadioItem key={value} value={value} onSelect={(e) => e.preventDefault()}>
                  {label}
                </DropdownMenuRadioItem>
              ))}
            </DropdownMenuRadioGroup>
            <DropdownMenuCheckboxItem
              checked={sortOrder === "desc"}
              onCheckedChange={(c) => setSortOrder(c ? "desc" : "asc")}
              onSelect={(e) => e.preventDefault()}
            >
              {sortOrder === "asc" ? <SortAsc className="me-2 h-4 w-4" /> : <SortDesc className="me-2 h-4 w-4" />}
              {t("sort.descending")}
            </DropdownMenuCheckboxItem>
            {viewMode === "detailed" && (
              <>
                <DropdownMenuSeparator />
                <DropdownMenuCheckboxItem checked={groupByPackage} onCheckedChange={(c) => setGroupByPackage(!!c)}>
                  {t("packages.groupByPackage")}
                </DropdownMenuCheckboxItem>
              </>
            )}
          </DropdownMenuContent>
        </DropdownMenu>

        <ToggleGroup
          type="single"
          value={viewMode}
          onValueChange={(v) => v && setViewMode(v as ViewMode)}
          className="shrink-0 gap-0.5 rounded-lg border bg-card p-0.5"
          aria-label={t("detailedView.viewMode")}
        >
          <ToggleGroupItem value="list" className="h-7 w-8 rounded-md p-0 data-[state=on]:bg-selected data-[state=on]:text-flow-foreground" title={t("detailedView.list")} aria-label={t("detailedView.list")}>
            <LayoutList className="h-4 w-4" />
          </ToggleGroupItem>
          <ToggleGroupItem value="detailed" className="h-7 w-8 rounded-md p-0 data-[state=on]:bg-selected data-[state=on]:text-flow-foreground" title={t("detailedView.detailed")} aria-label={t("detailedView.detailed")}>
            <Table2 className="h-4 w-4" />
          </ToggleGroupItem>
        </ToggleGroup>

        <span className="shrink-0" title={inspectorTitle}>
          <Button
            variant={inspectorShown ? "default" : "outline"}
            size="icon"
            className="h-8 w-8 rounded-lg"
            id="workspace-details"
            onClick={() => {
              if (detailed) setInspectorOpen(!inspectorShown);
              else if (target) useViewPreferences.getState().toggleDetails(target.id);
            }}
            disabled={!detailed && !target}
            aria-pressed={inspectorShown}
            aria-label={inspectorTitle}
          >
            <PanelRight className="h-4 w-4" />
          </Button>
        </span>
      </div>
    </div>
  );
}
