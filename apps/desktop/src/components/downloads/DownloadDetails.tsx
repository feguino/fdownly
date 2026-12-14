import { useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import {
  ChevronDown,
  ClipboardCopy,
  FolderOpen,
  FolderSearch,
  Globe,
  HardDrive,
  Link,
  Zap,
  type AppIcon,
} from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { fileKind } from "./FileTypeTile";
import { useDownloadStore } from "@/stores/downloads";
import { useQueueStore, translateQueueName } from "@/stores/queues";
import { progressPct } from "@/lib/download-view";
import { progressTone } from "@/lib/progress-tone";
import { copyFilePath } from "@/lib/download-actions";
import { cn, formatBytes, formatDuration, formatSpeed } from "@/lib/utils";
import type { Download } from "@/types";

/**
 * DownloadDetails is a component that displays detailed information about a download.
 * It shows the source and destination of the download, progress, facts, quick actions, and advanced settings.
 * It allows users to apply speed limits and view connection details for the download.
 */

const isTauri = () =>
  typeof window !== "undefined" &&
  (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

type Live = Download & { speed?: number; eta?: number | null };

export interface DetailsAction {
  icon: AppIcon;
  label: string;
  onClick: () => void;
}

interface DownloadDetailsProps {
  download: Live;
  /** The state's main action (open, pause, resume, retry…), drawn as the filled button. */
  primary: DetailsAction | null;
  onOpenFolder: () => void;
  onShowInFolder: () => void;
  onCopyUrl: () => void;
  compact: boolean;
}

/** Where the file comes from, as a person would name it. */
function sourceOf(d: Download): string {
  if (d.torrent || d.url.startsWith("magnet:")) return "BitTorrent";
  try {
    return new URL(d.final_url ?? d.url).hostname.replace(/^www\./, "") || d.url;
  } catch {
    return d.url;
  }
}

/** Seconds from adding the download to it finishing, or null. */
function secondsTaken(d: Download): number | null {
  if (!d.completed_at) return null;
  const ms = new Date(d.completed_at).getTime() - new Date(d.created_at).getTime();
  return Number.isFinite(ms) && ms >= 0 ? Math.max(1, Math.round(ms / 1000)) : null;
}

/**
 * The panel under a List row: where the file goes, the facts a person cares
 * about, quick actions, and (folded away) connections and the speed limit.
 */
export function DownloadDetails({ download: d, primary, onOpenFolder, onShowInFolder, onCopyUrl, compact }: DownloadDetailsProps) {
  const { t, i18n } = useTranslation();
  const queue = useQueueStore((s) => s.queues.get(d.queue_id));
  const updateDownload = useDownloadStore((s) => s.updateDownload);
  const [advancedOpen, setAdvancedOpen] = useState(false);
  const [limitInput, setLimitInput] = useState(d.speed_limit ? String(Math.round(d.speed_limit / 1024)) : "");

  useEffect(() => {
    setLimitInput(d.speed_limit ? String(Math.round(d.speed_limit / 1024)) : "");
  }, [d.speed_limit]);

  const when = (iso: string) => {
    const date = new Date(iso);
    if (Number.isNaN(date.getTime())) return iso;
    // The year only when it is not this year, so the date fits its column.
    return date.toLocaleString(i18n.language, {
      month: "short",
      day: "numeric",
      year: date.getFullYear() === new Date().getFullYear() ? undefined : "numeric",
      hour: "numeric",
      minute: "2-digit",
    });
  };

  const pct = progressPct(d) ?? 0;
  const done = d.status === "completed";
  const kind = t(`downloadItem.details.kinds.${fileKind(d.filename, !!d.torrent)}`);
  const queueName = queue ? translateQueueName(queue.name) : t("downloadItem.unknown");
  const progressText = t("downloadItem.details.downloadedOf", {
    done: formatBytes(d.downloaded),
    total: d.size ? formatBytes(d.size) : "?",
  });

  const facts: [string, ReactNode, string?][] = [];
  const fact = (label: string, value: ReactNode, title?: string) => facts.push([label, value, title]);
  if (done) {
    if (d.size) fact(t("downloadItem.details.size"), formatBytes(d.size));
    fact(t("downloadItem.details.type"), kind);
    fact(t("downloadItem.details.added"), when(d.created_at));
    if (d.completed_at) fact(t("downloadItem.details.finished"), when(d.completed_at));
    const secs = secondsTaken(d);
    if (secs !== null) {
      fact(t("downloadItem.details.took"), formatDuration(secs));
      if (d.size) fact(t("downloadItem.details.averageSpeed"), formatSpeed(d.size / secs));
    }
    fact(t("downloadItem.details.queue"), queueName);
  } else if (d.status === "failed") {
    if (d.error) fact(t("downloadItem.details.problem"), d.error, d.error);
    if (d.downloaded > 0) fact(t("downloadItem.details.downloaded"), progressText);
    fact(t("downloadItem.details.type"), kind);
    fact(t("downloadItem.details.added"), when(d.created_at));
    if (d.retry_count) fact(t("downloadItem.details.tries"), String(d.retry_count));
  } else {
    if (d.downloaded > 0) fact(t("downloadItem.details.downloaded"), progressText);
    else if (d.size) fact(t("downloadItem.details.size"), formatBytes(d.size));
    if (d.status === "downloading" && d.speed) fact(t("downloadItem.details.speedNow"), formatSpeed(d.speed));
    if (d.status === "downloading" && d.eta) fact(t("downloadItem.details.timeLeft"), formatDuration(Math.round(d.eta)));
    fact(t("downloadItem.details.type"), kind);
    fact(t("downloadItem.details.added"), when(d.created_at));
    fact(t("downloadItem.details.queue"), queueName);
  }

  const applyLimit = async (kbps: number) => {
    // 0 means no limit for this download (same as before the redesign).
    const bytes = kbps > 0 ? kbps * 1024 : 0;
    updateDownload(d.id, { speed_limit: bytes });
    if (!isTauri()) return;
    try {
      await invoke("update_download", { id: d.id, updates: { speed_limit: bytes } });
      toast.success(bytes ? t("toasts.speedLimitSet", { n: kbps }) : t("toasts.speedLimitDisabled"));
    } catch (err) {
      console.error("Failed to update speed limit:", err);
    }
  };

  const segments = d.segments ?? [];
  const segmentPct = (s: Download["segments"][number]) => {
    if (s.complete) return 100;
    const unknown = s.end > Number.MAX_SAFE_INTEGER / 2;
    if (unknown) return s.downloaded > 0 ? 50 : 0;
    const size = s.end - s.start + 1;
    return size > 0 ? Math.min(100, (s.downloaded / size) * 100) : 0;
  };

  const quick = (Icon: AppIcon, label: string, onClick: () => void, filled = false) => (
    <Button
      key={label}
      type="button"
      size="sm"
      variant={filled ? "default" : "outline"}
      className="h-8 gap-1.5 px-3 text-[13px]"
      onClick={(e) => {
        e.stopPropagation();
        onClick();
      }}
    >
      <Icon className="h-3.5 w-3.5" />
      {label}
    </Button>
  );

  return (
    <div className={cn("border-t pb-3.5 pe-4 pt-4", compact ? "ps-[46px]" : "ps-[68px]")} onClick={(e) => e.stopPropagation()}>
      {/* From → to */}
      <div className="mb-4 grid grid-cols-[minmax(0,auto)_minmax(48px,1fr)_minmax(0,auto)] items-center gap-3.5">
        <div className="flex min-w-0 items-center gap-2.5">
          <span className="grid h-[30px] w-[30px] shrink-0 place-items-center rounded-full border text-muted-foreground">
            <Globe className="h-[15px] w-[15px]" />
          </span>
          <div className="min-w-0">
            <div className="text-[11.5px] text-muted-foreground">{t("downloadItem.details.from")}</div>
            <div className="truncate text-[13.5px] font-medium" title={d.final_url ?? d.url}>{sourceOf(d)}</div>
          </div>
        </div>
        <div className="relative flex items-center" aria-hidden>
          <div className="relative h-0.5 flex-1 overflow-hidden rounded-full bg-track">
            <div className={cn("absolute inset-y-0 start-0 rounded-full", progressTone(d.status))} style={{ width: `${pct}%` }} />
          </div>
          <span
            className={cn(
              "h-0 w-0 border-y-[5px] border-s-[7px] border-y-transparent",
              done ? "border-s-success" : "border-s-track"
            )}
          />
        </div>
        <div className="flex min-w-0 items-center justify-end gap-2.5 text-end">
          <div className="min-w-0">
            <div className="text-[11.5px] text-muted-foreground">
              {done ? t("downloadItem.details.savedTo") : t("downloadItem.details.savingTo")}
            </div>
            <div className="max-w-[360px] truncate text-[13.5px] font-medium" title={d.destination}>{d.destination}</div>
          </div>
          <span className="grid h-[30px] w-[30px] shrink-0 place-items-center rounded-full border text-muted-foreground">
            <HardDrive className="h-[15px] w-[15px]" />
          </span>
        </div>
      </div>

      {/* Facts */}
      <dl className="mb-4 grid grid-cols-[repeat(auto-fill,minmax(140px,1fr))] gap-x-5 gap-y-3">
        {facts.map(([label, value, title]) => (
          <div key={label} className="min-w-0">
            <dt className="text-xs text-muted-foreground">{label}</dt>
            <dd
              className={cn(
                "mt-px truncate font-medium tabular-nums",
                label === t("downloadItem.details.problem") && "text-destructive"
              )}
              title={title ?? (typeof value === "string" ? value : undefined)}
            >
              {value}
            </dd>
          </div>
        ))}
      </dl>

      {/* Quick actions, and the advanced fold */}
      <div className="flex flex-wrap items-center gap-2">
        {primary && quick(primary.icon, primary.label, primary.onClick, true)}
        {done && quick(FolderSearch, t("downloadItem.showInFolder"), onShowInFolder)}
        {!done && d.status !== "failed" && quick(FolderOpen, t("categories.openFolder"), onOpenFolder)}
        {quick(Link, t("downloadItem.details.copyLink"), onCopyUrl)}
        {done && quick(ClipboardCopy, t("downloadItem.copyFilePath"), () => void copyFilePath(d))}
        <button
          type="button"
          className="ms-auto inline-flex items-center gap-1 rounded px-0.5 py-1 text-[13px] text-muted-foreground hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          aria-expanded={advancedOpen}
          onClick={(e) => {
            e.stopPropagation();
            setAdvancedOpen((o) => !o);
          }}
        >
          {t("downloadItem.details.advanced")}
          <ChevronDown className={cn("h-3.5 w-3.5 transition-transform", advancedOpen && "rotate-180")} />
        </button>
      </div>

      {advancedOpen && (
        <div className="mt-3.5 grid gap-7 border-t border-dashed pt-3.5 md:grid-cols-[1.3fr_1fr]">
          <div className="min-w-0">
            <h4 className="mb-2 text-[12.5px] font-medium text-muted-foreground">
              {t("downloadItem.details.connections")}
              {segments.length > 0 && <span className="tabular-nums"> ({segments.length})</span>}
            </h4>
            {segments.length > 0 ? (
              <>
                <div className="flex h-2 gap-0.5">
                  {segments.map((s, i) => {
                    const p = segmentPct(s);
                    return (
                      <span
                        key={i}
                        className="flex-1 overflow-hidden rounded-sm bg-track"
                        title={t("downloadItem.segmentTitle", { n: i + 1, detail: `${Math.round(p)}%` })}
                      >
                        <span className={cn("block h-full", s.complete ? "bg-success" : "bg-flow")} style={{ width: `${p}%` }} />
                      </span>
                    );
                  })}
                </div>
                <div className="mt-2 grid grid-cols-[repeat(auto-fill,minmax(84px,1fr))] gap-x-3.5 gap-y-1 whitespace-nowrap text-xs tabular-nums text-muted-foreground">
                  {segments.map((s, i) => (
                    <span key={i}>
                      {t("downloadItem.details.connection", { n: i + 1 })}{" "}
                      {s.complete ? t("downloadItem.complete") : `${Math.round(segmentPct(s))}%`}
                    </span>
                  ))}
                </div>
              </>
            ) : (
              <p className="text-xs text-muted-foreground">{t("downloadItem.details.connectionsLater")}</p>
            )}
          </div>
          <div className="min-w-0">
            <h4 className="mb-2 text-[12.5px] font-medium text-muted-foreground">{t("downloadItem.details.speedLimit")}</h4>
            <div className="flex flex-wrap items-center gap-2">
              <Input
                type="number"
                min={0}
                placeholder={t("downloadItem.details.noLimit")}
                value={limitInput}
                onChange={(e) => setLimitInput(e.target.value)}
                className="h-8 w-28 text-sm"
                aria-label={t("downloadItem.details.speedLimit")}
              />
              <span className="text-xs text-muted-foreground">{t("settings.speedLimitUnit")}</span>
              <Button
                type="button"
                size="sm"
                variant="secondary"
                className="h-8"
                onClick={() => {
                  const value = parseInt(limitInput, 10);
                  void applyLimit(!isNaN(value) && value > 0 ? value : 0);
                }}
              >
                {t("common.apply")}
              </Button>
              <Button type="button" size="sm" variant="ghost" className="h-8 gap-1 text-xs" onClick={() => void applyLimit(0)}>
                <Zap className="h-3 w-3" />
                {t("downloadItem.details.noLimit")}
              </Button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
