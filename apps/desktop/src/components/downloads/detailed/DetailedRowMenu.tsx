import { selectionMembers } from "@/lib/workspace-selection";
import { canFinishRecording, canRenew, finishRecording, renewLink } from "@/lib/download-actions";
import { canPlay } from "@/lib/playback";
import { appColor } from "@/lib/app-colors";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import {
  Film,
  Pause,
  Play,
  Stop,
  RefreshCw,
  Square,
  FolderOpen,
  ExternalLink,
  Copy,
  Info,
  ListTodo,
  Trash2,
  FolderPlus,
  FolderInput,
  FolderMinus,
  FolderSearch,
  ClipboardCopy,
  Pencil,
} from "@/components/ui/icons";
import { canRelocate, moveDownloadTo } from "@/lib/relocate-actions";
import { openRenameDialog } from "@/components/dialogs/RenameDownloadDialog";
import { usePackageStore, usePackagesArray } from "@/stores/packages";
import { openCreatePackageDialog } from "@/components/dialogs/CreatePackageDialog";
import { assignToPackage, removeFromPackage } from "./package-commands";
import { applyPriority, PriorityLabel } from "@/components/downloads/PrioritySelect";
import { PRIORITIES } from "@/types";
import { Gauge, PackageOpen, Archive } from "@/components/ui/icons";
import {
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
} from "@/components/ui/context-menu";
import { useQueuesArray, translateQueueName } from "@/stores/queues";
import { useDownloadStore } from "@/stores/downloads";
import { useUIStore } from "@/stores/ui";
import {
  pauseDownload,
  stopSeeding,
  isSeeding,
  resumeDownload,
  retryDownload,
  cancelDownload,
  copyDownloadUrl,
  openDownloadFolder,
  showDownloadInFolder,
  openDownloadedFile,
  copyFilePath,
  moveDownloadsToQueue,
} from "@/lib/download-actions";
import type { Download } from "@/types";
import { useExtractionStore, tasksForSet } from "@/stores/extraction";
import { useViewPreferences } from "@/stores/view-preferences";
import { extractSet, extractAllFor, extractableSets } from "@/components/extraction/extraction-commands";
import { extractBlocker } from "@/components/extraction/unpack-model";

/** Multi-selection: extract each eligible archive set once (design.md §12.3). */
function BatchExtractItem({ ids }: { ids: string[] }) {
  const { t } = useTranslation();
  // Re-render when sets or tasks change.
  useExtractionStore((s) => s.sets);
  useExtractionStore((s) => s.tasks);
  const count = extractableSets(ids).length;
  if (count === 0) return null;
  return (
    <>
      <ContextMenuSeparator />
      <ContextMenuItem onClick={() => void extractAllFor(ids)}>
        <PackageOpen className="me-2 h-4 w-4" />
        {t("extraction.actions.extractN", { count })}
      </ContextMenuItem>
    </>
  );
}

/** Extract / Archive details for a download that belongs to a detected archive set. */
function ArchiveMenuItems({ download }: { download: Download }) {
  const { t } = useTranslation();
  const key = useExtractionStore((s) => s.setByDownload.get(download.id));
  const set = useExtractionStore((s) => s.sets.find((x) => x.key === key));
  const tasks = useExtractionStore((s) => s.tasks);
  if (!set) return null;
  const blocker = extractBlocker(set, tasksForSet(tasks, set.key)[0], t);
  const showDetails = () => {
    useDownloadStore.getState().setSelected([download.id]);
    const prefs = useViewPreferences.getState();
    prefs.setInspectorOpen(true);
    prefs.setInspectorTab("archive");
  };
  return (
    <>
      <ContextMenuItem disabled={blocker !== null} onClick={() => extractSet(set)} title={blocker ?? undefined}>
        <PackageOpen className="me-2 h-4 w-4" />
        {t("extraction.actions.extract")}
      </ContextMenuItem>
      <ContextMenuItem onClick={showDetails}>
        <Archive className="me-2 h-4 w-4" />
        {t("extraction.archiveTab")}
      </ContextMenuItem>
    </>
  );
}

interface DetailedRowMenuProps {
  download: Download;
  onShowInfo: (d: Download) => void;
}

/** Commands apply to the whole selection when the clicked row is part of it, else just the row. */
function useMenuTargets(download: Download): Download[] {
  const selectedIds = useDownloadStore((s) => s.selectedIds);
  const downloads = useDownloadStore((s) => s.downloads);
  const selectedPackageIds = usePackageStore((s) => s.selectedPackageIds);
  const packages = usePackageStore((s) => s.packages);
  const detailed = useViewPreferences((s) => s.viewMode === "detailed");
  if (!selectedIds.has(download.id) || (selectedIds.size === 1 && (!detailed || !selectedPackageIds.size))) {
    return [downloads.get(download.id) ?? download];
  }
  return (detailed ? selectionMembers(selectedIds, selectedPackageIds, packages) : Array.from(selectedIds))
    .map((id) => downloads.get(id))
    .filter((d): d is Download => d !== undefined);
}

const canResume = (d: Download) => ["paused", "queued", "pending"].includes(d.status);
const canRetry = (d: Download) => d.status === "failed" || d.status === "cancelled";
const canStop = (d: Download) => ["downloading", "paused", "queued", "pending"].includes(d.status);

export function DetailedRowMenu({ download, onShowInfo }: DetailedRowMenuProps) {
  const targets = useMenuTargets(download);
  return <DownloadSelectionMenu targets={targets} onShowInfo={onShowInfo} />;
}

export function DownloadSelectionMenu({ targets, onShowInfo }: { targets: Download[]; onShowInfo: (d: Download) => void }) {
  const { t } = useTranslation();
  const queues = useQueuesArray();
  const packages = usePackagesArray();
  const membership = usePackageStore((s) => s.membership);
  const single = targets.length === 1 ? targets[0] : null;

  const pausable = targets.filter((d) => d.status === "downloading");
  const seeding = targets.filter(isSeeding);
  const resumable = targets.filter(canResume);
  const retryable = targets.filter(canRetry);
  const stoppable = targets.filter(canStop);
  const suffix = targets.length > 1 ? ` (${targets.length})` : "";

  const moveToQueue = async (queueId: string) => {
    if (await moveDownloadsToQueue(targets.map((d) => d.id), queueId)) {
      toast.success(t("toasts.movedToQueueN", { n: targets.length }));
    }
  };

  const requestRemove = () => {
    // Bulk dialog reads the current selection; make sure it matches the targets.
    usePackageStore.getState().setActivePackageId(null);
    useDownloadStore.getState().setSelected(targets.map((d) => d.id));
    useUIStore.getState().setShowBulkDeleteDialog(true);
  };

  return (
    <ContextMenuContent className="w-56">
      {single && canPlay(single) && (
        <ContextMenuItem onClick={() => useUIStore.getState().setPlaying(single.id)}>
          <Film className="me-2 h-4 w-4" />
          {t("player.play")}
        </ContextMenuItem>
      )}
      {single && canFinishRecording(single) && (
        <ContextMenuItem onClick={() => void finishRecording(single)}>
          <Stop className="me-2 h-4 w-4" />
          {t("live.finish")}
        </ContextMenuItem>
      )}
      {pausable.length > 0 && (
        <ContextMenuItem onClick={() => pausable.forEach(pauseDownload)}>
          <Pause className="me-2 h-4 w-4" />
          {t("common.pause")}
          {pausable.length > 1 && ` (${pausable.length})`}
        </ContextMenuItem>
      )}
      {seeding.length > 0 && (
        <ContextMenuItem onClick={() => seeding.forEach(stopSeeding)}>
          <Square className="me-2 h-4 w-4" />
          {t("torrent.stopSeeding")}
          {seeding.length > 1 && ` (${seeding.length})`}
        </ContextMenuItem>
      )}
      {resumable.length > 0 && (
        <ContextMenuItem onClick={() => resumable.forEach(resumeDownload)}>
          <Play className="me-2 h-4 w-4" />
          {t("common.resume")}
          {resumable.length > 1 && ` (${resumable.length})`}
        </ContextMenuItem>
      )}
      {retryable.length > 0 && (
        <ContextMenuItem onClick={() => retryable.forEach(retryDownload)}>
          <RefreshCw className="me-2 h-4 w-4" />
          {t("downloadItem.retryDownload")}
          {retryable.length > 1 && ` (${retryable.length})`}
        </ContextMenuItem>
      )}
      {single && canRenew(single) && (
          <ContextMenuItem onClick={() => void renewLink(single)}>
            <RefreshCw className="me-2 h-4 w-4" />
            Renew link from browser
          </ContextMenuItem>
        )}
        {stoppable.length > 0 && (
        <ContextMenuItem onClick={() => stoppable.forEach(cancelDownload)}>
          <Square className="me-2 h-4 w-4" />
          {t("downloadItem.stopDownload")}
          {stoppable.length > 1 && ` (${stoppable.length})`}
        </ContextMenuItem>
      )}

      {single && (
        <>
          <ContextMenuSeparator />
          {single.status === "completed" && (
            <>
              <ContextMenuItem onClick={() => openDownloadedFile(single)}>
                <ExternalLink className="me-2 h-4 w-4" />
                {t("downloadItem.openFile")}
              </ContextMenuItem>
              <ContextMenuItem onClick={() => showDownloadInFolder(single)}>
                <FolderSearch className="me-2 h-4 w-4" />
                {t("downloadItem.showInFolder")}
              </ContextMenuItem>
              <ContextMenuItem onClick={() => copyFilePath(single)}>
                <ClipboardCopy className="me-2 h-4 w-4" />
                {t("downloadItem.copyFilePath")}
              </ContextMenuItem>
            </>
          )}
          {canRelocate(single) && (
            <>
              <ContextMenuItem onClick={() => openRenameDialog(single.id)}>
                <Pencil className="me-2 h-4 w-4" />
                {t("relocate.renameAction")}
              </ContextMenuItem>
              <ContextMenuItem onClick={() => void moveDownloadTo(single)}>
                <FolderInput className="me-2 h-4 w-4" />
                {t("relocate.moveAction")}
              </ContextMenuItem>
            </>
          )}
          <ContextMenuItem onClick={() => openDownloadFolder(single)}>
            <FolderOpen className="me-2 h-4 w-4" />
            {t("categories.openFolder")}
          </ContextMenuItem>
          <ContextMenuItem onClick={() => copyDownloadUrl(single)}>
            <Copy className="me-2 h-4 w-4" />
            {t("downloadItem.copyUrl")}
          </ContextMenuItem>
          <ContextMenuItem onClick={() => onShowInfo(single)}>
            <Info className="me-2 h-4 w-4" />
            {t("downloadItem.showInfo")}
          </ContextMenuItem>
          <ArchiveMenuItems download={single} />
        </>
      )}
      {!single && <BatchExtractItem ids={targets.map((d) => d.id)} />}

      <ContextMenuSeparator />
      <ContextMenuSub>
        <ContextMenuSubTrigger>
          <ListTodo className="me-2 h-4 w-4" />
          {t("toolbar.moveToQueue")}
        </ContextMenuSubTrigger>
        <ContextMenuSubContent>
          {queues.map((q) => (
            <ContextMenuItem key={q.id} onClick={() => moveToQueue(q.id)}>
              <span className="me-2 h-2 w-2 rounded-full" style={{ backgroundColor: appColor(q.color) }} />
              {translateQueueName(q.name)}
            </ContextMenuItem>
          ))}
        </ContextMenuSubContent>
      </ContextMenuSub>

      <ContextMenuSub>
        <ContextMenuSubTrigger>
          <Gauge className="me-2 h-4 w-4" />
          {t("detailedView.columns.priority")}
        </ContextMenuSubTrigger>
        <ContextMenuSubContent>
          {PRIORITIES.map((p) => (
            <ContextMenuItem key={p} onClick={() => void applyPriority(targets.map((d) => d.id), p)}>
              <PriorityLabel priority={p} />
            </ContextMenuItem>
          ))}
        </ContextMenuSubContent>
      </ContextMenuSub>

      <ContextMenuSeparator />
      <ContextMenuItem onClick={() => openCreatePackageDialog(targets.map((d) => d.id))}>
        <FolderPlus className="me-2 h-4 w-4" />
        {t("packages.createFromSelectionAction")}
      </ContextMenuItem>
      {packages.length > 0 && (
        <ContextMenuSub>
          <ContextMenuSubTrigger>
            <FolderInput className="me-2 h-4 w-4" />
            {t("packages.moveToPackage")}
          </ContextMenuSubTrigger>
          <ContextMenuSubContent className="max-h-80 overflow-y-auto">
            {packages.map((p) => (
              <ContextMenuItem
                key={p.id}
                disabled={targets.every((d) => membership.get(d.id) === p.id)}
                onClick={() => assignToPackage(targets.map((d) => d.id), p)}
              >
                {p.name}
              </ContextMenuItem>
            ))}
          </ContextMenuSubContent>
        </ContextMenuSub>
      )}
      {targets.some((d) => membership.has(d.id)) && (
        <ContextMenuItem onClick={() => removeFromPackage(targets.filter((d) => membership.has(d.id)).map((d) => d.id))}>
          <FolderMinus className="me-2 h-4 w-4" />
          {t("packages.removeFromPackage")}
        </ContextMenuItem>
      )}

      <ContextMenuSeparator />
      <ContextMenuItem onClick={requestRemove} className="text-destructive focus:text-destructive">
        <Trash2 className="me-2 h-4 w-4" />
        {t("common.remove")}
        {suffix}…
      </ContextMenuItem>
    </ContextMenuContent>
  );
}
