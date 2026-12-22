import { invoke } from "@tauri-apps/api/core";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { toast } from "sonner";
import i18n from "i18next";
import type { Download } from "@/types";

/**
 * Rename and Move to (relocate.rs). Finished downloads, and torrents in any
 * state: a torrent that is sharing goes on sharing from the new place.
 */
export function canRelocate(d: Download): boolean {
  return !!d.torrent || d.status === "completed";
}

/** A torrent with several files: Rename renames its folder. */
export function isTorrentFolder(d: Download): boolean {
  const files = d.torrent?.files ?? [];
  return files.length > 1 || files.some((f) => f.path.includes("/"));
}

/** Pick a folder and move the download there. */
export async function moveDownloadTo(d: Download): Promise<void> {
  let folder: string | string[] | null;
  try {
    folder = await openDialog({
      directory: true,
      multiple: false,
      defaultPath: d.destination,
      title: i18n.t("relocate.moveTitle", { name: d.filename }),
    });
  } catch (err) {
    console.error("Failed to open folder dialog:", err);
    return;
  }
  if (typeof folder !== "string" || folder === d.destination) return;
  try {
    await invoke("move_download_file", { id: d.id, new_destination: folder });
    toast.success(i18n.t(d.torrent?.seeding ? "relocate.movedSharing" : "relocate.moved", { name: d.filename }));
  } catch (err) {
    toast.error(i18n.t("relocate.moveFailed"), { description: String(err) });
  }
}

/** Rename; the list updates from the download-updated event. Throws the backend's message. */
export async function renameDownload(d: Download, name: string): Promise<void> {
  await invoke("rename_download", { id: d.id, name });
}
