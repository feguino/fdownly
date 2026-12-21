import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";
import { FolderOpen, Loader2, XCircle } from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { DEFAULT_QUEUE_ID, PlaceFields } from "@/components/dialogs/PlaceFields";
import { getDefaultBasePath } from "@/lib/download-path";
import { ingestPastedUrls } from "@/lib/url-intake";
import { formatBytes } from "@/lib/utils";
import { useDownloadStore } from "@/stores/downloads";
import { useQueueStore } from "@/stores/queues";
import { useUIStore } from "@/stores/ui";
import type { FolderListing } from "@/types";

/** Fewer than this are seen at a glance. */
const FILTER_FROM = 12;

/**
 * The files behind one link: an "Index of" page, a GitHub release or a
 * Hugging Face repository. Opened through useUIStore.openFolder.
 */
export function FolderDialog() {
  const { t } = useTranslation();
  const request = useUIStore((s) => s.folderRequest);
  const closeFolder = useUIStore((s) => s.closeFolder);
  const selectedQueueId = useQueueStore((s) => s.selectedQueueId);
  const setFilter = useDownloadStore((s) => s.setFilter);

  const [listing, setListing] = useState<FolderListing | null>(null);
  const [deep, setDeep] = useState(false);
  const [canGoDeeper, setCanGoDeeper] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  /** Paths, which are unique in a listing. */
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [search, setSearch] = useState("");
  const [destination, setDestination] = useState("");
  const [queueId, setQueueId] = useState(DEFAULT_QUEUE_ID);
  const [adding, setAdding] = useState(false);

  // The lookup being waited for; an older one is ignored.
  const current = useRef(0);
  const url = request?.url ?? "";

  const look = async (link: string, all: boolean) => {
    const mine = ++current.current;
    setDeep(all);
    setListing(null);
    setError(null);
    setSelected(new Set());
    setSearch("");
    setLoading(true);
    try {
      const found = await invoke<FolderListing>("look_up_folder", { url: link, deep: all });
      if (current.current !== mine) return;
      setListing(found);
      if (!all) setCanGoDeeper(found.subfolders);
      // Of a release, people want the file for their computer.
      if (!found.alternatives) setSelected(new Set(found.files.map((f) => f.path)));
    } catch (e) {
      if (current.current !== mine) return;
      setError(String(e));
    }
    setLoading(false);
  };

  useEffect(() => {
    if (!request) {
      current.current++;
      return;
    }
    setAdding(false);
    setCanGoDeeper(false);
    setQueueId(selectedQueueId ?? DEFAULT_QUEUE_ID);
    void getDefaultBasePath().then(setDestination);
    void look(request.url, false);
    // Once per request, whatever changes meanwhile.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [request?.nonce]);

  const files = listing?.files;
  const shown = useMemo(() => {
    const words = search.toLowerCase().split(/\s+/).filter(Boolean);
    return (files ?? []).filter((f) => words.every((w) => f.path.toLowerCase().includes(w)));
  }, [files, search]);
  const chosen = useMemo(() => (files ?? []).filter((f) => selected.has(f.path)), [files, selected]);
  const total = chosen.reduce((sum, f) => sum + (f.size ?? 0), 0);
  const approximate = chosen.some((f) => f.rounded || f.size === null);
  const allShown = shown.length > 0 && shown.every((f) => selected.has(f.path));

  const change = (paths: string[], on: boolean) =>
    setSelected((prev) => {
      const next = new Set(prev);
      paths.forEach((p) => (on ? next.add(p) : next.delete(p)));
      return next;
    });

  const ready = chosen.length > 0 && !!destination && !adding;

  const add = async (startLater: boolean) => {
    if (!listing) return;
    const mine = ++current.current;
    setAdding(true);
    try {
      await invoke("add_folder", { title: listing.title, files: chosen, destination, queue_id: queueId, start_later: startLater });
      setFilter("all");
      toast.success(startLater ? t("toasts.downloadAddedToQueue") : t("toasts.downloadStarting"));
      if (current.current === mine) closeFolder();
    } catch (e) {
      toast.error(t("toasts.addDownloadFailed"), { description: String(e) });
    }
    if (current.current === mine) setAdding(false);
  };

  const asFile = () => {
    useUIStore.getState().setPlainUrl(url);
    closeFolder();
    ingestPastedUrls([url]);
  };

  return (
    <Dialog open={request !== null} onOpenChange={(o) => !o && closeFolder()}>
      <DialogContent className="flex max-h-[88vh] flex-col gap-0 overflow-hidden p-0 sm:max-w-[640px]">
        <DialogHeader className="shrink-0 flex-row items-center gap-3 space-y-0 border-b px-6 py-4">
          <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-md bg-primary/10 text-primary">
            <FolderOpen className="h-4 w-4" />
          </div>
          <div className="min-w-0 pe-6 text-start">
            <DialogTitle className="text-base">{t("folders.title")}</DialogTitle>
            <DialogDescription className="mt-0.5 truncate text-xs">
              <bdi>{listing?.title ?? url}</bdi>
            </DialogDescription>
          </div>
        </DialogHeader>

        <div className="min-h-0 flex-1 space-y-4 overflow-y-auto px-6 py-4">
          {canGoDeeper && (
            <div className="flex items-center justify-between gap-3">
              <Label htmlFor="folder-deep" className="text-sm font-normal">{t("folders.deep")}</Label>
              <Switch id="folder-deep" checked={deep} disabled={adding} onCheckedChange={(on) => void look(url, on)} />
            </div>
          )}

          {loading && (
            <div className="flex items-center gap-2 text-sm text-muted-foreground" role="status">
              <Loader2 className="h-4 w-4 animate-spin" />
              {t("folders.reading")}
            </div>
          )}

          {error && (
            <div className="space-y-3 rounded-md border border-destructive/40 bg-destructive/5 p-3 text-sm" role="alert">
              <div className="flex items-start gap-2">
                <XCircle className="mt-0.5 h-4 w-4 shrink-0 text-destructive" />
                <span className="min-w-0 break-words">{error}</span>
              </div>
              <div className="flex flex-wrap gap-2">
                <Button size="sm" variant="outline" onClick={() => void look(url, deep)}>{t("common.retry")}</Button>
                <Button size="sm" variant="ghost" onClick={asFile}>{t("videos.asFile")}</Button>
              </div>
            </div>
          )}

          {listing && (
            <>
              <div className="space-y-2">
                {listing.files.length > FILTER_FROM && (
                  <Input
                    type="search"
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                    placeholder={t("folders.filter")}
                    aria-label={t("folders.filter")}
                  />
                )}
                <div className="flex items-center justify-between gap-2">
                  <Label className="text-xs font-medium text-muted-foreground">
                    {t("videos.selected", { selected: chosen.length, total: listing.files.length })}
                    {total > 0 && <> · <bdi>{approximate && "≈ "}{formatBytes(total, 1)}</bdi></>}
                  </Label>
                  <Button
                    variant="ghost"
                    size="sm"
                    className="h-7 text-xs"
                    disabled={shown.length === 0}
                    onClick={() => change(shown.map((f) => f.path), !allShown)}
                  >
                    {allShown ? t("torrent.selectNone") : t("torrent.selectAll")}
                  </Button>
                </div>
                <ul className="max-h-[32vh] divide-y overflow-y-auto rounded-md border">
                  {shown.map((f, i) => (
                    // Up to 2000 rows: the ones out of sight cost nothing.
                    <li key={f.path} className="flex items-center gap-3 px-3 py-1.5 [contain-intrinsic-size:auto_33px] [content-visibility:auto]">
                      <Checkbox
                        id={`folder-file-${i}`}
                        checked={selected.has(f.path)}
                        disabled={adding}
                        onCheckedChange={(v) => change([f.path], v === true)}
                      />
                      <label htmlFor={`folder-file-${i}`} className="min-w-0 flex-1 truncate text-sm" title={f.path}>
                        <bdi>{f.path}</bdi>
                      </label>
                      {f.size !== null && (
                        <bdi className="shrink-0 text-xs tabular-nums text-muted-foreground">
                          {f.rounded && "≈ "}{formatBytes(f.size, 1)}
                        </bdi>
                      )}
                    </li>
                  ))}
                  {shown.length === 0 && (
                    <li className="px-3 py-4 text-center text-sm text-muted-foreground">
                      {t(listing.files.length > 0 ? "folders.noMatch" : "folders.empty")}
                    </li>
                  )}
                </ul>
                {listing.more && (
                  <p className="text-xs text-warning">{t("folders.more", { n: listing.files.length })}</p>
                )}
              </div>
              <PlaceFields id="folder" destination={destination} onDestination={setDestination} queueId={queueId} onQueue={setQueueId} />
            </>
          )}
        </div>

        <DialogFooter className="shrink-0 flex-row items-center justify-end gap-2 border-t px-6 py-4">
          <Button variant="ghost" onClick={closeFolder}>{t("common.cancel")}</Button>
          <Button variant="outline" onClick={() => void add(true)} disabled={!ready}>{t("newDownload.downloadLater")}</Button>
          <Button onClick={() => void add(false)} disabled={!ready}>
            {adding && <Loader2 className="me-2 h-4 w-4 animate-spin" />}
            {t("newDownload.startDownload")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
