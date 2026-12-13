import { useCallback, useEffect, useMemo, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { toast } from 'sonner';
import { useTranslation } from 'react-i18next';
import { Folder, Loader2, Magnet, XCircle, FileIcon } from "@/components/ui/icons";

import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select';
import { useUIStore } from '@/stores/ui';
import { useQueuesArray, useQueueStore, translateQueueName } from '@/stores/queues';
import { useDownloadStore } from '@/stores/downloads';
import { getDefaultBasePath } from '@/lib/download-path';
import { useSettingsStore } from '@/stores/settings';
import { formatBytes } from '@/lib/utils';
import type { TorrentPreview } from '@/types';

const DEFAULT_QUEUE_ID = '00000000-0000-0000-0000-000000000000';

/**
 * Shows what a magnet link or .torrent file contains and lets the user pick
 * files and a folder. Opened through useUIStore.openTorrent (paste, the New
 * Download field, File ▸ Open Torrent File).
 */
export function AddTorrentDialog() {
  const { t } = useTranslation();
  const request = useUIStore((s) => s.torrentRequest);
  const closeTorrent = useUIStore((s) => s.closeTorrent);
  const queues = useQueuesArray();
  const selectedQueueId = useQueueStore((s) => s.selectedQueueId);
  const setFilter = useDownloadStore((s) => s.setFilter);
  const seedRatio = useSettingsStore((s) => s.settings.torrent?.seed_ratio ?? 1);

  const [preview, setPreview] = useState<TorrentPreview | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [destination, setDestination] = useState('');
  const [queueId, setQueueId] = useState(DEFAULT_QUEUE_ID);
  const [adding, setAdding] = useState(false);

  const open = request !== null;

  // Read the torrent each time a new request comes in.
  useEffect(() => {
    if (!request) return;
    let cancelled = false;
    setPreview(null);
    setError(null);
    setSelected(new Set());
    setAdding(false);
    setQueueId(selectedQueueId ?? DEFAULT_QUEUE_ID);
    setLoading(true);
    void getDefaultBasePath().then((p) => !cancelled && setDestination(p));
    invoke<TorrentPreview>('inspect_torrent', {
      magnet: request.magnet ?? null,
      file_path: request.filePath ?? null,
    })
      .then((p) => {
        if (cancelled) return;
        setPreview(p);
        setSelected(new Set(p.files.map((f) => f.index)));
      })
      .catch((e) => !cancelled && setError(String(e)))
      .finally(() => !cancelled && setLoading(false));
    return () => {
      cancelled = true;
    };
    // selectedQueueId is read once per request on purpose.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [request?.nonce]);

  const selectedSize = useMemo(
    () => preview?.files.filter((f) => selected.has(f.index)).reduce((n, f) => n + f.size, 0) ?? 0,
    [preview, selected]
  );
  const allSelected = !!preview && selected.size === preview.files.length;

  const toggle = (index: number, on: boolean) =>
    setSelected((prev) => {
      const next = new Set(prev);
      if (on) next.add(index);
      else next.delete(index);
      return next;
    });

  const browse = useCallback(async () => {
    try {
      const dir = await openDialog({ directory: true, multiple: false, defaultPath: destination || undefined });
      if (typeof dir === 'string') setDestination(dir);
    } catch {
      toast.error(t('toasts.dirPickerFailed'));
    }
  }, [destination, t]);

  const add = useCallback(
    async (startLater: boolean) => {
      if (!preview || selected.size === 0 || !destination) return;
      setAdding(true);
      try {
        await invoke('add_torrent', {
          preview,
          selected: [...selected],
          magnet: request?.magnet ?? null,
          destination,
          queue_id: queueId,
          category_id: null,
          start_later: startLater,
        });
        setFilter('all');
        toast.success(startLater ? t('toasts.downloadAddedToQueue') : t('toasts.downloadStarting'));
        closeTorrent();
      } catch (e) {
        toast.error(t('toasts.addDownloadFailed'), { description: String(e) });
        setAdding(false);
      }
    },
    [preview, selected, destination, queueId, request, setFilter, closeTorrent, t]
  );

  return (
    <Dialog open={open} onOpenChange={(o) => !o && closeTorrent()}>
      <DialogContent className="sm:max-w-[600px] max-h-[88vh] overflow-hidden flex flex-col gap-0 p-0">
        <DialogHeader className="shrink-0 flex-row items-center gap-3 space-y-0 border-b px-6 py-4">
          <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-md bg-primary/10 text-primary">
            <Magnet className="h-4 w-4" />
          </div>
          <div className="min-w-0">
            <DialogTitle className="text-base">{t('torrent.addTitle')}</DialogTitle>
            <DialogDescription className="mt-0.5 truncate text-xs">
              {preview ? preview.name : t('torrent.addDescription')}
            </DialogDescription>
          </div>
        </DialogHeader>

        <div className="flex-1 min-h-0 overflow-y-auto px-6 py-4 space-y-4">
          {loading && (
            <div className="flex items-center gap-2 text-sm text-muted-foreground" role="status">
              <Loader2 className="h-4 w-4 animate-spin" />
              {request?.magnet ? t('torrent.fetchingMetadata') : t('torrent.reading')}
            </div>
          )}

          {error && (
            <div className="flex items-start gap-2 rounded-md border border-destructive/40 bg-destructive/5 p-3 text-sm" role="alert">
              <XCircle className="mt-0.5 h-4 w-4 shrink-0 text-destructive" />
              <span className="break-words">{error}</span>
            </div>
          )}

          {preview && (
            <>
              <div className="space-y-2">
                <div className="flex items-center justify-between gap-2">
                  <Label className="text-xs font-medium text-muted-foreground">
                    {t('torrent.files', { count: preview.files.length })}
                  </Label>
                  <Button
                    variant="ghost"
                    size="sm"
                    className="h-7 text-xs"
                    onClick={() => setSelected(allSelected ? new Set() : new Set(preview.files.map((f) => f.index)))}
                  >
                    {allSelected ? t('torrent.selectNone') : t('torrent.selectAll')}
                  </Button>
                </div>
                <ul className="max-h-[38vh] overflow-y-auto rounded-md border divide-y">
                  {preview.files.map((f) => {
                    const id = `torrent-file-${f.index}`;
                    return (
                      <li key={f.index} className="flex items-center gap-3 px-3 py-1.5">
                        <Checkbox
                          id={id}
                          checked={selected.has(f.index)}
                          onCheckedChange={(v) => toggle(f.index, v === true)}
                        />
                        <FileIcon className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
                        <label htmlFor={id} className="min-w-0 flex-1 truncate text-sm" title={f.path}>
                          {f.path}
                        </label>
                        <span className="shrink-0 text-xs tabular-nums text-muted-foreground">{formatBytes(f.size)}</span>
                      </li>
                    );
                  })}
                </ul>
                <p className="text-xs text-muted-foreground">
                  {t('torrent.selectedSummary', {
                    size: formatBytes(selectedSize),
                    total: formatBytes(preview.total_size),
                  })}
                </p>
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="torrent-destination" className="flex items-center gap-2 text-xs font-medium text-muted-foreground">
                  <Folder className="h-3.5 w-3.5" />
                  {t('newDownload.saveTo')}
                </Label>
                <div className="flex gap-2">
                  <Input id="torrent-destination" value={destination} onChange={(e) => setDestination(e.target.value)} />
                  <Button variant="outline" onClick={browse}>
                    {t('newDownload.browse')}
                  </Button>
                </div>
              </div>

              <div className="space-y-1.5">
                <Label className="text-xs font-medium text-muted-foreground">{t('newDownload.queue')}</Label>
                <Select value={queueId} onValueChange={setQueueId}>
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {queues.map((q) => (
                      <SelectItem key={q.id} value={q.id}>
                        {translateQueueName(q.name)}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>

              <p className="text-xs text-muted-foreground">
                {seedRatio > 0
                  ? t('torrent.seedingNote', { ratio: seedRatio.toFixed(1) })
                  : t('torrent.seedingNoteNone')}
              </p>
            </>
          )}
        </div>

        <DialogFooter className="shrink-0 flex-row items-center justify-end gap-2 border-t px-6 py-4">
          <Button variant="ghost" onClick={closeTorrent}>
            {t('common.cancel')}
          </Button>
          <Button
            variant="outline"
            onClick={() => add(true)}
            disabled={!preview || selected.size === 0 || !destination || adding}
          >
            {t('newDownload.downloadLater')}
          </Button>
          <Button onClick={() => add(false)} disabled={!preview || selected.size === 0 || !destination || adding}>
            {adding && <Loader2 className="mr-2 h-4 w-4 animate-spin" />}
            {t('newDownload.startDownload')}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
