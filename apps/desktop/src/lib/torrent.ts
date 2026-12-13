// Torrent intake: magnet links in pasted text and .torrent files from disk.
// Both open AddTorrentDialog, which reads the torrent and lists its files.

import { toast } from "sonner";
import i18n from "@/i18n";
import { useUIStore } from "@/stores/ui";

const MAGNET = /magnet:\?[^\s"'<>]+/i;

/** The first magnet link in some text, if any. */
export function findMagnet(text: string | null | undefined): string | null {
  if (!text) return null;
  const match = text.match(MAGNET);
  return match ? match[0] : null;
}

export function isMagnet(value: string): boolean {
  return /^magnet:\?/i.test(value.trim());
}

/** Open AddTorrentDialog for a magnet link found in `text`; true if one was. */
export function openMagnetIn(text: string | null | undefined): boolean {
  const magnet = findMagnet(text);
  if (!magnet) return false;
  useUIStore.getState().openTorrent({ magnet });
  return true;
}

interface IncomingTorrent {
  magnet?: string;
  filePath?: string;
}

/**
 * Open Add Torrent for magnet links and .torrent files handed to FDownly by
 * the OS (opening a link or file) or the browser extension. Returns a
 * function that stops listening.
 */
export async function startTorrentIntake(): Promise<() => void> {
  const { listen } = await import("@tauri-apps/api/event");
  const { invoke } = await import("@tauri-apps/api/core");
  const open = (r: IncomingTorrent) => {
    if (r.magnet || r.filePath) useUIStore.getState().openTorrent({ magnet: r.magnet, filePath: r.filePath });
  };
  const unlisten = await listen<IncomingTorrent>("open-torrent", (e) => open(e.payload));
  // Ones that arrived while the window was loading (e.g. FDownly was started
  // by double-clicking a .torrent file).
  (await invoke<IncomingTorrent[]>("take_pending_torrent_requests")).forEach(open);
  return unlisten;
}

/** File ▸ Open Torrent File: pick a .torrent file and show its contents. */
export async function openTorrentFile(): Promise<void> {
  if (!(window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__) {
    toast.error(i18n.t("toasts.browseDesktopOnly"));
    return;
  }
  const { open } = await import("@tauri-apps/plugin-dialog");
  const filePath = await open({
    filters: [{ name: i18n.t("torrent.fileFilter"), extensions: ["torrent"] }],
    multiple: false,
  });
  if (typeof filePath === "string") useUIStore.getState().openTorrent({ filePath });
}
