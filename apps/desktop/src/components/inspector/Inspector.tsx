import { selectionMembers } from "@/lib/workspace-selection";
import { useMemo } from "react";
import { useShallow } from "zustand/react/shallow";
import { useTranslation } from "react-i18next";
import { Pin, Copy, ExternalLink, Film, Folder, FolderOpen, FolderPlus, FolderInput, PanelRight, X } from "@/components/ui/icons";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Button } from "@/components/ui/button";
import { useDownloadStore } from "@/stores/downloads";
import { usePackageStore, usePackagesArray } from "@/stores/packages";
import { useSettingsStore } from "@/stores/settings";
import { useViewPreferences, type InspectorTab } from "@/stores/view-preferences";
import { openCreatePackageDialog } from "@/components/dialogs/CreatePackageDialog";
import { assignToPackage } from "@/components/downloads/detailed/package-commands";
import { FileTypeTile } from "@/components/downloads/FileTypeTile";
import { primaryActionOf } from "@/components/downloads/primary-action";
import { PackageTab } from "./PackageTab";
import { DownloadTab } from "./DownloadTab";
import { ArchiveTab } from "./ArchiveTab";
import { MirrorsTab } from "./MirrorsTab";
import { TorrentTab } from "./TorrentTab";
import { ActivityTab } from "./ActivityTab";
import { useExtractionStore } from "@/stores/extraction";
import { copyDownloadUrl, isRecording, openDownloadFolder, openDownloadedFile } from "@/lib/download-actions";
import { folderName, statusText, statusTone, detailSentence, progressPct } from "@/lib/download-view";
import { progressTone } from "@/lib/progress-tone";
import { canPlay } from "@/lib/playback";
import { useUIStore } from "@/stores/ui";
import { aggregatePackage } from "@/lib/package-aggregate";
import { SpeedGraph } from "./SpeedGraph";
import { cn, formatBytes, formatDuration, formatSpeed } from "@/lib/utils";
import type { DetailedDownload } from "@/components/downloads/detailed/DetailedCells";
import { DEFAULT_TORRENT_SETTINGS, type Package } from "@/types";

export type InspectorTarget =
  | { kind: "package"; pkg: Package }
  | { kind: "download"; download: DetailedDownload; pkg: Package | null }
  | { kind: "multi"; ids: string[] }
  | null;

/** What the inspector describes: a package header, one download, or a multi-selection. */
export function useInspectorTarget(): InspectorTarget {
  const selectedIds = useDownloadStore((s) => s.selectedIds);
  const downloads = useDownloadStore((s) => s.downloads);
  const selectedPackageIds = usePackageStore((s) => s.selectedPackageIds);
  const packages = usePackageStore((s) => s.packages);
  const membership = usePackageStore((s) => s.membership);

  return useMemo((): InspectorTarget => {
    if (selectedPackageIds.size === 1 && !selectedIds.size) {
      const pkg = packages.get([...selectedPackageIds][0]);
      return pkg ? { kind: "package", pkg } : null;
    }
    if (selectedPackageIds.size + selectedIds.size > 1) {
      const ids = selectionMembers(selectedIds, selectedPackageIds, packages);
      return { kind: "multi", ids: ids.filter((id) => downloads.has(id)) };
    }
    if (selectedIds.size === 1) {
      const [id] = selectedIds;
      const download = downloads.get(id);
      if (download) {
        const pkgId = membership.get(id);
        return { kind: "download", download, pkg: (pkgId && packages.get(pkgId)) || null };
      }
    }
    return null;
  }, [selectedIds, downloads, selectedPackageIds, packages, membership]);
}

function hostOf(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return "";
  }
}

function InspectorControls() {
  const pinned = useViewPreferences((s) => s.inspectorPinned);
  const { t } = useTranslation();
  return (
    <div className="-mt-1 flex items-center gap-1">
      <Button size="icon" variant={pinned ? "secondary" : "ghost"} className="h-7 w-7"
        aria-pressed={pinned} title={t("inspector.pin")} aria-label={t("inspector.pin")}
        onClick={() => useViewPreferences.getState().setInspectorPinned(!pinned)}>
        <Pin className="h-4 w-4" />
      </Button>
      <Button
        variant="ghost"
        size="icon"
        className="-me-1.5 h-7 w-7 shrink-0 text-muted-foreground"
        onClick={() => useViewPreferences.getState().setInspectorOpen(false)}
        aria-label={t("inspector.close")}
        title={t("inspector.close")}
      >
        <X className="h-4 w-4" />
      </Button>
    </div>
  );
}

/** The selected download at a glance: what it is, how far it got, and what to do with it. */
function DownloadHeader({ download: d }: { download: DetailedDownload }) {
  const { t } = useTranslation();
  const seedRatio = useSettingsStore((s) => s.settings.torrent?.seed_ratio ?? DEFAULT_TORRENT_SETTINGS.seed_ratio);
  const pct = progressPct(d);
  const action = primaryActionOf(d);
  // "Open folder" already has its own button.
  const primary = action && action.labelKey !== "categories.openFolder" ? action : null;
  const host = hostOf(d.final_url ?? d.url);

  return (
    <div className="flex flex-col gap-3 border-b px-4 pb-3.5 pt-4">
      <div className="flex items-start gap-3">
        <FileTypeTile filename={d.filename} isTorrent={!!d.torrent} />
        <div className="min-w-0 flex-1">
          <h2 className="line-clamp-2 text-base font-semibold leading-snug [overflow-wrap:anywhere]" title={d.filename}>
            {d.filename}
          </h2>
          <p className={cn("mt-1 text-[13px] font-medium", statusTone(d))}>{statusText(d, t, seedRatio)}</p>
        </div>
        <InspectorControls />
      </div>

      <div>
        <div className="h-1.5 overflow-hidden rounded-full bg-track">
          <div
            className={cn(
              "h-full rounded-full",
              progressTone(d.status),
              isRecording(d) ? "animate-[indeterminate_1.5s_ease-in-out_infinite]" : "transition-[width] duration-300"
            )}
            style={{ width: `${pct ?? 0}%` }}
          />
        </div>
        {(d.status !== "completed" || d.torrent) && <p
          className={cn("mt-1.5 text-xs tabular-nums", d.status === "failed" ? "text-destructive" : "text-muted-foreground")}
          title={d.status === "failed" ? d.error ?? undefined : undefined}
        >
          {detailSentence(d, t, seedRatio)}
        </p>}
      </div>

      <div className="flex gap-2">
        {d.status === "completed" && (
          <Button size="sm" className="h-8" onClick={() => void openDownloadedFile(d)}>
            <ExternalLink className="me-1.5 h-3.5 w-3.5" />
            {t("downloadItem.openFile")}
          </Button>
        )}
        {primary && (
          <Button size="sm" variant={d.status === "completed" ? "outline" : "default"} className="h-8" onClick={primary.run}>
            <primary.Icon className="me-1.5 h-3.5 w-3.5" />
            {t(primary.labelKey)}
          </Button>
        )}
        {canPlay(d) && (
          <Button size="sm" variant="outline" className="h-8" onClick={() => useUIStore.getState().setPlaying(d.id)}>
            <Film className="me-1.5 h-3.5 w-3.5" />
            {t("player.play")}
          </Button>
        )}
        <Button
          variant="outline"
          size="icon"
          className="h-8 w-8"
          onClick={() => void openDownloadFolder(d)}
          title={t("categories.openFolder")}
          aria-label={t("categories.openFolder")}
        >
          <FolderOpen className="h-3.5 w-3.5" />
        </Button>
        <Button
          variant="outline"
          size="icon"
          className="h-8 w-8"
          onClick={() => void copyDownloadUrl(d)}
          title={t("downloadItem.copyUrl")}
          aria-label={t("downloadItem.copyUrl")}
        >
          <Copy className="h-3.5 w-3.5" />
        </Button>
      </div>
      <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-5 gap-y-2 border-t pt-3 text-[13px]">
        {host && <><dt className="text-muted-foreground">{t("downloadItem.details.from")}</dt><dd className="truncate" title={host}>{host}</dd></>}
        <dt className="text-muted-foreground">{t(d.status === "completed" ? "downloadItem.details.savedTo" : "downloadItem.details.savingTo")}</dt>
        <dd className="truncate" title={d.destination}>{folderName(d.destination)}</dd>
        {d.size != null && <><dt className="text-muted-foreground">{t("downloadItem.details.size")}</dt><dd className="tabular-nums">{formatBytes(d.size)}</dd></>}
      </dl>
    </div>
  );
}

/** Header for a package or a multi-selection: a tile and a title. */
function GroupHeader({ title }: { title: string }) {
  return (
    <div className="flex items-start gap-3 border-b px-4 pb-3.5 pt-4">
      <span className="tile-amber inline-flex h-10 w-10 shrink-0 items-center justify-center rounded-lg" aria-hidden>
        <Folder className="h-5 w-5" />
      </span>
      <h2 className="line-clamp-2 min-w-0 flex-1 self-center text-sm font-semibold leading-snug [overflow-wrap:anywhere]">{title}</h2>
      <InspectorControls />
    </div>
  );
}

function MultiSelection({ ids }: { ids: string[] }) {
  const { t } = useTranslation();
  const packages = usePackagesArray();
  const downloads = useDownloadStore((s) => s.downloads);
  const members = ids.map((id) => downloads.get(id)).filter((d): d is DetailedDownload => !!d);
  const totals = aggregatePackage(members);
  const running = members.filter((d) => d.status === "downloading");
  const downloaded = members.reduce((sum, d) => sum + (d.status === "completed" ? d.size ?? d.downloaded : d.downloaded), 0);
  const fields = [
    [t("detailedView.columns.size"), totals.hasUnknownSize ? t("inspector.unknown") : formatBytes(totals.totalSize)],
    [t("inspector.downloaded"), formatBytes(downloaded)],
    [t("inspector.remainingBytes"), totals.hasUnknownSize ? "—" : formatBytes(Math.max(0, totals.totalSize - downloaded))],
    [t("detailedView.columns.speed"), formatSpeed(totals.speed)],
    [t("detailedView.shortEta"), totals.eta == null ? "—" : formatDuration(totals.eta)],
  ];
  return (
    <div className="flex h-full flex-col items-start gap-2 overflow-auto p-4 text-xs [&>*]:shrink-0">
      <section className="w-full space-y-3 border-b pb-4 mb-2 tabular-nums">
        {!totals.hasUnknownSize && totals.progress != null && (
          <div>
            <div className="mb-1 flex justify-between">
              <span>{t("detailedView.columns.progress")}</span>
              <strong>{totals.progress.toFixed(1)}%</strong>
            </div>
            <div className="h-1.5 overflow-hidden rounded-full bg-muted">
              <div className="h-full bg-flow" style={{ width: totals.progress + "%" }} />
            </div>
          </div>
        )}
        <dl className="space-y-1.5">
          {fields.map(([label, value]) => (
            <div key={label} className="flex justify-between gap-2">
              <dt className="text-muted-foreground">{label}</dt><dd>{value}</dd>
            </div>
          ))}
        </dl>
        <div className="flex flex-wrap gap-2">
          {Object.entries(totals.counts).map(([status, count]) => (
            <span key={status} className="rounded bg-muted px-2 py-1">{t("status." + status)} · {count}</span>
          ))}
        </div>
        {running.length > 0 && <SpeedGraph downloads={running} />}
      </section>
      <Button size="sm" variant="outline" onClick={() => openCreatePackageDialog(ids)}>
        <FolderPlus className="me-1.5 h-3.5 w-3.5" />
        {t("packages.createFromSelectionAction")}
      </Button>
      {packages.slice(0, 6).map((p) => (
        <Button key={p.id} size="sm" variant="ghost" onClick={() => void assignToPackage(ids, p)}>
          <FolderInput className="me-1.5 h-3.5 w-3.5" />
          {t("packages.addTo", { name: p.name })}
        </Button>
      ))}
    </div>
  );
}

function Empty() {
  const { t } = useTranslation();
  return (
    <div className="flex h-full flex-col">
      <div className="flex justify-end px-4 pt-4">
        <InspectorControls />
      </div>
      <div className="flex flex-1 flex-col items-center justify-center gap-2 px-6 pb-10 text-center text-sm text-muted-foreground">
        <PanelRight className="h-6 w-6 opacity-60" aria-hidden />
        <p>{t("inspector.empty")}</p>
      </div>
    </div>
  );
}

const TAB = "me-4 px-0 py-2.5 text-[13px]";

/**
 * The inspector beside the detailed table. A download gets Details, Mirrors
 * (or Torrent), Archive and Activity; a package or a multi-selection gets
 * Details and Activity.
 */
export function Inspector({ target }: { target: InspectorTarget }) {
  const { t } = useTranslation();
  const preferred = useViewPreferences((s) => s.inspectorTab);
  const setTab = useViewPreferences((s) => s.setInspectorTab);

  const download = target?.kind === "download" ? target.download : null;
  const inArchive = useExtractionStore((s) => !!download && s.setByDownload.has(download.id));
  // Torrents get a Torrent tab where other downloads have Mirrors.
  const isTorrent = !!download?.torrent;
  // Streams (HLS/DASH) have no single file a mirror could serve; torrents have peers.
  const canMirror = !!download && !isTorrent && !/\.(m3u8|mpd)(\?|$)/i.test(download.url);

  // "download" is a download's Details tab and "package" a package's; the other applies when one doesn't.
  const tab: InspectorTab =
    preferred === "activity"
      ? "activity"
      : !download
        ? "package"
        : preferred === "package"
          ? "download"
          : isTorrent && (preferred === "mirrors" || preferred === "torrent")
            ? "torrent"
            : (preferred === "archive" && !inArchive) || preferred === "torrent" || (preferred === "mirrors" && !canMirror)
              ? "download"
              : preferred;

  // Activity scope: the download(s) described plus any archive sets they belong to.
  const activityIds = useMemo(
    () => (!target ? [] : target.kind === "package" ? target.pkg.member_ids : target.kind === "download" ? [target.download.id] : target.ids),
    [target]
  );
  const activityKeys = useExtractionStore(
    useShallow((s) => Array.from(new Set(activityIds.map((id) => s.setByDownload.get(id)).filter((k): k is string => !!k))))
  );

  return (
    <section className="flex h-full min-w-0 flex-col bg-card" aria-label={t("inspector.label")}>
      {!target ? (
        <Empty />
      ) : (
        <>
          {target.kind === "download" ? (
            <DownloadHeader download={target.download} />
          ) : (
            <GroupHeader title={target.kind === "package" ? target.pkg.name : t("inspector.multiSelected", { count: target.ids.length })} />
          )}

          <Tabs value={tab} onValueChange={(v) => setTab(v as InspectorTab)} className="flex min-h-0 flex-1 flex-col">
            <TabsList className="shrink-0 overflow-x-auto border-b px-4">
              <TabsTrigger value={download ? "download" : "package"} className={TAB}>
                {t("inspector.detailsTab")}
              </TabsTrigger>
              {download &&
                (isTorrent ? (
                  <TabsTrigger value="torrent" className={TAB}>{t("torrent.inspector.tab")}</TabsTrigger>
                ) : (
                  <TabsTrigger value="mirrors" className={TAB} disabled={!canMirror}>{t("mirrors.tab")}</TabsTrigger>
                ))}
              {download && inArchive && (
                <TabsTrigger
                  value="archive"
                  className={TAB}
                >
                  {t("extraction.archiveTab")}
                </TabsTrigger>
              )}
              <TabsTrigger value="activity" className={TAB}>{t("activity.tab")}</TabsTrigger>
            </TabsList>

            <TabsContent value="package" className="min-h-0 flex-1">
              {target.kind === "multi" ? (
                <MultiSelection ids={target.ids} />
              ) : target.kind === "package" ? (
                <PackageTab key={target.pkg.id} pkg={target.pkg} />
              ) : null}
            </TabsContent>
            <TabsContent value="download" className="min-h-0 flex-1">
              {download && <DownloadTab download={download} />}
            </TabsContent>
            <TabsContent value="mirrors" className="min-h-0 flex-1">
              {download && canMirror && <MirrorsTab download={download} />}
            </TabsContent>
            <TabsContent value="torrent" className="min-h-0 flex-1">
              {download && isTorrent && <TorrentTab download={download} />}
            </TabsContent>
            <TabsContent value="archive" className="min-h-0 flex-1">
              {download && inArchive && <ArchiveTab downloadId={download.id} />}
            </TabsContent>
            <TabsContent value="activity" className="min-h-0 flex-1">
              <ActivityTab downloadIds={activityIds} archiveKeys={activityKeys} />
            </TabsContent>
          </Tabs>
        </>
      )}
    </section>
  );
}
