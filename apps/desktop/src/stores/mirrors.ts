import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import type { MirrorPatch, MirrorSet, MirrorStrategy, SourceActivity } from "@/types";

/**
 * Mirrors per download (issue #23). The backend owns the data: every command
 * returns the new set, and MirrorsChanged / MirrorActivity events keep this
 * store current for downloads changed elsewhere or running.
 */

const isTauri = () =>
  typeof window !== "undefined" &&
  (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

interface MirrorState {
  sets: Map<string, MirrorSet>;
  /** Live per-source numbers of running downloads. */
  activity: Map<string, SourceActivity[]>;
  setSet: (downloadId: string, set: MirrorSet) => void;
  setActivity: (downloadId: string, sources: SourceActivity[]) => void;
  load: (downloadId: string) => Promise<void>;
  add: (downloadId: string, urls: string[]) => Promise<void>;
  update: (downloadId: string, mirrorId: string, patch: MirrorPatch) => Promise<void>;
  remove: (downloadId: string, mirrorId: string) => Promise<void>;
  setStrategy: (downloadId: string, strategy: MirrorStrategy) => Promise<void>;
  test: (downloadId: string, mirrorId?: string) => Promise<void>;
}

export const useMirrorStore = create<MirrorState>((set, get) => {
  const run = async (downloadId: string, command: string, args: Record<string, unknown>) => {
    if (!isTauri()) return;
    const result = await invoke<MirrorSet>(command, args);
    get().setSet(downloadId, result);
  };
  return {
    sets: new Map(),
    activity: new Map(),
    setSet: (downloadId, mirrorSet) =>
      set((s) => {
        const sets = new Map(s.sets);
        sets.set(downloadId, mirrorSet);
        return { sets };
      }),
    setActivity: (downloadId, sources) =>
      set((s) => {
        const activity = new Map(s.activity);
        activity.set(downloadId, sources);
        return { activity };
      }),
    load: (downloadId) => run(downloadId, "get_mirrors", { download_id: downloadId }),
    add: (downloadId, urls) => run(downloadId, "add_mirrors", { download_id: downloadId, urls }),
    update: (downloadId, mirrorId, patch) => run(downloadId, "update_mirror", { mirror_id: mirrorId, patch }),
    remove: (downloadId, mirrorId) => run(downloadId, "remove_mirror", { mirror_id: mirrorId }),
    setStrategy: (downloadId, strategy) =>
      run(downloadId, "set_mirror_strategy", { download_id: downloadId, strategy }),
    test: (downloadId, mirrorId) =>
      run(downloadId, "test_mirrors", { download_id: downloadId, mirror_id: mirrorId ?? null }),
  };
});

/** Split pasted text into candidate URLs (one per line or space-separated). */
export function splitUrls(text: string): string[] {
  return text
    .split(/\s+/)
    .map((u) => u.trim())
    .filter((u) => /^https?:\/\//i.test(u));
}
