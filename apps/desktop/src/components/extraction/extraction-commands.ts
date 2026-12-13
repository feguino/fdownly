import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import i18n from "i18next";
import { useExtractionStore, extractionError, tasksForSet } from "@/stores/extraction";
import { useUIStore } from "@/stores/ui";
import { openArchivePasswordDialog } from "@/components/dialogs/ArchivePasswordDialog";
import { extractBlocker } from "./unpack-model";
import type { ArchiveSet, ExtractionTask } from "@/types";

/** Shared extraction actions for the inspector, Unpack Tasks view and menus. */

const t = (key: string, opts?: Record<string, unknown>) => i18n.t(key, opts);
const store = () => useExtractionStore.getState();
const isTauri = () =>
  typeof window !== "undefined" &&
  (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

async function run(action: () => Promise<unknown>) {
  try {
    await action();
  } catch (err) {
    toast.error(extractionError(err));
  }
}

/** Extract a ready set. Asks first if it was already extracted (§11.5: avoid duplicates). */
export function extractSet(set: ArchiveSet) {
  const extracted = Array.from(store().tasks.values()).some(
    (task) => task.archive_key === set.key && task.status === "extracted"
  );
  if (!extracted) {
    void run(async () => {
      await store().extract(set.key);
      toast.success(t("extraction.toasts.queued", { name: set.name }));
    });
    return;
  }
  useUIStore.getState().openConfirmDialog({
    title: t("extraction.confirmAgain.title", { name: set.name }),
    description: t("extraction.confirmAgain.description"),
    confirmLabel: t("extraction.actions.extractAgain"),
    cancelLabel: t("common.cancel"),
    onConfirm: () => run(() => store().extract(set.key, true)),
  });
}

export const retryTask = (task: ExtractionTask) => run(() => store().retry(task.id));
export const cancelTask = (task: ExtractionTask) => run(() => store().cancel(task.id));

export function changePassword(key: string, name: string) {
  openArchivePasswordDialog(key, name);
}

export const forgetPassword = (key: string) =>
  run(async () => {
    await store().setPassword(key, null);
    toast.success(t("extraction.password.forgotten"));
  });

export async function openFolder(path: string) {
  if (!isTauri()) {
    toast.info(t("toasts.openFolderDesktopOnly"));
    return;
  }
  try {
    await invoke("open_folder", { path });
  } catch {
    toast.error(t("toasts.openFolderFailed"));
  }
}

/** Remove finished records (files are never touched). */
export const clearTasks = (ids: string[]) => run(() => store().clear(ids));

/** Archive sets among `downloadIds` that can be extracted now (deduplicated, not yet extracted). */
export function extractableSets(downloadIds: string[]): ArchiveSet[] {
  const { setByDownload, sets, tasks } = store();
  const keys = new Set(downloadIds.map((id) => setByDownload.get(id)).filter((k): k is string => !!k));
  return sets.filter((s) => {
    if (!keys.has(s.key)) return false;
    const latest = tasksForSet(tasks, s.key)[0];
    return extractBlocker(s, latest, t) === null && latest?.status !== "extracted";
  });
}

/** Queue every extractable set for these downloads (design.md §12.2/§12.3), reporting partial failures. */
export async function extractAllFor(downloadIds: string[]) {
  const sets = extractableSets(downloadIds);
  let queued = 0;
  const failed: string[] = [];
  for (const set of sets) {
    try {
      // eslint-disable-next-line no-await-in-loop
      await store().extract(set.key);
      queued++;
    } catch (err) {
      failed.push(`${set.name}: ${extractionError(err)}`);
    }
  }
  if (failed.length) toast.error(t("extraction.toasts.batchPartial", { queued, failed: failed.length }), { description: failed.join("; ") });
  else toast.success(t("extraction.toasts.batchQueued", { count: queued }));
}
