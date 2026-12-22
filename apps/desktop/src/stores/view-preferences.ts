import { create } from "zustand";
import { persist } from "zustand/middleware";

/**
 * Workspace view preferences (design.md §7, §16 "UIPreferences").
 * Persisted separately from download data so a reset of one never wipes the other.
 */

export type ViewMode = "list" | "detailed";
export type Density = "comfortable" | "compact";
export type InspectorTab = "package" | "download" | "mirrors" | "torrent" | "archive" | "activity";

export type ColumnId =
  | "name"
  | "status"
  | "size"
  | "progress"
  | "speed"
  | "eta"
  | "queue"
  | "category"
  | "priority"
  | "added";

export interface ColumnDef {
  id: ColumnId;
  /** i18n key for the header label. */
  labelKey: string;
  defaultWidth: number;
  minWidth: number;
  /** Name is always shown so a row is never unidentifiable. */
  hideable: boolean;
}

export const COLUMNS: ColumnDef[] = [
  { id: "name", labelKey: "detailedView.columns.name", defaultWidth: 260, minWidth: 160, hideable: false },
  { id: "size", labelKey: "detailedView.columns.size", defaultWidth: 90, minWidth: 70, hideable: true },
  { id: "progress", labelKey: "detailedView.columns.progress", defaultWidth: 190, minWidth: 100, hideable: true },
  { id: "speed", labelKey: "detailedView.columns.speed", defaultWidth: 96, minWidth: 70, hideable: true },
  { id: "eta", labelKey: "detailedView.columns.eta", defaultWidth: 90, minWidth: 60, hideable: true },
  { id: "status", labelKey: "detailedView.columns.status", defaultWidth: 128, minWidth: 90, hideable: true },
  { id: "queue", labelKey: "detailedView.columns.queue", defaultWidth: 120, minWidth: 80, hideable: true },
  { id: "category", labelKey: "detailedView.columns.category", defaultWidth: 120, minWidth: 80, hideable: true },
  { id: "priority", labelKey: "detailedView.columns.priority", defaultWidth: 110, minWidth: 90, hideable: true },
  { id: "added", labelKey: "detailedView.columns.added", defaultWidth: 140, minWidth: 90, hideable: true },
];

const DEFAULT_VISIBLE: ColumnId[] = ["name", "size", "progress", "speed", "eta", "status"];
/** The default before the redesign; a table still on it moves to the new one. */
const OLD_DEFAULT: ColumnId[] = ["name", "status", "size", "progress", "speed", "eta", "queue", "priority"];

interface ViewPreferencesState {
  viewMode: ViewMode;
  density: Density;
  visibleColumns: ColumnId[];
  columnWidths: Partial<Record<ColumnId, number>>;
  groupByPackage: boolean;
  createPackageSubfolder: boolean;
  /** "Remember" starts switched on in the archive password prompt. */
  saveArchivePasswords: boolean;
  /** Open the prompt when no saved password opens an archive. */
  askArchivePassword: boolean;
  /** Package ids whose children are collapsed (expanded is the default). */
  collapsedPackages: string[];
  /** Respect a manual close until the user reopens it (design.md §10). */
  inspectorPinned: boolean;
  inspectorOpen: boolean;
  /** Keep an explicitly opened panel visible for this session without changing the saved pin. */
  keepEmptyInspector: boolean;
  inspectorTab: InspectorTab;
  /** Page zoom, 0.5 to 2 (View → Zoom). */
  zoom: number;
  /** List view: opening one download's details closes the others. */
  singleDetails: boolean;
  /** List view: downloads whose details are open (not persisted). */
  openDetails: string[];

  setViewMode: (mode: ViewMode) => void;
  setDensity: (density: Density) => void;
  toggleColumn: (id: ColumnId) => void;
  setColumnWidth: (id: ColumnId, width: number) => void;
  resetColumns: () => void;
  setGroupByPackage: (on: boolean) => void;
  setCreatePackageSubfolder: (on: boolean) => void;
  setSaveArchivePasswords: (on: boolean) => void;
  setAskArchivePassword: (on: boolean) => void;
  togglePackageCollapsed: (id: string) => void;
  setInspectorPinned: (pinned: boolean) => void;
  setInspectorOpen: (open: boolean) => void;
  setInspectorTab: (tab: InspectorTab) => void;
  setZoom: (zoom: number) => void;
  setSingleDetails: (on: boolean) => void;
  toggleDetails: (id: string) => void;
}

export const useViewPreferences = create<ViewPreferencesState>()(
  persist(
    (set) => ({
      viewMode: "list",
      density: "comfortable",
      visibleColumns: DEFAULT_VISIBLE,
      columnWidths: {},
      groupByPackage: true,
      createPackageSubfolder: true,
      saveArchivePasswords: false,
      askArchivePassword: true,
      collapsedPackages: [],
      inspectorPinned: false,
      inspectorOpen: true,
      keepEmptyInspector: false,
      inspectorTab: "package",
      zoom: 1,
      singleDetails: true,
      openDetails: [],

      setViewMode: (viewMode) => set({ viewMode }),
      setDensity: (density) => set({ density }),
      toggleColumn: (id) =>
        set((state) => {
          const col = COLUMNS.find((c) => c.id === id);
          if (!col?.hideable) return state;
          const visible = state.visibleColumns.includes(id)
            ? state.visibleColumns.filter((c) => c !== id)
            : [...state.visibleColumns, id];
          // Keep canonical column order regardless of toggle order.
          return { visibleColumns: COLUMNS.map((c) => c.id).filter((c) => visible.includes(c)) };
        }),
      setColumnWidth: (id, width) =>
        set((state) => {
          const min = COLUMNS.find((c) => c.id === id)?.minWidth ?? 50;
          return { columnWidths: { ...state.columnWidths, [id]: Math.max(min, Math.round(width)) } };
        }),
      resetColumns: () => set({ visibleColumns: DEFAULT_VISIBLE, columnWidths: {} }),
      setGroupByPackage: (groupByPackage) => set({ groupByPackage }),
      setCreatePackageSubfolder: (createPackageSubfolder) => set({ createPackageSubfolder }),
      setSaveArchivePasswords: (saveArchivePasswords) => set({ saveArchivePasswords }),
      setAskArchivePassword: (askArchivePassword) => set({ askArchivePassword }),
      togglePackageCollapsed: (id) =>
        set((state) => ({
          collapsedPackages: state.collapsedPackages.includes(id)
            ? state.collapsedPackages.filter((p) => p !== id)
            : [...state.collapsedPackages, id],
        })),
      setInspectorPinned: (inspectorPinned) => set({ inspectorPinned, keepEmptyInspector: false }),
      setInspectorOpen: (inspectorOpen) => set({ inspectorOpen, keepEmptyInspector: inspectorOpen }),
      setInspectorTab: (inspectorTab) => set({ inspectorTab }),
      setZoom: (zoom) => set({ zoom: Math.min(2, Math.max(0.5, zoom)) }),
      setSingleDetails: (singleDetails) =>
        set((state) => ({
          singleDetails,
          // Turning it on leaves only the most recently opened panel open.
          openDetails: singleDetails ? state.openDetails.slice(-1) : state.openDetails,
        })),
      toggleDetails: (id) =>
        set((state) => {
          if (state.openDetails.includes(id)) return { openDetails: state.openDetails.filter((d) => d !== id) };
          return { openDetails: state.singleDetails ? [id] : [...state.openDetails, id] };
        }),
    }),
    {
      name: "dlman-view-preferences",
      version: 1,
      partialize: (s) => ({
        viewMode: s.viewMode,
        density: s.density,
        visibleColumns: s.visibleColumns,
        columnWidths: s.columnWidths,
        groupByPackage: s.groupByPackage,
        createPackageSubfolder: s.createPackageSubfolder,
        saveArchivePasswords: s.saveArchivePasswords,
        askArchivePassword: s.askArchivePassword,
        collapsedPackages: s.collapsedPackages,
        inspectorPinned: s.inspectorPinned,
        inspectorOpen: s.inspectorOpen,
        inspectorTab: s.inspectorTab,
        zoom: s.zoom,
        singleDetails: s.singleDetails,
      }),
      // Drop unknown column ids from older/newer builds so they can't break the table.
      merge: (persisted, current) => {
        const p = (persisted ?? {}) as Partial<ViewPreferencesState>;
        const known = new Set(COLUMNS.map((c) => c.id));
        const stored = p.visibleColumns ?? current.visibleColumns;
        const untouched = stored.length === OLD_DEFAULT.length && stored.every((c, i) => c === OLD_DEFAULT[i]);
        const visible = (untouched ? DEFAULT_VISIBLE : stored).filter((c) => known.has(c));
        // Keep the column order the table uses everywhere.
        visible.sort((a, b) => COLUMNS.findIndex((c) => c.id === a) - COLUMNS.findIndex((c) => c.id === b));
        return {
          ...current,
          ...p,
          visibleColumns: visible.includes("name") ? visible : ["name", ...visible],
        };
      },
    }
  )
);

export function getColumnWidth(widths: Partial<Record<ColumnId, number>>, id: ColumnId): number {
  return widths[id] ?? COLUMNS.find((c) => c.id === id)?.defaultWidth ?? 100;
}

/** The narrowest the name column gets before the table scrolls sideways. */
export const NAME_MIN_WIDTH = COLUMNS.find((c) => c.id === "name")?.minWidth ?? 160;

/**
 * The name column takes what is left: it grows into spare room and gives way,
 * down to NAME_MIN_WIDTH, when the inspector or a narrow window takes space.
 */
export function columnFlex(id: ColumnId): { flexGrow: number; flexShrink: number; minWidth: number } | undefined {
  return id === "name" ? { flexGrow: 1, flexShrink: 1, minWidth: NAME_MIN_WIDTH } : undefined;
}
