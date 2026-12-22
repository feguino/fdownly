import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { CheckCircle2, Pause, AlertCircle, ArrowDown, ArrowUp, Clock, HardDrive, Loader2 } from "@/components/ui/icons";
import type { DownloadFilter } from "@/stores/downloads";
import { useDownloadStore } from "@/stores/downloads";
import { useExtractionStore } from "@/stores/extraction";
import { useSettingsStore } from "@/stores/settings";
import { formatBytes, formatSpeed } from "@/lib/utils";
import { SpeedLimitControl } from "./SpeedLimitControl";

const isTauri = () =>
  typeof window !== "undefined" &&
  (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

interface DiskSpace {
  path: string;
  available: number;
  total: number;
}

/** Free space for the default download folder, refreshed every 30 s. */
function useDiskSpace(path: string): DiskSpace | null {
  const [space, setSpace] = useState<DiskSpace | null>(null);
  useEffect(() => {
    if (!isTauri() || !path) return;
    let live = true;
    const load = () =>
      invoke<DiskSpace | null>("get_disk_space", { path })
        .then((s) => live && setSpace(s))
        .catch(() => live && setSpace(null));
    void load();
    const id = setInterval(load, 30_000);
    return () => {
      live = false;
      clearInterval(id);
    };
  }, [path]);
  return space;
}

/**
 * Status bar (design.md §14). Counts are global and ignore the current
 * filters; unknown metrics show "—" rather than invented numbers.
 */
export function StatusBar() {
  const { t } = useTranslation();
  const downloads = useDownloadStore((s) => s.downloads);
  const defaultPath = useSettingsStore((s) => s.settings.default_download_path);
  const extracting = useExtractionStore((s) => {
    let n = 0;
    for (const task of s.tasks.values()) if (task.status === "extracting" || task.status === "queued" || task.status === "needs_decision") n++;
    return n;
  });
  const disk = useDiskSpace(defaultPath);

  const stats = useMemo(() => {
    let active = 0;
    let completed = 0;
    let paused = 0;
    let failed = 0;
    let queued = 0;
    let seeding = 0;
    let speed = 0;
    let upload = 0;
    for (const d of downloads.values()) {
      if (d.status === "downloading") {
        active++;
        if (typeof d.speed === "number") speed += d.speed;
      } else if (d.status === "queued" || d.status === "pending") queued++;
      else if (d.status === "completed") completed++;
      else if (d.status === "failed") failed++;
      else if (d.status === "paused") paused++;
      upload += d.torrent?.upload_speed ?? 0;
      if (d.status === "completed" && d.torrent?.seeding) seeding++;
    }
    return { active, completed, paused, failed, queued, seeding, speed, upload };
  }, [downloads]);

  const item = "inline-flex items-center gap-1.5 whitespace-nowrap";
  const setFilter = useDownloadStore((s) => s.setFilter);
  // Clicking a count shows those downloads (audit §11).
  const countButton = (filter: DownloadFilter) => ({
    type: "button" as const,
    className: `${item} rounded px-1 hover:bg-accent hover:text-foreground`,
    onClick: () => {
      useExtractionStore.getState().setWorkspace("downloads");
      setFilter(filter);
    },
  });
  const diskLow = disk !== null && disk.total > 0 && disk.available / disk.total < 0.05;

  return (
    <footer
      className="flex h-8 shrink-0 items-center gap-3 border-t bg-card px-3 text-xs text-muted-foreground"
      aria-label={t("statusBar.label")}
    >
      <div className="flex min-w-0 items-center gap-2 overflow-x-auto" title={t("statusBar.scopeHint")}>
        <button {...countButton("active")}>
          <ArrowDown className="h-3.5 w-3.5 text-flow-foreground" aria-hidden />
          {t("statusBar.downloading", { count: stats.active })}
        </button>
        <div className="hidden items-center gap-2 min-[1150px]:flex">
          <button {...countButton("completed")}>
            <CheckCircle2 className="h-3.5 w-3.5 text-success" aria-hidden />
            {t("statusBar.completed", { count: stats.completed })}
          </button>
          <button {...countButton("paused")}>
            <Pause className="h-3.5 w-3.5 text-warning" aria-hidden />
            {stats.paused} {t("status.paused").toLocaleLowerCase()}
          </button>
          <button {...countButton("failed")}>
            <AlertCircle className="h-3.5 w-3.5 text-destructive" aria-hidden />
            {stats.failed} {t("status.failed").toLocaleLowerCase()}
          </button>
        </div>
        <button {...countButton("queued")}>
          <Clock className="h-3.5 w-3.5" aria-hidden />
          {t("statusBar.queued", { count: stats.queued })}
        </button>
        <button {...countButton("seeding")}>
          <ArrowUp className="h-3.5 w-3.5 text-success" aria-hidden />
          {t("statusBar.seeding", { count: stats.seeding })}
        </button>
        {extracting > 0 && (
          <button
            type="button"
            className={`${item} rounded px-1 hover:bg-accent hover:text-foreground`}
            onClick={() => useExtractionStore.getState().setWorkspace("unpack")}
          >
            <Loader2 className="h-3.5 w-3.5 animate-spin" aria-hidden />
            {t("statusBar.extracting", { count: extracting })}
          </button>
        )}
      </div>

      <div className="ms-auto flex items-center gap-4">
        <span className={item} title={t("statusBar.speedHint")}>
          <ArrowDown className="h-3.5 w-3.5" aria-hidden />
          <span className="tabular-nums text-foreground">{formatSpeed(stats.speed)}</span>
        </span>
        <span className={item} title={t("statusBar.uploadHint")}>
          <ArrowUp className="h-3.5 w-3.5" aria-hidden />
          <span className="tabular-nums text-foreground">{formatSpeed(stats.upload)}</span>
        </span>
        <span
          className={`${item} ${diskLow ? "text-warning" : ""}`}
          title={disk ? t("statusBar.diskHint", { path: disk.path, total: formatBytes(disk.total) }) : t("statusBar.diskUnknown")}
        >
          <HardDrive className="h-3.5 w-3.5" aria-hidden />
          {disk ? t("statusBar.diskFree", { size: formatBytes(disk.available) }) : "—"}
        </span>
        <SpeedLimitControl className={`${item} h-6 rounded-md border bg-card px-2 text-foreground hover:bg-accent`} />
      </div>
    </footer>
  );
}
