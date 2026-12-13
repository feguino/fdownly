import { create } from "zustand";
import { persist } from "zustand/middleware";
import type { LinkInfo } from "@/types";
import { urlKey } from "@/lib/add-preflight";

/**
 * Link Collector (DL-009): links staged before they become downloads. They
 * come from the batch dialog (browser, paste, drop), the clipboard watcher
 * (DL-011) and imported files (DL-010). Kept on this computer only
 * (localStorage); nothing here is sent anywhere until the user adds links.
 */

/** dialog = the Add dialog for several links (browser, paste, drop). */
export type LinkSource = "dialog" | "clipboard" | "import" | "paste";
export type ProbeState = "pending" | "checking" | "ok" | "error";

export interface CollectedLink {
  id: string;
  url: string;
  source: LinkSource;
  addedAt: number;
  checked: boolean;
  /** Name the download will get: probed, or edited by the user. */
  filename: string;
  filenameEdited: boolean;
  size: number | null;
  contentType: string | null;
  finalUrl: string | null;
  resumable: boolean | null;
  probe: ProbeState;
  error: string | null;
}

/** At most this many links are kept; the oldest go first. */
export const MAX_LINKS = 5000;
const MAX_URL_LENGTH = 8192;

/** http(s) or ftp, parseable, with a host. Returns the trimmed URL. */
export function validLinkUrl(raw: string): string | null {
  const url = raw.trim();
  if (!url || url.length > MAX_URL_LENGTH) return null;
  try {
    const u = new URL(url);
    if (!["http:", "https:", "ftp:"].includes(u.protocol) || !u.hostname) return null;
    return url;
  } catch {
    return null;
  }
}

export function filenameFromUrl(url: string): string {
  try {
    const last = new URL(url).pathname.split("/").filter(Boolean).pop();
    return last ? decodeURIComponent(last) : "download";
  } catch {
    return "download";
  }
}

export function isHtmlLink(link: Pick<CollectedLink, "url" | "contentType">): boolean {
  if (link.contentType?.toLowerCase().includes("text/html")) return true;
  const path = (() => {
    try {
      return new URL(link.url).pathname.toLowerCase();
    } catch {
      return link.url.toLowerCase();
    }
  })();
  return path.endsWith("/") || path.endsWith(".html") || path.endsWith(".htm");
}

export interface AddResult {
  added: number;
  /** Already in the collector (same URL without its fragment). */
  duplicates: number;
  invalid: number;
}

interface LinkCollectorState {
  links: CollectedLink[];
  /** Watch the clipboard for file links (DL-011). Off by default. */
  watchClipboard: boolean;

  addUrls: (urls: string[], source: LinkSource) => AddResult;
  remove: (ids: string[]) => void;
  clear: () => void;
  setChecked: (ids: string[], checked: boolean) => void;
  rename: (id: string, filename: string) => void;
  applyProbe: (id: string, info: LinkInfo | null, error: string | null) => void;
  setProbing: (ids: string[]) => void;
  setWatchClipboard: (on: boolean) => void;
}

export const useLinkCollector = create<LinkCollectorState>()(
  persist(
    (set, get) => ({
      links: [],
      watchClipboard: false,

      addUrls: (urls, source) => {
        const existing = new Set(get().links.map((l) => urlKey(l.url)));
        const fresh: CollectedLink[] = [];
        let duplicates = 0;
        let invalid = 0;
        for (const raw of urls) {
          const url = validLinkUrl(raw);
          if (!url) {
            invalid++;
            continue;
          }
          const key = urlKey(url);
          if (existing.has(key)) {
            duplicates++;
            continue;
          }
          existing.add(key);
          fresh.push({
            id: crypto.randomUUID(),
            url,
            source,
            addedAt: Date.now(),
            checked: true,
            filename: filenameFromUrl(url),
            filenameEdited: false,
            size: null,
            contentType: null,
            finalUrl: null,
            resumable: null,
            probe: "pending",
            error: null,
          });
        }
        if (fresh.length > 0) {
          set((s) => ({ links: [...s.links, ...fresh].slice(-MAX_LINKS) }));
        }
        return { added: fresh.length, duplicates, invalid };
      },

      remove: (ids) => {
        const drop = new Set(ids);
        set((s) => ({ links: s.links.filter((l) => !drop.has(l.id)) }));
      },

      clear: () => set({ links: [] }),

      setChecked: (ids, checked) => {
        const ids_ = new Set(ids);
        set((s) => ({ links: s.links.map((l) => (ids_.has(l.id) ? { ...l, checked } : l)) }));
      },

      rename: (id, filename) =>
        set((s) => ({
          links: s.links.map((l) => (l.id === id ? { ...l, filename, filenameEdited: filename.trim() !== "" } : l)),
        })),

      setProbing: (ids) => {
        const ids_ = new Set(ids);
        set((s) => ({
          links: s.links.map((l) => (ids_.has(l.id) ? { ...l, probe: "checking", error: null } : l)),
        }));
      },

      applyProbe: (id, info, error) =>
        set((s) => ({
          links: s.links.map((l) => {
            if (l.id !== id) return l;
            if (error || !info || info.error) {
              return { ...l, probe: "error", error: error ?? info?.error ?? "Unknown error" };
            }
            const page = isHtmlLink({ url: l.url, contentType: info.content_type });
            return {
              ...l,
              // A web page is rarely what the user meant to download.
              checked: page && l.probe !== "ok" ? false : l.checked,
              probe: "ok",
              error: null,
              filename: l.filenameEdited ? l.filename : info.filename || l.filename,
              size: info.size,
              contentType: info.content_type,
              finalUrl: info.final_url,
              resumable: info.resumable,
            };
          }),
        })),

      setWatchClipboard: (watchClipboard) => set({ watchClipboard }),
    }),
    {
      name: "dlman-link-collector",
      version: 1,
      // A check that was running when the app closed has to run again.
      merge: (persisted, current) => {
        const p = (persisted ?? {}) as Partial<LinkCollectorState>;
        return {
          ...current,
          ...p,
          links: (p.links ?? []).map((l) => (l.probe === "checking" ? { ...l, probe: "pending" as const } : l)),
        };
      },
      partialize: (s) => ({ links: s.links, watchClipboard: s.watchClipboard }),
    }
  )
);
