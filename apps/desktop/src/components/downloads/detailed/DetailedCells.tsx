import { appColor } from "@/lib/app-colors";
import { progressTone } from "@/lib/progress-tone";
import { useTranslation } from "react-i18next";
import {
  ArrowDown,
  CheckCircle2,
  Clock,
  Pause,
  XCircle,
  Ban,
  FileIcon,
} from "@/components/ui/icons";
import { useQueueStore, translateQueueName } from "@/stores/queues";
import { useCategoryStore, translateCategoryName } from "@/stores/categories";
import { formatBytes, formatSpeed, formatDuration, cn } from "@/lib/utils";
import type { ColumnId } from "@/stores/view-preferences";
import { PriorityCell } from "@/components/downloads/PrioritySelect";
import type { Download, DownloadStatus } from "@/types";
import { useSettingsStore } from "@/stores/settings";
import { DEFAULT_TORRENT_SETTINGS } from "@/types";
import { isSeeding } from "@/lib/download-actions";
import { nameSubline, shareRatio, statusText, statusTone } from "@/lib/download-view";
import { FileTypeTile } from "@/components/downloads/FileTypeTile";

export type DetailedDownload = Download & { speed?: number; eta?: number | null };

const STATUS_STYLE: Record<DownloadStatus, { className: string; Icon: typeof Clock }> = {
  downloading: { className: "text-flow-foreground bg-flow/15", Icon: ArrowDown },
  completed: { className: "text-success bg-success/10", Icon: CheckCircle2 },
  paused: { className: "text-warning bg-warning/10", Icon: Pause },
  failed: { className: "text-destructive bg-destructive/10", Icon: XCircle },
  queued: { className: "text-muted-foreground bg-muted", Icon: Clock },
  pending: { className: "text-muted-foreground bg-muted", Icon: Clock },
  cancelled: { className: "text-muted-foreground bg-muted", Icon: Ban },
  deleted: { className: "text-destructive bg-destructive/10", Icon: FileIcon },
};

export function StatusPill({ status }: { status: DownloadStatus }) {
  const { t } = useTranslation();
  const { className, Icon } = STATUS_STYLE[status];
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[11px] font-medium max-w-full",
        className
      )}
    >
      <Icon className="h-3 w-3 shrink-0" aria-hidden />
      <span className="truncate">{t(`status.${status}`)}</span>
    </span>
  );
}

function progressOf(d: DetailedDownload): number | null {
  if (d.status === "completed") return 100;
  if (!d.size) return null;
  return Math.min(100, (d.downloaded / d.size) * 100);
}

function ProgressCell({ download }: { download: DetailedDownload }) {
  const pct = progressOf(download);
  const barColor = progressTone(download.status);
  return (
    <div className="flex items-center gap-2 w-full">
      <div
        className="relative h-1.5 flex-1 overflow-hidden rounded-full bg-track"
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={pct === null ? undefined : Math.round(pct)}
      >
        {pct === null ? (
          download.status === "downloading" && (
            <div className="absolute inset-y-0 w-1/3 animate-pulse rounded-full bg-flow/60" />
          )
        ) : (
          <div className={cn("h-full rounded-full", barColor)} style={{ width: `${pct}%` }} />
        )}
      </div>
      <span className="w-9 shrink-0 text-right tabular-nums text-xs text-muted-foreground">
        {pct === null ? "—" : `${Math.floor(pct)}%`}
      </span>
    </div>
  );
}

function SizeCell({ download }: { download: DetailedDownload }) {
  if (download.size == null) {
    return <>{download.downloaded > 0 ? `${formatBytes(download.downloaded)} / ?` : "—"}</>;
  }
  if (download.status === "completed" || download.downloaded === 0) {
    return <>{formatBytes(download.size)}</>;
  }
  return (
    <span title={`${formatBytes(download.downloaded)} / ${formatBytes(download.size)}`}>
      {formatBytes(download.size)}
    </span>
  );
}

function QueueCell({ queueId }: { queueId: string }) {
  const queue = useQueueStore((s) => s.queues.get(queueId));
  if (!queue) return <>—</>;
  return (
    <span className="inline-flex items-center gap-1.5 min-w-0">
      <span className="h-2 w-2 shrink-0 rounded-full" style={{ backgroundColor: appColor(queue.color) }} />
      <span className="truncate">{translateQueueName(queue.name)}</span>
    </span>
  );
}

function CategoryCell({ categoryId }: { categoryId: string | null }) {
  const category = useCategoryStore((s) => (categoryId ? s.categories.get(categoryId) : undefined));
  if (!category) return <>—</>;
  return (
    <span className="truncate" style={{ color: appColor(category.color) }}>
      {translateCategoryName(category.name)}
    </span>
  );
}

function NameCell({ download }: { download: DetailedDownload }) {
  const { t } = useTranslation();
  const sub = nameSubline(download);
  return (
    <span className="inline-flex min-w-0 items-center gap-2.5">
      <FileTypeTile filename={download.filename} isTorrent={!!download.torrent} size="sm" />
      <span className="flex min-w-0 flex-col leading-tight">
        <span className="truncate text-[13px] font-medium" title={download.filename}>
          {download.filename}
        </span>
        {/* A failure's message is the Status cell's tooltip, not a line here. */}
        {sub && (
          <span className="truncate text-xs text-muted-foreground">
            {t(sub.key, { count: sub.count })}
          </span>
        )}
      </span>
    </span>
  );
}

function StatusCell({ download }: { download: DetailedDownload }) {
  const { t } = useTranslation();
  const seedRatio = useSettingsStore((s) => s.settings.torrent?.seed_ratio ?? DEFAULT_TORRENT_SETTINGS.seed_ratio);
  return (
    <span
      className={cn("truncate text-[13px] font-medium", statusTone(download))}
      title={download.status === "failed" ? download.error ?? undefined : undefined}
    >
      {statusText(download, t, seedRatio)}
    </span>
  );
}

export function DetailedCell({ column, download }: { column: ColumnId; download: DetailedDownload }) {
  const { t } = useTranslation();
  const active = download.status === "downloading";
  const seeding = isSeeding(download);
  switch (column) {
    case "name":
      return <NameCell download={download} />;
    case "status":
      return <StatusCell download={download} />;
    case "size":
      return <SizeCell download={download} />;
    case "progress":
      return <ProgressCell download={download} />;
    case "speed":
      if (seeding) return <>↑ {formatSpeed(download.torrent?.upload_speed ?? 0)}</>;
      return <>{active && download.speed ? formatSpeed(download.speed) : "—"}</>;
    case "eta":
      if (seeding) return <span className="text-muted-foreground">{t("workspace.ratio", { ratio: shareRatio(download).toFixed(2) })}</span>;
      return <>{active && download.eta ? formatDuration(download.eta) : "—"}</>;
    case "queue":
      return <QueueCell queueId={download.queue_id} />;
    case "category":
      return <CategoryCell categoryId={download.category_id} />;
    case "priority":
      return <PriorityCell downloadId={download.id} />;
    case "added":
      return <>{new Date(download.created_at).toLocaleString(undefined, { dateStyle: "short", timeStyle: "short" })}</>;
  }
}
