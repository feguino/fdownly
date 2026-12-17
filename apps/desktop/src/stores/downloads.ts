import { invoke } from "@tauri-apps/api/core";
import { create } from "zustand";
import { persist } from "zustand/middleware";
import { useShallow } from "zustand/react/shallow";
import type { Download, DownloadStatus } from "@/types";

const isTauri = () =>
  typeof window !== "undefined" &&
  (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

interface DownloadWithProgress extends Download {
  speed?: number;
  eta?: number | null;
}

interface DownloadState {
  // State
  downloads: Map<string, DownloadWithProgress>;
  selectedIds: Set<string>;
  lastSelectedId: string | null;
  focusedId: string | null; // Currently focused download for keyboard navigation
  filter: DownloadFilter;
  searchQuery: string;
  sortBy: SortField;
  sortOrder: "asc" | "desc";

  // Actions
  addDownload: (download: Download) => void;
  removeDownload: (id: string) => void;
  updateDownload: (id: string, updates: Partial<Download>) => void;
  updateProgress: (
    id: string,
    downloaded: number,
    total: number | null,
    speed: number,
    eta: number | null
  ) => void;
  updateSegmentProgress: (
    id: string,
    segmentIndex: number,
    downloaded: number
  ) => void;
  updateStatus: (
    id: string,
    status: DownloadStatus,
    error: string | null
  ) => void;
  setSelected: (ids: string[]) => void;
  toggleSelected: (id: string, shiftKey?: boolean) => void;
  selectRange: (fromId: string, toId: string) => void;
  selectAll: (ids?: string[]) => void;
  clearSelection: () => void;
  setFocusedId: (id: string | null) => void;
  setFilter: (filter: DownloadFilter) => void;
  setSearchQuery: (query: string) => void;
  setSortBy: (field: SortField) => void;
  setSortOrder: (order: "asc" | "desc") => void;
  moveToQueue: (ids: string[], queue_id: string) => void;
  setDownloads: (downloads: Download[]) => void;
  clearAllDownloads: () => void;
}

export type DownloadFilter =
  | "all"
  | "active"
  | "seeding"
  | "completed"
  | "failed"
  | "queued"
  | "paused";

/** "manual" = persisted queue order; applied in MainContent (needs scheduling store). */
export type SortField = "name" | "size" | "progress" | "date" | "status" | "manual";

// ---------------------------------------------------------------------------
// Coalesced persistence (design.md §16: throttle high-frequency updates).
// In the app only the view (filter, sorting) is stored: the list lives in the
// app's database, and can hold cookies that do not belong here.
// The latest state is written at most once per PERSIST_DELAY_MS, and flushed
// when the page is hidden or unloaded so nothing is lost on close.
// ---------------------------------------------------------------------------
const PERSIST_DELAY_MS = 1000;
let pendingPersist: { name: string; value: { state: Record<string, unknown> } & Record<string, unknown> } | null = null;
let persistTimer: ReturnType<typeof setTimeout> | null = null;
let lastPersisted: string | null = null;

function flushPersist() {
  if (persistTimer) clearTimeout(persistTimer);
  persistTimer = null;
  if (!pendingPersist) return;
  const { name, value } = pendingPersist;
  pendingPersist = null;
  const state = value.state as { downloads?: Map<string, unknown>; selectedIds?: Set<string> };
  const serialized = {
    ...value,
    state: {
      ...value.state,
      // Convert Map to array of entries
      downloads: Array.from(state.downloads?.entries() ?? []),
      // Convert Set to array
      selectedIds: Array.from(state.selectedIds ?? []),
    },
  };
  try {
    const text = JSON.stringify(serialized);
    // Progress changes nothing that is stored.
    if (text === lastPersisted) return;
    localStorage.setItem(name, text);
    lastPersisted = text;
  } catch (err) {
    console.error("Failed to persist downloads:", err);
  }
}

function schedulePersist(name: string, value: unknown) {
  pendingPersist = { name, value: value as { state: Record<string, unknown> } & Record<string, unknown> };
  if (!persistTimer) persistTimer = setTimeout(flushPersist, PERSIST_DELAY_MS);
}

if (typeof window !== "undefined") {
  window.addEventListener("pagehide", flushPersist);
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") flushPersist();
  });
}

export const useDownloadStore = create<DownloadState>()(
  persist(
    (set, get) => ({
      // Initial state
      downloads: new Map(),
      selectedIds: new Set(),
      lastSelectedId: null,
      focusedId: null,
      filter: "all",
      searchQuery: "",
      sortBy: "date",
      sortOrder: "desc",

      // Actions
      addDownload: (download) =>
        set((state) => {
          const downloads = new Map(state.downloads);
          downloads.set(download.id, download);
          return { downloads };
        }),

      removeDownload: (id) =>
        set((state) => {
          const downloads = new Map(state.downloads);
          downloads.delete(id);
          const selectedIds = new Set(state.selectedIds);
          selectedIds.delete(id);
          return { downloads, selectedIds };
        }),

      updateDownload: (id, updates) =>
        set((state) => {
          const downloads = new Map(state.downloads);
          const download = downloads.get(id);
          if (download) {
            downloads.set(id, { ...download, ...updates });
          }
          return { downloads };
        }),

      updateProgress: (id, downloaded, total, speed, eta) =>
        set((state) => {
          const downloads = new Map(state.downloads);
          const download = downloads.get(id);
          if (download) {
            downloads.set(id, {
              ...download,
              downloaded,
              speed,
              eta,
              // Update size from total if we got a value and don't have one yet (or it's different)
              size: total ?? download.size,
            });
          }
          return { downloads };
        }),

      updateSegmentProgress: (id, segmentIndex, downloaded) =>
        set((state) => {
          const downloads = new Map(state.downloads);
          const download = downloads.get(id);
          if (download && download.segments[segmentIndex]) {
            const segments = [...download.segments];
            segments[segmentIndex] = { ...segments[segmentIndex], downloaded };
            downloads.set(id, { ...download, segments });
          }
          return { downloads };
        }),

      updateStatus: (id, status, error) =>
        set((state) => {
          const downloads = new Map(state.downloads);
          const download = downloads.get(id);
          if (download) {
            // Reset speed and eta when download is not actively downloading
            const isActivelyDownloading = status === "downloading";
            downloads.set(id, {
              ...download,
              status,
              error,
              // Reset speed to 0 when not downloading
              speed: isActivelyDownloading ? download.speed : 0,
              eta: isActivelyDownloading ? download.eta : null,
              // When completed, set downloaded to size to ensure they match
              downloaded: status === "completed" ? (download.size ?? download.downloaded) : download.downloaded,
              completed_at:
                status === "completed" ? new Date().toISOString() : download.completed_at,
            });
          }
          return { downloads };
        }),

      setSelected: (ids) => set({ selectedIds: new Set(ids), lastSelectedId: ids[ids.length - 1] ?? null }),

      toggleSelected: (id, shiftKey = false) => {
        const state = get();
        
        // If shift is held and we have a last selected id, select range
        if (shiftKey && state.lastSelectedId && state.lastSelectedId !== id) {
          // Get sorted download IDs
          const sortedIds = selectFilteredDownloads(state).map(d => d.id);
          const fromIndex = sortedIds.indexOf(state.lastSelectedId);
          const toIndex = sortedIds.indexOf(id);
          
          if (fromIndex !== -1 && toIndex !== -1) {
            const start = Math.min(fromIndex, toIndex);
            const end = Math.max(fromIndex, toIndex);
            const rangeIds = sortedIds.slice(start, end + 1);
            
            const selectedIds = new Set(state.selectedIds);
            rangeIds.forEach(rangeId => selectedIds.add(rangeId));
            
            set({ selectedIds, lastSelectedId: id });
            return;
          }
        }
        
        // Normal toggle
        const selectedIds = new Set(state.selectedIds);
        if (selectedIds.has(id)) {
          selectedIds.delete(id);
        } else {
          selectedIds.add(id);
        }
        set({ selectedIds, lastSelectedId: id });
      },

      selectRange: (fromId, toId) => {
        const state = get();
        const sortedIds = selectFilteredDownloads(state).map(d => d.id);
        const fromIndex = sortedIds.indexOf(fromId);
        const toIndex = sortedIds.indexOf(toId);
        
        if (fromIndex === -1 || toIndex === -1) return;
        
        const start = Math.min(fromIndex, toIndex);
        const end = Math.max(fromIndex, toIndex);
        const rangeIds = sortedIds.slice(start, end + 1);
        
        const selectedIds = new Set(state.selectedIds);
        rangeIds.forEach(id => selectedIds.add(id));
        
        set({ selectedIds, lastSelectedId: toId });
      },

      selectAll: (ids) =>
        set((state) => ({
          selectedIds: new Set(ids ?? state.downloads.keys()),
        })),

      clearSelection: () => set({ selectedIds: new Set(), lastSelectedId: null, focusedId: null }),

      setFocusedId: (focusedId) => set({ focusedId }),

      setFilter: (filter) => set({ filter }),

      setSearchQuery: (searchQuery) => set({ searchQuery }),

      setSortBy: (sortBy) => set({ sortBy }),

      setSortOrder: (sortOrder) => set({ sortOrder }),

      moveToQueue: (ids, newQueueId) =>
        set((state) => {
          const downloads = new Map(state.downloads);
          for (const id of ids) {
            const download = downloads.get(id);
            if (download) {
              downloads.set(id, { ...download, queue_id: newQueueId });
            }
          }
          return { downloads };
        }),

      setDownloads: (downloadList) =>
        set(() => {
          const downloads = new Map<string, DownloadWithProgress>();
          for (const download of downloadList) {
            downloads.set(download.id, download);
          }
          return { downloads };
        }),
      
      // Clear all downloads (for dev mode reset)
      clearAllDownloads: () => 
        set(() => ({
          downloads: new Map(),
          selectedIds: new Set(),
          lastSelectedId: null,
          focusedId: null,
        })),
    }),
    {
      name: "dlman-downloads",
      // Custom storage to handle Map and Set serialization
      storage: {
        getItem: (name) => {
          const str = localStorage.getItem(name);
          if (!str) return null;
          try {
            const parsed = JSON.parse(str);
            // Convert downloads array back to Map
            if (parsed.state) {
              parsed.state.downloads = new Map(
                // Versions up to 1.13.0 stored the list in the app too.
                isTauri()
                  ? []
                  : Array.isArray(parsed.state.downloads)
                    ? parsed.state.downloads
                    : Object.entries(parsed.state.downloads ?? {})
              );
            }
            // Convert selectedIds array back to Set
            if (parsed.state?.selectedIds) {
              parsed.state.selectedIds = new Set(
                Array.isArray(parsed.state.selectedIds)
                  ? parsed.state.selectedIds
                  : []
              );
            }
            return parsed;
          } catch {
            return null;
          }
        },
        // Writes are coalesced: progress ticks change the store many times a
        // second, and serializing every download on each tick cost ~25 ms
        // per update at 10,000 records. See schedulePersist below.
        setItem: (name, value) => schedulePersist(name, value),
        removeItem: (name) => localStorage.removeItem(name),
      },
      // Only persist filter settings (and, outside the app, downloads), not selections
      partialize: (state) => ({
        downloads: isTauri() ? new Map() : state.downloads,
        filter: state.filter,
        sortBy: state.sortBy,
        sortOrder: state.sortOrder,
        searchQuery: "",
        selectedIds: new Set<string>(),
        lastSelectedId: null,
        focusedId: null,
        // Actions need to be included for type compatibility but won't be serialized
        addDownload: state.addDownload,
        removeDownload: state.removeDownload,
        updateDownload: state.updateDownload,
        updateProgress: state.updateProgress,
        updateSegmentProgress: state.updateSegmentProgress,
        updateStatus: state.updateStatus,
        setSelected: state.setSelected,
        toggleSelected: state.toggleSelected,
        selectRange: state.selectRange,
        selectAll: state.selectAll,
        clearSelection: state.clearSelection,
        setFocusedId: state.setFocusedId,
        setFilter: state.setFilter,
        setSearchQuery: state.setSearchQuery,
        setSortBy: state.setSortBy,
        setSortOrder: state.setSortOrder,
        moveToQueue: state.moveToQueue,
        setDownloads: state.setDownloads,
        clearAllDownloads: state.clearAllDownloads,
      }),
    }
  )
);

/** Fill the list from the app's database. */
export async function loadDownloadsFromBackend(): Promise<void> {
  if (!isTauri()) return;
  const saved = await invoke<Download[]>("get_downloads");
  // What arrived by event in the meantime is newer.
  const store = useDownloadStore.getState();
  store.setDownloads([...saved, ...store.downloads.values()]);
}

// Progress replaces only the affected rows. Reuse timestamps for unchanged rows
// and the sorted result across repeated reads of the same Zustand snapshot.
const createdTimes = new WeakMap<Download, number>();
function createdTime(download: Download) {
  const cached = createdTimes.get(download);
  if (cached !== undefined) return cached;
  const time = Date.parse(download.created_at);
  createdTimes.set(download, time);
  return time;
}

const filteredSnapshots = new WeakMap<DownloadState, DownloadWithProgress[]>();
export const selectFilteredDownloads = (state: DownloadState) => {
  const cached = filteredSnapshots.get(state);
  if (cached) return cached;
  let downloads = Array.from(state.downloads.values());

  // Apply filter
  if (state.filter !== "all") {
    downloads = downloads.filter((d) => {
      switch (state.filter) {
        case "active":
          return d.status === "downloading";
        case "seeding":
          return d.status === "completed" && !!d.torrent?.seeding;
        case "completed":
          return d.status === "completed";
        case "failed":
          return d.status === "failed";
        case "queued":
          return d.status === "queued" || d.status === "pending";
        case "paused":
          return d.status === "paused";
        default:
          return true;
      }
    });
  }

  // Apply search
  if (state.searchQuery) {
    const query = state.searchQuery.toLowerCase();
    downloads = downloads.filter(
      (d) =>
        d.filename.toLowerCase().includes(query) ||
        d.url.toLowerCase().includes(query)
    );
  }

  // Apply sort
  downloads.sort((a, b) => {
    let comparison = 0;
    switch (state.sortBy) {
      case "name":
        comparison = a.filename.localeCompare(b.filename);
        break;
      case "size":
        comparison = (a.size || 0) - (b.size || 0);
        break;
      case "progress":
        const progressA = a.size ? a.downloaded / a.size : 0;
        const progressB = b.size ? b.downloaded / b.size : 0;
        comparison = progressA - progressB;
        break;
      case "date":
        comparison = createdTime(a) - createdTime(b);
        break;
      case "status":
        comparison = a.status.localeCompare(b.status);
        break;
    }
    return state.sortOrder === "asc" ? comparison : -comparison;
  });

  filteredSnapshots.set(state, downloads);
  return downloads;
};

// Hook for getting filtered downloads with stable reference
export const useFilteredDownloads = () =>
  useDownloadStore(useShallow(selectFilteredDownloads));
