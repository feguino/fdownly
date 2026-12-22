import { archiveRefresh } from "@/lib/archive-refresh";
import { create } from "zustand";
import { invoke } from "@tauri-apps/api/core";
import { useDownloadStore } from "@/stores/downloads";
import { archiveStem, detectArchiveSets } from "@/lib/archive-detect";
import type { ArchiveSet, ConflictPolicy, ExtractionConflict, ExtractionPolicy, ExtractionTask } from "@/types";

/**
 * Archive sets, extraction tasks and policy (design.md §11). The backend is
 * the source of truth. Nothing here is persisted on the frontend, and
 * password values never enter this store: only `ArchiveSet.has_password`.
 */

const isTauri = () =>
  typeof window !== "undefined" &&
  (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

export type Workspace = "downloads" | "unpack" | "collector";

export const DEFAULT_EXTRACTION_POLICY: ExtractionPolicy = {
  auto_extract: false,
  destination_mode: "subfolder",
  custom_destination: null,
  conflict_policy: "rename",
};

interface ExtractionState {
  workspace: Workspace;
  sets: ArchiveSet[];
  /** download id → archive-set key */
  setByDownload: Map<string, string>;
  tasks: Map<string, ExtractionTask>;
  policy: ExtractionPolicy;
  scanning: boolean;

  setWorkspace: (w: Workspace) => void;
  /** Detect archive sets again (the "Rescan" action). */
  refreshSets: () => Promise<void>;
  loadFromBackend: () => Promise<void>;
  upsertTask: (task: ExtractionTask) => void;
  removeTask: (id: string) => void;
  extract: (key: string, force?: boolean) => Promise<ExtractionTask>;
  retry: (id: string) => Promise<void>;
  cancel: (id: string) => Promise<void>;
  /** Files a `needs_decision` task would write over. */
  getConflicts: (id: string) => Promise<ExtractionConflict[]>;
  /** One decision per conflict, in the order `getConflicts` returned them. */
  resolveConflicts: (id: string, decisions: ConflictPolicy[]) => Promise<void>;
  /** `remember` also keeps it in the OS credential store. */
  setPassword: (key: string, password: string | null, remember?: boolean) => Promise<void>;
  clear: (ids: string[]) => Promise<void>;
  setPolicy: (policy: ExtractionPolicy) => Promise<void>;
  previewDestination: (key: string) => Promise<string>;
}

/** Backend errors arrive as "Invalid operation: …"; keep only the message. */
export function extractionError(err: unknown): string {
  return String(err).replace(/^(Error: )?Invalid operation: /, "");
}

function indexSets(sets: ArchiveSet[]): Map<string, string> {
  const m = new Map<string, string>();
  for (const s of sets) for (const p of s.parts) if (p.download_id) m.set(p.download_id, s.key);
  return m;
}

// ---------------------------------------------------------------------------
// Browser-preview fallback: simulated worker. Passwords live only in this
// module variable for the page session.
// ---------------------------------------------------------------------------
const previewPasswords = new Map<string, string>();
const previewCancels = new Set<string>();
const PREVIEW_PASSWORD = "secret";

function previewDestination(set: ArchiveSet, policy: ExtractionPolicy): string {
  const sep = set.directory.includes("\\") ? "\\" : "/";
  const stem = archiveStem(set.name);
  switch (policy.destination_mode) {
    case "alongside":
      return set.directory;
    case "custom":
      return policy.custom_destination ? `${policy.custom_destination}${sep}${stem}` : `${set.directory}${sep}${stem}`;
    default:
      return `${set.directory}${sep}${stem}`;
  }
}

function runPreviewTask(id: string) {
  const store = useExtractionStore.getState;
  const update = (patch: Partial<ExtractionTask>) => {
    const t = store().tasks.get(id);
    if (t) store().upsertTask({ ...t, ...patch });
  };
  const task = store().tasks.get(id);
  if (!task || task.status !== "queued") return;
  const set = store().sets.find((s) => s.key === task.archive_key);
  const total = set?.parts.reduce((n, p) => n + (useDownloadStore.getState().downloads.get(p.download_id ?? "")?.size ?? 0), 0) || 50_000_000;
  // Names containing "secret" simulate an encrypted archive.
  if (/secret/i.test(task.name) && previewPasswords.get(task.archive_key) !== PREVIEW_PASSWORD) {
    const wrong = previewPasswords.has(task.archive_key);
    previewPasswords.delete(task.archive_key);
    update({
      status: "needs_password",
      finished_at: new Date().toISOString(),
      error: wrong
        ? "The password is wrong, or the encrypted archive is damaged."
        : "This archive is encrypted. Enter its password to extract it.",
    });
    void store().refreshSets();
    return;
  }
  update({ status: "extracting", started_at: new Date().toISOString(), total_bytes: total, total_entries: 12, error: null });
  let step = 0;
  const timer = setInterval(() => {
    step += 1;
    if (previewCancels.delete(id)) {
      clearInterval(timer);
      update({ status: "cancelled", finished_at: new Date().toISOString(), error: "Extraction was cancelled. No files were added to the destination." });
      return;
    }
    if (step >= 10) {
      clearInterval(timer);
      update({ status: "extracted", extracted_bytes: total, extracted_entries: 12, finished_at: new Date().toISOString() });
      return;
    }
    update({ extracted_bytes: Math.round((total * step) / 10), extracted_entries: Math.round((12 * step) / 10) });
  }, 400);
}

export const useExtractionStore = create<ExtractionState>()((set, get) => ({
  workspace: "downloads",
  sets: [],
  setByDownload: new Map(),
  tasks: new Map(),
  policy: DEFAULT_EXTRACTION_POLICY,
  scanning: false,

  setWorkspace: (workspace) => {
    const enteringUnpack = workspace === "unpack" && get().workspace !== workspace;
    set({ workspace });
    // Files copied beside a download do not emit download-store events.
    if (enteringUnpack) void get().refreshSets().catch((err) => console.error("Archive scan failed", err));
  },

  refreshSets: archiveRefresh(
    async () => {
      if (isTauri()) return invoke<ArchiveSet[]>("get_archive_sets");
      return detectArchiveSets(Array.from(useDownloadStore.getState().downloads.values())).map((s) => ({
        ...s,
        has_password: previewPasswords.has(s.key),
      }));
    },
    (sets) => set({ sets, setByDownload: indexSets(sets) }),
    (scanning) => set({ scanning })
  ),

  loadFromBackend: async () => {
    if (isTauri()) {
      const [tasks, policy] = await Promise.all([
        invoke<ExtractionTask[]>("get_extraction_tasks"),
        invoke<ExtractionPolicy>("get_extraction_policy"),
      ]);
      set({ tasks: new Map(tasks.map((t) => [t.id, t])), policy });
    }
    await get().refreshSets();
  },

  upsertTask: (task) => {
    const tasks = new Map(get().tasks);
    tasks.set(task.id, task);
    set({ tasks });
  },

  removeTask: (id) => {
    const tasks = new Map(get().tasks);
    tasks.delete(id);
    set({ tasks });
  },

  extract: async (key, force = false) => {
    if (isTauri()) {
      const task = await invoke<ExtractionTask>("extract_archive", { archive_key: key, force });
      get().upsertTask(task);
      return task;
    }
    const s = get().sets.find((x) => x.key === key);
    if (!s) throw new Error("Archive not found. Rescan and try again.");
    if (s.state === "unsupported") throw new Error("This archive type cannot be extracted yet.");
    if (s.state !== "ready") throw new Error("Some parts are missing or still downloading.");
    const existing = Array.from(get().tasks.values()).filter((t) => t.archive_key === key);
    if (existing.some((t) => t.status === "queued" || t.status === "extracting"))
      throw new Error("This archive is already being extracted.");
    if (!force && existing.some((t) => t.status === "extracted")) throw new Error("This archive was already extracted.");
    const task: ExtractionTask = {
      id: crypto.randomUUID(),
      archive_key: key,
      name: s.name,
      format: s.format,
      package_id: null,
      part_paths: s.parts.map((p) => p.path),
      destination: previewDestination(s, get().policy),
      conflict_policy: get().policy.conflict_policy,
      status: "queued",
      total_bytes: null,
      extracted_bytes: 0,
      total_entries: null,
      extracted_entries: 0,
      skipped_entries: 0,
      error: null,
      created_at: new Date().toISOString(),
      started_at: null,
      finished_at: null,
    };
    get().upsertTask(task);
    setTimeout(() => runPreviewTask(task.id), 300);
    return task;
  },

  retry: async (id) => {
    if (isTauri()) {
      get().upsertTask(await invoke<ExtractionTask>("retry_extraction", { task_id: id }));
      return;
    }
    const t = get().tasks.get(id);
    if (!t) return;
    get().upsertTask({
      ...t,
      status: "queued",
      error: null,
      extracted_bytes: 0,
      extracted_entries: 0,
      skipped_entries: 0,
      started_at: null,
      finished_at: null,
    });
    setTimeout(() => runPreviewTask(id), 300);
  },

  cancel: async (id) => {
    if (isTauri()) {
      get().upsertTask(await invoke<ExtractionTask>("cancel_extraction", { task_id: id }));
      return;
    }
    const t = get().tasks.get(id);
    if (t?.status === "queued") get().upsertTask({ ...t, status: "cancelled", finished_at: new Date().toISOString() });
    else if (t?.status === "extracting") previewCancels.add(id);
  },

  getConflicts: async (id) => (isTauri() ? invoke<ExtractionConflict[]>("get_extraction_conflicts", { task_id: id }) : []),

  resolveConflicts: async (id, decisions) => {
    if (isTauri()) await invoke("resolve_extraction_conflicts", { task_id: id, decisions });
  },

  setPassword: async (key, password, remember = false) => {
    if (isTauri()) {
      await invoke("set_archive_password", { archive_key: key, password, remember });
    } else {
      if (password) previewPasswords.set(key, password);
      else previewPasswords.delete(key);
      // Mirrors the backend: providing a password re-queues a waiting task.
      if (password) {
        for (const t of get().tasks.values()) {
          // eslint-disable-next-line no-await-in-loop
          if (t.archive_key === key && t.status === "needs_password") await get().retry(t.id);
        }
      }
    }
    const sets = get().sets.map((s) => (s.key === key ? { ...s, has_password: !!password } : s));
    set({ sets });
  },

  clear: async (ids) => {
    const removed = isTauri()
      ? await invoke<string[]>("clear_extraction_tasks", { task_ids: ids })
      : ids.filter((id) => {
          const s = get().tasks.get(id)?.status;
          return s !== undefined && s !== "queued" && s !== "extracting";
        });
    const tasks = new Map(get().tasks);
    for (const id of removed) tasks.delete(id);
    set({ tasks });
  },

  setPolicy: async (policy) => {
    const saved = isTauri() ? await invoke<ExtractionPolicy>("set_extraction_policy", { policy }) : policy;
    set({ policy: saved });
  },

  previewDestination: async (key) => {
    if (isTauri()) return invoke<string>("preview_extract_destination", { archive_key: key });
    const s = get().sets.find((x) => x.key === key);
    return s ? previewDestination(s, get().policy) : "";
  },
}));

/** Sidebar download filters call this so choosing one leaves the Unpack Tasks view. */
export function showDownloadsWorkspace() {
  useExtractionStore.getState().setWorkspace("downloads");
}

/** Tasks for one archive set, newest first. */
export function tasksForSet(tasks: Map<string, ExtractionTask>, key: string): ExtractionTask[] {
  return Array.from(tasks.values())
    .filter((t) => t.archive_key === key)
    .sort((a, b) => b.created_at.localeCompare(a.created_at));
}

const ARCHIVE_NAME =
  /\.(rar|7z|zip|r\d{2,}|z\d{2,}|\d{3,}|tar|tgz|tbz2?|txz|tzst|gz|bz2|xz|zst)$|\.(tar|tgz|tbz2?|txz|tzst|gz|bz2|xz|zst)\.(\d{2}|[a-z]{2})$/i;

/**
 * Re-detect archive sets when an archive-like download is added, removed,
 * renamed, moved or changes status. Progress ticks do not trigger a rescan, and the
 * check compares objects by reference so large lists stay cheap.
 */
export function watchDownloadsForArchives(): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const relevant = (a: { filename: string; status: string; destination: string } | undefined, b: { filename: string; status: string; destination: string } | undefined) =>
    a?.filename !== b?.filename || a?.destination !== b?.destination || a?.status !== b?.status;
  const unsubscribe = useDownloadStore.subscribe((state, prev) => {
    if (state.downloads === prev.downloads) return;
    let changed = state.downloads.size !== prev.downloads.size;
    if (!changed) {
      for (const [id, d] of state.downloads) {
        const p = prev.downloads.get(id);
        if (p === d) continue;
        if (relevant(p, d) && (ARCHIVE_NAME.test(d.filename) || (p && ARCHIVE_NAME.test(p.filename)))) {
          changed = true;
          break;
        }
      }
    }
    if (!changed) return;
    clearTimeout(timer);
    timer = setTimeout(() => void useExtractionStore.getState().refreshSets(), 400);
  });
  return () => {
    clearTimeout(timer);
    unsubscribe();
  };
}
