import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { toast } from "sonner";
import i18n from "@/i18n";
import { getDefaultBasePath } from "@/lib/download-path";
import { useQueueStore } from "@/stores/queues";
import type { Download } from "@/types";

const DEFAULT_QUEUE_ID = "00000000-0000-0000-0000-000000000000";

/**
 * Add → Import Metalink… (DL-019): pick a .meta4/.metalink file and add its
 * files, with their mirrors and checksums, to the default folder and the
 * selected queue. They start right away.
 */
export async function importMetalinkFile(): Promise<void> {
  const isTauri = (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;
  if (!isTauri) {
    toast.info(i18n.t("toasts.browseDesktopOnly"));
    return;
  }
  const path = await open({
    multiple: false,
    directory: false,
    filters: [{ name: "Metalink", extensions: ["meta4", "metalink"] }],
  });
  if (!path || Array.isArray(path)) return;
  try {
    const added = await invoke<Download[]>("import_metalink", {
      path,
      destination: await getDefaultBasePath(),
      queue_id: useQueueStore.getState().selectedQueueId ?? DEFAULT_QUEUE_ID,
      start: true,
    });
    toast.success(i18n.t("metalink.imported", { count: added.length }));
  } catch (err) {
    toast.error(i18n.t("metalink.failed"), { description: String(err).replace(/^Error:\s*/, "") });
  }
}
