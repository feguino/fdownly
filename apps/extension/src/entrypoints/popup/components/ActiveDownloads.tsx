import { useState } from 'react';
import { usePopupStore } from '../store';
import { formatBytes, formatSpeed } from '@/lib/utils';
import { Download, Loader, Pause, Play, X } from '@/components/icons';
import { FileTypeTile } from '@/components/FileTypeTile';
import { IconButton, ProgressBar } from '@/components/ui';
import { getFDownlyClient } from '@/lib/api-client';
import type { Download as DownloadType } from '@/types';
import { cn } from '@/lib/utils';

const SHOWN = 4;

export function ActiveDownloads() {
  const { activeDownloads, isConnected } = usePopupStore();

  if (!isConnected) return null;

  if (activeDownloads.length === 0) {
    return (
      <div className="flex flex-col items-center justify-center px-8 py-10 text-center">
        <span className="mb-3 inline-flex h-10 w-10 items-center justify-center rounded-lg bg-background text-muted-foreground shadow-[0_0_0_1px_hsl(var(--border))]">
          <Download className="h-5 w-5" />
        </span>
        <p className="text-sm font-medium">Nothing downloading</p>
        <p className="mt-1 text-[13px] leading-snug text-muted-foreground">
          Start a download in the browser, or paste a link below, and it shows up here.
        </p>
      </div>
    );
  }

  const extra = activeDownloads.length - SHOWN;

  return (
    <section className="max-h-[420px] overflow-auto px-3 py-3" aria-label="Downloads">
      <ul className="space-y-2">
        {activeDownloads.slice(0, SHOWN).map((download) => (
          <DownloadCard key={download.id} download={download} />
        ))}
      </ul>
      {extra > 0 && (
        <button
          type="button"
          onClick={() => (window.location.href = 'fdownly://')}
          className="mt-2 w-full rounded-md py-1.5 text-[13px] text-muted-foreground transition-colors hover:bg-accent hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
        >
          {extra} more in FDownly
        </button>
      )}
    </section>
  );
}

const STATUS: Record<string, { label: string; tone: string }> = {
  downloading: { label: 'Downloading', tone: 'text-flow-foreground' },
  paused: { label: 'Paused', tone: 'text-muted-foreground' },
  pending: { label: 'Waiting', tone: 'text-muted-foreground' },
  queued: { label: 'Queued', tone: 'text-muted-foreground' },
  completed: { label: 'Completed', tone: 'text-success' },
  failed: { label: 'Failed', tone: 'text-destructive' },
};

/** The app's detail sentence: "3.92 GB of 5.76 GB, 11.63 MB/s". */
function detail(d: DownloadType): string {
  const parts = [d.size ? `${formatBytes(d.downloaded)} of ${formatBytes(d.size)}` : formatBytes(d.downloaded)];
  if (d.status === 'downloading' && d.speed && d.speed > 0) parts.push(formatSpeed(d.speed));
  return parts.join(', ');
}

function DownloadCard({ download }: { download: DownloadType }) {
  const [busy, setBusy] = useState(false);
  const pct = download.size ? Math.min(100, (download.downloaded / download.size) * 100) : null;
  const status = STATUS[download.status] ?? { label: download.status, tone: 'text-muted-foreground' };
  const isDownloading = download.status === 'downloading';

  const run = (action: 'pause' | 'resume' | 'cancel') => async () => {
    setBusy(true);
    try {
      const client = getFDownlyClient();
      if (action === 'pause') await client.pauseDownload(download.id);
      else if (action === 'resume') await client.resumeDownload(download.id);
      else await client.cancelDownload(download.id);
    } catch (err) {
      console.error(`Failed to ${action}:`, err);
    } finally {
      setBusy(false);
    }
  };

  return (
    <li className="flex items-center gap-3 rounded-lg border bg-card px-3 py-2.5">
      <FileTypeTile filename={download.filename} />

      <div className="min-w-0 flex-1">
        <div className="flex items-baseline gap-2">
          <span className="min-w-0 truncate text-sm font-semibold" title={download.filename}>
            {download.filename}
          </span>
          <span className={cn('shrink-0 text-[12.5px] font-medium', status.tone)}>{status.label}</span>
          {pct !== null && (
            <span className="ms-auto shrink-0 text-[12.5px] font-semibold tabular-nums">{Math.floor(pct)}%</span>
          )}
        </div>
        <div className="mt-1.5">
          <ProgressBar value={pct} status={download.status} />
        </div>
        <p className="mt-1.5 truncate text-[12.5px] tabular-nums text-muted-foreground">{detail(download)}</p>
      </div>

      <div className="flex shrink-0 flex-col gap-1">
        {busy ? (
          <span className="inline-flex h-8 w-8 items-center justify-center text-muted-foreground">
            <Loader className="h-4 w-4 animate-spin" />
          </span>
        ) : isDownloading ? (
          <IconButton icon={Pause} label="Pause" onClick={run('pause')} />
        ) : (
          <IconButton icon={Play} label="Resume" onClick={run('resume')} />
        )}
        <IconButton
          icon={X}
          label="Cancel download"
          bordered={false}
          className="text-muted-foreground hover:text-destructive"
          onClick={run('cancel')}
          disabled={busy}
        />
      </div>
    </li>
  );
}
