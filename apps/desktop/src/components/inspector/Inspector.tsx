import { useMemo } from "react";
import { useShallow } from "zustand/react/shallow";
import { useTranslation } from "react-i18next";
import { Folder, Download as DownloadIcon, X, FolderPlus, FolderInput, Archive, History, Network, Magnet } from "@/components/ui/icons";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Button } from "@/components/ui/button";
import { useDownloadStore } from "@/stores/downloads";
import { usePackageStore, usePackagesArray } from "@/stores/packages";
import { useViewPreferences, type InspectorTab } from "@/stores/view-preferences";
import { openCreatePackageDialog } from "@/components/dialogs/CreatePackageDialog";
import { assignToPackage } from "@/components/downloads/detailed/package-commands";
import { PackageTab } from "./PackageTab";
import { DownloadTab } from "./DownloadTab";
import { ArchiveTab } from "./ArchiveTab";
import { MirrorsTab } from "./MirrorsTab";
import { TorrentTab } from "./TorrentTab";
import { ActivityTab } from "./ActivityTab";
import { useExtractionStore } from "@/stores/extraction";
import type { DetailedDownload } from "@/components/downloads/detailed/DetailedCells";
import type { Package } from "@/types";

export type InspectorTarget =
  | { kind: "package"; pkg: Package }
  | { kind: "download"; download: DetailedDownload; pkg: Package | null }
  | { kind: "multi"; ids: string[] }
  | null;

/** What the inspector describes: a package header, one download, or a multi-selection. */
export function useInspectorTarget(): InspectorTarget {
  const selectedIds = useDownloadStore((s) => s.selectedIds);
  const downloads = useDownloadStore((s) => s.downloads);
  const activePackageId = usePackageStore((s) => s.activePackageId);
  const packages = usePackageStore((s) => s.packages);
  const membership = usePackageStore((s) => s.membership);

  return useMemo((): InspectorTarget => {
    if (activePackageId) {
      const pkg = packages.get(activePackageId);
      if (pkg) return { kind: "package", pkg };
    }
    if (selectedIds.size === 1) {
      const [id] = selectedIds;
      const download = downloads.get(id);
      if (download) {
        const pkgId = membership.get(id);
        return { kind: "download", download, pkg: (pkgId && packages.get(pkgId)) || null };
      }
    }
    if (selectedIds.size > 1) return { kind: "multi", ids: Array.from(selectedIds) };
    return null;
  }, [selectedIds, downloads, activePackageId, packages, membership]);
}

function MultiSelection({ ids }: { ids: string[] }) {
  const { t } = useTranslation();
  const packages = usePackagesArray();
  return (
    <div className="flex h-full flex-col items-start gap-3 px-4 py-4 text-xs">
      <p className="text-sm font-medium">{t("inspector.multiSelected", { count: ids.length })}</p>
      <div className="flex flex-wrap gap-2">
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
    </div>
  );
}

function NoPackage({ downloadId }: { downloadId: string }) {
  const { t } = useTranslation();
  return (
    <div className="flex h-full flex-col items-start gap-2 px-4 py-4 text-xs">
      <p className="text-muted-foreground">{t("inspector.standalone")}</p>
      <Button size="sm" variant="outline" onClick={() => openCreatePackageDialog([downloadId])}>
        <FolderPlus className="me-1.5 h-3.5 w-3.5" />
        {t("packages.createFromSelectionAction")}
      </Button>
    </div>
  );
}

export function Inspector({ target }: { target: Exclude<InspectorTarget, null> }) {
  const { t } = useTranslation();
  const preferred = useViewPreferences((s) => s.inspectorTab);
  const setTab = useViewPreferences((s) => s.setInspectorTab);
  const close = () => useViewPreferences.getState().setInspectorOpen(false);

  const hasDownload = target.kind === "download";
  const inArchive = useExtractionStore((s) => hasDownload && s.setByDownload.has(target.download.id));
  // Torrents get a Torrent tab where other downloads have Mirrors.
  const isTorrent = hasDownload && !!target.download.torrent;
  // Fall back when the preferred tab does not apply to this target.
  const tab: InspectorTab =
    preferred === "activity"
      ? "activity"
      : target.kind === "package" || !hasDownload
        ? "package"
        : isTorrent && (preferred === "mirrors" || preferred === "torrent")
          ? "torrent"
          : (preferred === "archive" && !inArchive) || preferred === "torrent" || (preferred === "mirrors" && /\.(m3u8|mpd)(\?|$)/i.test(target.download.url))
            ? "download"
            : preferred;
  // Streams (HLS/DASH) have no single file a mirror could serve; torrents have peers.
  const canMirror = hasDownload && !isTorrent && !/\.(m3u8|mpd)(\?|$)/i.test(target.download.url);

  // Activity scope: the download(s) described plus any archive sets they belong to.
  const activityIds = useMemo(
    () => (target.kind === "package" ? target.pkg.member_ids : target.kind === "download" ? [target.download.id] : target.ids),
    [target]
  );
  const activityKeys = useExtractionStore(
    useShallow((s) => Array.from(new Set(activityIds.map((id) => s.setByDownload.get(id)).filter((k): k is string => !!k))))
  );

  return (
    <section className="flex h-full flex-col bg-card" aria-label={t("inspector.label")}>
      <Tabs value={tab} onValueChange={(v) => setTab(v as InspectorTab)} className="flex h-full min-h-0 flex-col">
        <div className="flex items-center border-b px-2">
          <TabsList>
            <TabsTrigger value="package">
              <Folder className="h-3.5 w-3.5" />
              {t("packages.packageLabel")}
            </TabsTrigger>
            <TabsTrigger
              value="download"
              disabled={!hasDownload}
              title={hasDownload ? undefined : t("inspector.selectOneDownload")}
            >
              <DownloadIcon className="h-3.5 w-3.5" />
              {t("inspector.downloadTab")}
            </TabsTrigger>
            {isTorrent ? (
              <TabsTrigger value="torrent">
                <Magnet className="h-3.5 w-3.5" />
                {t("torrent.inspector.tab")}
              </TabsTrigger>
            ) : (
              <TabsTrigger
                value="mirrors"
                disabled={!canMirror}
                title={canMirror ? undefined : t("inspector.selectOneDownload")}
              >
                <Network className="h-3.5 w-3.5" />
                {t("mirrors.tab")}
              </TabsTrigger>
            )}
            <TabsTrigger
              value="archive"
              disabled={!inArchive}
              title={inArchive ? undefined : t("extraction.notArchive")}
            >
              <Archive className="h-3.5 w-3.5" />
              {t("extraction.archiveTab")}
            </TabsTrigger>
            <TabsTrigger value="activity">
              <History className="h-3.5 w-3.5" />
              {t("activity.tab")}
            </TabsTrigger>
          </TabsList>
          <Button variant="ghost" size="icon" className="ms-auto h-7 w-7" onClick={close} aria-label={t("inspector.close")} title={t("inspector.close")}>
            <X className="h-4 w-4" />
          </Button>
        </div>

        <TabsContent value="package" className="min-h-0 flex-1">
          {target.kind === "multi" ? (
            <MultiSelection ids={target.ids} />
          ) : target.pkg ? (
            <PackageTab key={target.pkg.id} pkg={target.pkg} />
          ) : target.kind === "download" ? (
            <NoPackage downloadId={target.download.id} />
          ) : null}
        </TabsContent>
        <TabsContent value="download" className="min-h-0 flex-1">
          {target.kind === "download" && <DownloadTab download={target.download} />}
        </TabsContent>
        <TabsContent value="mirrors" className="min-h-0 flex-1">
          {target.kind === "download" && canMirror && <MirrorsTab download={target.download} />}
        </TabsContent>
        <TabsContent value="torrent" className="min-h-0 flex-1">
          {target.kind === "download" && isTorrent && <TorrentTab download={target.download} />}
        </TabsContent>
        <TabsContent value="archive" className="min-h-0 flex-1">
          {target.kind === "download" && inArchive && <ArchiveTab downloadId={target.download.id} />}
        </TabsContent>
        <TabsContent value="activity" className="min-h-0 flex-1">
          <ActivityTab downloadIds={activityIds} archiveKeys={activityKeys} />
        </TabsContent>
      </Tabs>
    </section>
  );
}
