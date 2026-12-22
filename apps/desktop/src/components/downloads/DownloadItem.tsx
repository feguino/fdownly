import { selectContextDownload } from "@/lib/workspace-selection";
import { usePackageStore } from "@/stores/packages";
import { DetailedRowMenu } from "./detailed/DetailedRowMenu";
import { canRelocate, moveDownloadTo } from "@/lib/relocate-actions";
import { openRenameDialog } from "@/components/dialogs/RenameDownloadDialog";
import { AlertCircle as FailedIcon, CheckCircle2 as DoneIcon, Clock as WaitingIcon } from "@/components/ui/icons";
import { canFinishRecording, canRenew, finishRecording, isRecording, renewLink } from "@/lib/download-actions";
import { removeDownload } from "@/lib/download-actions";
import { canPlay } from "@/lib/playback";
import { useUIStore } from "@/stores/ui";
import { appColor } from "@/lib/app-colors";
import { useState, useCallback, useEffect } from "react";
import { motion, AnimatePresence } from "framer-motion";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";
import {
  Film,
  Pause,
  Play,
  MoreVertical,
  Stop,
  type AppIcon,
  FolderOpen,
  Trash2,
  ExternalLink,
  Info,
  Copy,
  RefreshCw,
  Square,
  ListTodo,
  Gauge,
  ChevronDown,
  CheckSquare,
  FolderSearch,
  ClipboardCopy,
  Pencil,
  FolderInput,
} from "@/components/ui/icons";
import { Progress } from "@/components/ui/progress";
import { FileTypeTile } from "./FileTypeTile";
import { DownloadDetails, type DetailsAction } from "./DownloadDetails";
import { progressTone } from "@/lib/progress-tone";
import { Checkbox } from "@/components/ui/checkbox";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
} from "@/components/ui/context-menu";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
} from "@/components/ui/dropdown-menu";
import { DeleteConfirmDialog } from "@/components/dialogs/DeleteConfirmDialog";
import { useDownloadStore } from "@/stores/downloads";
import { useQueuesArray, translateQueueName } from "@/stores/queues";
import { useViewPreferences } from "@/stores/view-preferences";
import { formatBytes, formatSpeed } from "@/lib/utils";
import { detailSentence, progressPct, statusText, statusTone } from "@/lib/download-view";
import { useSettingsStore } from "@/stores/settings";
import { DEFAULT_TORRENT_SETTINGS } from "@/types";
import { moveDownloadsToQueue, openDownloadedFile, showDownloadInFolder, copyFilePath, isSeeding, stopSeeding, wantsToShare } from "@/lib/download-actions";
import { cn } from "@/lib/utils";
import { DownloadInfoDialog } from "@/components/dialogs/DownloadInfoDialog";
import { useFileDrag, canDragDownload } from "@/hooks/useFileDrag";
import type { Download } from "@/types";

/**
 * DownloadItem is a component that displays information about a single download.
 * It shows the download's status, progress, and allows users to interact with it.
 * @returns A React component representing a download item with actions and details.
 */

// Check if we're in Tauri context
const isTauri = () => typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__ !== undefined;

interface DownloadItemProps {
  download: Download & { speed?: number; eta?: number | null };
  isFocused?: boolean;
}

export function DownloadItem({ download, isFocused = false }: DownloadItemProps) {
  const { t } = useTranslation();
  const { selectedIds, setSelected, toggleSelected, updateStatus, setFocusedId } = useDownloadStore();
  const isSelected = selectedIds.has(download.id);
  const isSelectionMode = selectedIds.size > 0; // Selection mode is active when any items are selected
  const queues = useQueuesArray();
  const seedRatio = useSettingsStore((s) => s.settings.torrent?.seed_ratio ?? DEFAULT_TORRENT_SETTINGS.seed_ratio);
  const [showInfoDialog, setShowInfoDialog] = useState(false);
  const isExpanded = useViewPreferences((s) => s.openDetails.includes(download.id));
  const toggleDetails = useViewPreferences((s) => s.toggleDetails);
  const compact = useViewPreferences((s) => s.density === "compact");
  const [showRemoveDialog, setShowRemoveDialog] = useState(false);

  // File drag-out support for completed downloads
  const { handleDragStart: handleFileDragStart, isSupported: isDragSupported } = useFileDrag({
    onDragEnd: (dropped) => {
      if (dropped) {
        toast.success(t('toasts.fileDropped'));
      }
    },
  });
  const canDrag = canDragDownload(download) && isDragSupported;

  const [fileExists, setFileExists] = useState<boolean | null>(null);

  const showProgress = download.status === "downloading" || download.status === "paused";
  const pct = showProgress ? progressPct(download) : null;
  const StatusIcon = { completed: DoneIcon, failed: FailedIcon, paused: Pause, queued: WaitingIcon,
    pending: WaitingIcon, downloading: null, deleted: null, cancelled: Stop }[download.status];

  // Get effective speed limit for display
  const effectiveSpeedLimit = download.speed_limit || null;

  // Check if file exists for completed downloads
  useEffect(() => {
    if (isTauri() && download.status === "completed" && fileExists === null) {
      const checkFile = async () => {
        try {
          const exists = await invoke<boolean>("file_exists", { 
            path: `${download.destination}/${download.filename}` 
          });
          setFileExists(exists);
        } catch (err) {
          console.error("Failed to check file existence:", err);
          setFileExists(true); // Assume exists on error
        }
      };
      checkFile();
    }
  }, [download.status, download.destination, download.filename, fileExists]);


  const handlePause = useCallback(async (e?: React.MouseEvent) => {
    e?.stopPropagation();
    // Update local state immediately
    updateStatus(download.id, "paused", null);
    
    if (isTauri()) {
      try {
        await invoke("pause_download", { id: download.id });
        toast.success(t('toasts.downloadPaused'));
      } catch (err) {
        console.error("Failed to pause download:", err);
        // Revert on failure
        updateStatus(download.id, "downloading", null);
        toast.error(t('toasts.pauseFailed'));
      }
    }
  }, [download.id, updateStatus, t]);

  const handleResume = useCallback(async (e?: React.MouseEvent) => {
    e?.stopPropagation();
    // Update local state immediately
    updateStatus(download.id, "downloading", null);
    
    if (isTauri()) {
      try {
        await invoke("resume_download", { id: download.id });
        toast.success(t('toasts.downloadResumed'));
      } catch (err) {
        console.error("Failed to resume download:", err);
        // Revert on failure
        updateStatus(download.id, "paused", null);
        toast.error(t('toasts.resumeFailed'));
      }
    }
  }, [download.id, updateStatus, t]);

  const handleCancel = useCallback(async (e?: React.MouseEvent) => {
    e?.stopPropagation();
    if (isTauri()) {
      try {
        await invoke("cancel_download", { id: download.id });
        toast.success(t('toasts.downloadCancelled'));
      } catch (err) {
        console.error("Failed to cancel download:", err);
        toast.error(t('toasts.cancelFailed'));
      }
    }
    updateStatus(download.id, "cancelled", null);
  }, [download.id, updateStatus, t]);

  const handleRemove = useCallback(async (e?: React.MouseEvent) => {
    e?.stopPropagation();
    // Show the dialog
    setShowRemoveDialog(true);
  }, []);

  const handleCopyUrl = useCallback(async (e?: React.MouseEvent) => {
    e?.stopPropagation();
    try {
      await navigator.clipboard.writeText(download.url);
      toast.success(t('toasts.urlCopied'));
    } catch {
      toast.error(t('toasts.copyUrlFailed'));
    }
  }, [download.url, t]);

  const handleOpenFolder = useCallback(async (e?: React.MouseEvent) => {
    e?.stopPropagation();
    if (isTauri()) {
      try {
        // Open the destination folder using our custom command
        await invoke("open_folder", { path: download.destination });
      } catch (err) {
        console.error("Failed to open folder:", err);
        toast.error(t('toasts.openFolderFailed'));
      }
    } else {
      toast.info(t('toasts.openFolderDesktopOnly'));
    }
  }, [download.destination, t]);

  const handleOpenFile = useCallback((e?: React.MouseEvent) => {
    e?.stopPropagation();
    void openDownloadedFile(download);
  }, [download]);

  const handleShowInFolder = useCallback((e?: React.MouseEvent) => {
    e?.stopPropagation();
    void showDownloadInFolder(download);
  }, [download]);

  const handleShowInfo = useCallback((e?: React.MouseEvent) => {
    e?.stopPropagation();
    setShowInfoDialog(true);
  }, []);

  const handleRedownload = useCallback(async (e?: React.MouseEvent) => {
    e?.stopPropagation();
    
    if (isTauri()) {
      try {
        // Retry the existing download instead of creating a new one
        await invoke("retry_download", { id: download.id });
        toast.success(t('toasts.downloadRestarted'));
      } catch (err) {
        console.error("Failed to retry download:", err);
        toast.error(t('toasts.restartFailed'));
      }
    } else {
      // Fallback: just update status to pending
      updateStatus(download.id, "pending", null);
      toast.info(t('toasts.queuedForRetry'));
    }
  }, [download.id, updateStatus, t]);

  const handleMoveToQueue = useCallback(async (newQueueId: string) => {
    if (await moveDownloadsToQueue([download.id], newQueueId)) toast.success(t('toasts.movedToQueue'));
  }, [download.id, t]);

  /** The state's main action, shared by the row button and the details panel. */
  const primaryDetailsAction = (): DetailsAction | null => {
    const action = (icon: AppIcon, label: string, run: () => void): DetailsAction => ({ icon, label, onClick: run });
    if (wantsToShare(download)) return action(Stop, t('torrent.stopSeeding'), () => void stopSeeding(download));
    if (isRecording(download) && canFinishRecording(download)) return action(Stop, t('live.finish'), () => void finishRecording(download));
    switch (download.status) {
      case "downloading":
        return action(Pause, t('common.pause'), () => void handlePause());
      case "paused":
        return action(Play, t('common.resume'), () => void handleResume());
      case "queued":
      case "pending":
        return action(Play, t('downloadItem.startNow'), () => void handleResume());
      case "failed":
        return action(RefreshCw, t('common.retry'), () => void handleRedownload());
      case "cancelled":
        return action(RefreshCw, t('downloadItem.redownload'), () => void handleRedownload());
      case "completed":
        return action(ExternalLink, t('downloadItem.openFile'), () => handleOpenFile());
      default:
        return null;
    }
  };

  /** Row button: bordered in comfortable rows, borderless in compact ones. */
  const cardButtonClass = cn(
    "inline-flex shrink-0 items-center justify-center rounded-md text-foreground/85 transition-colors hover:bg-accent hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
    compact ? "h-7 w-7" : "h-8 w-8 border bg-card"
  );
  const cardButton = (Icon: AppIcon, label: string, onClick: (e: React.MouseEvent) => void, tone = "") => (
    <button
      type="button"
      className={cn(cardButtonClass, tone)}
      onClick={(e) => {
        e.stopPropagation();
        onClick(e);
      }}
      title={label}
      aria-label={label}
    >
      <Icon className="h-4 w-4" />
    </button>
  );

  const renderPrimaryAction = () => {
    const primary = primaryDetailsAction();
    if (primary && !compact && download.status === "failed") {
      return <button type="button" className={cn(cardButtonClass, "w-auto gap-2 px-3 border-flow/50 text-flow-foreground text-sm font-medium")}
        onClick={(e) => { e.stopPropagation(); primary.onClick(); }}>
        <RefreshCw className="h-4 w-4" />{primary.label}
      </button>;
    }
    return primary ? cardButton(primary.icon, primary.label, () => primary.onClick(),
      showProgress ? "border-flow/50 text-flow-foreground" : "") : null;
  };

  // Menu items for both context menu and dropdown
  const renderMenuItems = (isDropdown: boolean) => {
    const MenuItem = isDropdown ? DropdownMenuItem : ContextMenuItem;
    const MenuSeparator = isDropdown ? DropdownMenuSeparator : ContextMenuSeparator;
    const MenuSub = isDropdown ? DropdownMenuSub : ContextMenuSub;
    const MenuSubTrigger = isDropdown ? DropdownMenuSubTrigger : ContextMenuSubTrigger;
    const MenuSubContent = isDropdown ? DropdownMenuSubContent : ContextMenuSubContent;

    return (
      <>
        {/* Status-specific actions */}
        {download.status === "completed" && (
          <>
            <MenuItem onClick={handleOpenFile}>
              <ExternalLink className="h-4 w-4 mr-2" />
              {t('downloadItem.openFile')}
            </MenuItem>
            <MenuItem onClick={handleShowInFolder}>
              <FolderSearch className="h-4 w-4 mr-2" />
              {t('downloadItem.showInFolder')}
            </MenuItem>
            <MenuItem onClick={() => void copyFilePath(download)}>
              <ClipboardCopy className="h-4 w-4 mr-2" />
              {t('downloadItem.copyFilePath')}
            </MenuItem>
            <MenuItem onClick={handleOpenFolder}>
              <FolderOpen className="h-4 w-4 mr-2" />
              {t('categories.openFolder')}
            </MenuItem>
            <MenuSeparator />
          </>
        )}

        {canPlay(download) && (
          <MenuItem onClick={() => useUIStore.getState().setPlaying(download.id)}>
            <Film className="me-2 h-4 w-4" />
            {t('player.play')}
          </MenuItem>
        )}

        {canFinishRecording(download) && (
          <MenuItem onClick={() => void finishRecording(download)}>
            <Stop className="me-2 h-4 w-4" />
            {t('live.finish')}
          </MenuItem>
        )}

        {download.status === "downloading" && (
          <MenuItem onClick={handlePause}>
            <Pause className="h-4 w-4 mr-2" />
            {t('common.pause')}
          </MenuItem>
        )}

        {isSeeding(download) && (
          <MenuItem onClick={() => void stopSeeding(download)}>
            <Square className="h-4 w-4 mr-2" />
            {t('torrent.stopSeeding')}
          </MenuItem>
        )}

        {download.status === "paused" && (
          <MenuItem onClick={handleResume}>
            <Play className="h-4 w-4 mr-2" />
            {t('common.resume')}
          </MenuItem>
        )}

        {download.status === "failed" && (
          <MenuItem onClick={handleRedownload}>
            <RefreshCw className="h-4 w-4 mr-2" />
            {t('downloadItem.retryDownload')}
          </MenuItem>
        )}

        {download && canRenew(download) && (
          <MenuItem onClick={() => void renewLink(download)}>
            <RefreshCw className="me-2 h-4 w-4" />
            Renew link from browser
          </MenuItem>
        )}
        {download.status === "cancelled" && (
          <MenuItem onClick={handleRedownload}>
            <RefreshCw className="h-4 w-4 mr-2" />
            {t('downloadItem.redownload')}
          </MenuItem>
        )}

        {(download.status === "downloading" || download.status === "paused") && (
          <MenuItem onClick={handleCancel}>
            <Square className="h-4 w-4 mr-2" />
            {t('downloadItem.stopDownload')}
          </MenuItem>
        )}

        {(download.status === "queued" || download.status === "pending") && (
          <MenuItem onClick={handleResume}>
            <Play className="h-4 w-4 mr-2" />
            {t('downloadItem.startNow')}
          </MenuItem>
        )}

        {canRelocate(download) && (
          <>
            <MenuSeparator />
            <MenuItem onClick={() => openRenameDialog(download.id)}>
              <Pencil className="h-4 w-4 mr-2" />
              {t('relocate.renameAction')}
            </MenuItem>
            <MenuItem onClick={() => void moveDownloadTo(download)}>
              <FolderInput className="h-4 w-4 mr-2" />
              {t('relocate.moveAction')}
            </MenuItem>
          </>
        )}

        <MenuSeparator />

        {/* Info */}
        <MenuItem onClick={handleShowInfo}>
          <Info className="h-4 w-4 mr-2" />
          {t('downloadItem.showInfo')}
        </MenuItem>

        {/* Copy URL */}
        <MenuItem onClick={handleCopyUrl}>
          <Copy className="h-4 w-4 mr-2" />
          {t('downloadItem.copyUrl')}
        </MenuItem>

        {/* Move to Queue */}
        <MenuSub>
          <MenuSubTrigger>
            <ListTodo className="h-4 w-4 mr-2" />
            {t('toolbar.moveToQueue')}
          </MenuSubTrigger>
          <MenuSubContent>
            {queues.map((q) => (
              <MenuItem
                key={q.id}
                onClick={() => handleMoveToQueue(q.id)}
                className={q.id === download.queue_id ? "bg-accent" : ""}
              >
                <div
                  className="w-3 h-3 rounded-full mr-2"
                  style={{ backgroundColor: appColor(q.color) }}
                />
                {translateQueueName(q.name)}
              </MenuItem>
            ))}
          </MenuSubContent>
        </MenuSub>

        <MenuSeparator />

        {/* Select option - enters selection mode */}
        <MenuItem onClick={() => toggleSelected(download.id)}>
          <CheckSquare className="h-4 w-4 mr-2" />
          {isSelected ? t('downloadItem.deselect') : t('downloadItem.select')}
        </MenuItem>

        {/* Remove option */}
        <MenuItem onClick={handleRemove} className="text-destructive focus:text-destructive">
          <Trash2 className="h-4 w-4 mr-2" />
          {t('common.remove')}
        </MenuItem>
      </>
    );
  };

  return (
    <>
      <ContextMenu>
        <ContextMenuTrigger asChild>
          <div
            data-download-item="true"
            draggable={canDrag}
            onDragStart={(e) => handleFileDragStart(e, download)}
            className={cn(
              "rounded-lg border bg-card transition-colors group hover:border-flow/40",
              isSelected && "border-primary bg-selected",
              isFocused && "ring-2 ring-ring ring-inset",
              canDrag && "cursor-grab active:cursor-grabbing",
            )}
            onContextMenu={() => selectContextDownload(download.id)}
          >
            {/* Main Row */}
            <div
              className={cn(
                "flex items-center cursor-pointer",
                compact ? "gap-2.5 px-2.5 py-1.5" : "gap-3.5 px-3.5 py-3"
              )}
              onClick={(e) => {
                if ((e.target as HTMLElement).closest('button, .checkbox, [role="checkbox"], [data-radix-dropdown-menu-trigger]')) return;

                setFocusedId(download.id);
                usePackageStore.getState().setActivePackageId(null);
                if (e.shiftKey || e.ctrlKey || e.metaKey) {
                  toggleSelected(download.id, e.shiftKey);
                } else {
                  setSelected([download.id]);
                }
              }}
            >
              {/* Checkbox - only visible in selection mode */}
              {isSelectionMode && (
                <Checkbox
                  className="checkbox"
                  checked={isSelected}
                  onCheckedChange={() => {
                    setFocusedId(download.id);
                    toggleSelected(download.id);
                  }}
                  onClick={(e) => e.stopPropagation()}
                />
              )}

              {/* File type */}
              <FileTypeTile filename={download.filename} isTorrent={!!download.torrent} size={compact ? "sm" : "md"} />

              {/* Name, status, percent; bar; one-line detail (compact: one line of columns) */}
              <div
                className={cn(
                  "flex-1 min-w-0 overflow-hidden",
                  compact && "grid grid-cols-[minmax(0,1fr)_minmax(48px,0.45fr)_40px_minmax(52px,80px)] items-center gap-3"
                )}
              >
                <div className="flex items-center gap-2 min-w-0">
                  <span className="min-w-0 truncate text-sm font-semibold" title={download.filename}>{download.filename}</span>
                  <span className={cn("inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-xs font-medium min-w-0", statusTone(download),
                    download.status === "completed" ? "bg-success/10" : download.status === "downloading" ? "bg-flow/10" :
                    download.status === "paused" ? "bg-warning/10" : download.status === "failed" ? "bg-destructive/10" : "bg-muted")}>
                    {StatusIcon && <StatusIcon className="h-3.5 w-3.5 shrink-0" aria-hidden />}
                    <span className="truncate">
                    {isSeeding(download) && download.torrent
                      ? t('workspace.sharingWith', { count: download.torrent.peers })
                      : statusText(download, t, seedRatio)}</span>
                  </span>
                  {download.status === "completed" && fileExists === false && (
                    <span className="shrink-0 text-[10px] font-medium px-1.5 py-0.5 rounded uppercase bg-warning/10 text-warning">
                      {t('downloadItem.moved')}
                    </span>
                  )}
                  {effectiveSpeedLimit && (
                    <span className="shrink-0 text-[10px] px-1.5 py-0.5 rounded bg-muted text-muted-foreground inline-flex items-center gap-1">
                      <Gauge className="h-3 w-3" />
                      {formatSpeed(effectiveSpeedLimit)}
                    </span>
                  )}
                  {!compact && pct !== null && (
                    <span className="ms-auto shrink-0 text-[13px] font-semibold tabular-nums">{Math.floor(pct)}%</span>
                  )}
                </div>

                {showProgress ? <div className={compact ? "" : "mt-1.5"}>
                  {pct !== null ? (
                    <Progress value={pct} className={compact ? "h-1" : "h-1.5"} indicatorClassName={progressTone(download.status)} />
                  ) : (
                    /* Indeterminate progress bar for unknown size */
                    <div className={cn("relative w-full overflow-hidden rounded-full bg-track", compact ? "h-1" : "h-1.5")}>
                      <div
                        className={cn(
                          "h-full rounded-full",
                          progressTone(download.status),
                          download.status === "downloading"
                            ? "animate-[indeterminate_1.5s_ease-in-out_infinite]"
                            : "w-1/4"
                        )}
                      />
                    </div>
                  )}
                </div> : compact && <span />}

                {compact ? (
                  <>
                    <span className="text-end text-[12.5px] font-semibold tabular-nums">
                      {pct !== null ? `${Math.floor(pct)}%` : ""}
                    </span>
                    <span className="truncate text-end text-[12.5px] tabular-nums text-muted-foreground">
                      {download.size ? formatBytes(download.size) : formatBytes(download.downloaded)}
                    </span>
                  </>
                ) : (
                  <p
                    className={cn(
                      "mt-1.5 truncate text-[13px]",
                      download.status === "failed" ? "text-destructive" : "text-muted-foreground"
                    )}
                    title={download.status === "failed" ? download.error ?? undefined : download.destination}
                  >
                    {detailSentence(download, t, seedRatio)}
                  </p>
                )}
              </div>

              {/* Actions: the state's main action, the folder, the menu, and the details toggle */}
              <div className={cn("flex items-center shrink-0", compact ? "gap-0.5 ps-1" : "gap-1.5 ps-2")}>
                {renderPrimaryAction()}
                {!compact && download.status !== "failed" && cardButton(FolderOpen, t('categories.openFolder'), handleOpenFolder)}
                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <button
                      type="button"
                      className={cn(cardButtonClass, !isSelected && "border-transparent text-muted-foreground group-hover:border-border focus-visible:border-border")}
                      onClick={(e) => e.stopPropagation()}
                      title={t('detailedView.moreActions')}
                      aria-label={t('detailedView.moreActions')}
                    >
                      <MoreVertical className="h-4 w-4" />
                    </button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end">
                    {renderMenuItems(true)}
                  </DropdownMenuContent>
                </DropdownMenu>
                <button
                  type="button"
                  className={cn(
                    "inline-flex shrink-0 items-center justify-center rounded-md text-muted-foreground transition-colors hover:bg-accent hover:text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                    compact ? "h-7 w-7" : "h-8 w-8"
                  )}
                  onClick={(e) => {
                    e.stopPropagation();
                    toggleDetails(download.id);
                  }}
                  aria-expanded={isExpanded}
                  title={isExpanded ? t('downloadItem.details.hide') : t('downloadItem.details.show')}
                  aria-label={isExpanded ? t('downloadItem.details.hide') : t('downloadItem.details.show')}
                >
                  <ChevronDown className={cn("h-4 w-4 transition-transform duration-200", isExpanded && "rotate-180")} />
                </button>
              </div>
            </div>

            {/* Details panel */}
            <AnimatePresence initial={false}>
              {isExpanded && (
                <motion.div
                  initial={{ height: 0, opacity: 0 }}
                  animate={{ height: "auto", opacity: 1 }}
                  exit={{ height: 0, opacity: 0 }}
                  transition={{ duration: 0.2 }}
                  className="overflow-hidden"
                >
                  <DownloadDetails
                    download={download}
                    primary={primaryDetailsAction()}
                    onOpenFolder={() => void handleOpenFolder()}
                    onShowInFolder={() => void handleShowInFolder()}
                    onCopyUrl={() => void handleCopyUrl()}
                    compact={compact}
                  />
                </motion.div>
              )}
            </AnimatePresence>
          </div>
        </ContextMenuTrigger>

        {/* Context Menu */}
        {isSelected && selectedIds.size > 1 ? (
          <DetailedRowMenu download={download} onShowInfo={() => handleShowInfo()} />
        ) : (
          <ContextMenuContent>{renderMenuItems(false)}</ContextMenuContent>
        )}
      </ContextMenu>

      {/* Info Dialog */}
      <DownloadInfoDialog
        open={showInfoDialog}
        onOpenChange={setShowInfoDialog}
        download={download}
      />

      {/* Remove Confirmation Dialog - now using the smart DeleteConfirmDialog */}
      <DeleteConfirmDialog
        open={showRemoveDialog}
        onOpenChange={setShowRemoveDialog}
        download={download}
        onConfirm={async (deleteFile) => {
          setShowRemoveDialog(false);
          
          await removeDownload(download, deleteFile);
        }}
      />
    </>
  );
}

