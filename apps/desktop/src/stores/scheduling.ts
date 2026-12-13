import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type { DownloadScheduling, Priority } from "@/types";

/**
 * Priority and manual order per download (design.md §9). Backend is the
 * source of truth; a local fallback keeps the browser preview usable.
 */

const isTauri = () =>
  typeof window !== "undefined" &&
  (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

interface SchedulingState {
  meta: Map<string, DownloadScheduling>;
  setAll: (list: DownloadScheduling[]) => void;
  loadFromBackend: () => Promise<void>;
  setPriority: (ids: string[], priority: Priority) => Promise<void>;
  /** Persist the complete order of one queue (every download in it, once). */
  reorderQueue: (queueId: string, orderedIds: string[]) => Promise<void>;
}

export const useSchedulingStore = create<SchedulingState>()((set, get) => ({
  meta: new Map(),

  setAll: (list) => set({ meta: new Map(list.map((m) => [m.download_id, m])) }),

  loadFromBackend: async () => {
    if (!isTauri()) return;
    get().setAll(await invoke<DownloadScheduling[]>("get_scheduling"));
  },

  setPriority: async (ids, priority) => {
    if (isTauri()) {
      get().setAll(await invoke<DownloadScheduling[]>("set_download_priority", { download_ids: ids, priority }));
      return;
    }
    const meta = new Map(get().meta);
    for (const id of ids) meta.set(id, { download_id: id, rank: meta.get(id)?.rank ?? null, priority });
    set({ meta });
  },

  reorderQueue: async (queueId, orderedIds) => {
    if (isTauri()) {
      get().setAll(
        await invoke<DownloadScheduling[]>("reorder_queue", { queue_id: queueId, ordered_ids: orderedIds })
      );
      return;
    }
    const meta = new Map(get().meta);
    orderedIds.forEach((id, rank) =>
      meta.set(id, { download_id: id, priority: meta.get(id)?.priority ?? "normal", rank })
    );
    set({ meta });
  },
}));

export function priorityOf(meta: Map<string, DownloadScheduling>, id: string): Priority {
  return meta.get(id)?.priority ?? "normal";
}

export async function loadSchedulingFromBackend(): Promise<void> {
  await useSchedulingStore.getState().loadFromBackend();
}
