import { appColor } from "@/lib/app-colors";
import {
  Plus,
  AddSquare,
  Trash2,
  QueueList,
  Settings2,
  Stop,
  Wrench,
  FolderDown,
  ClipboardPaste,
  Download as DownloadIcon,
  Upload,
  Play,
  Pause,
  CheckCircle,
  AlertCircle,
  Bug,
  RefreshCw,
  Database,
  FileDown,
  FileUp,
} from "@/components/ui/icons";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useUIStore } from "@/stores/ui";
import { useDownloadStore, useFilteredDownloads } from "@/stores/downloads";
import { useQueuesArray, translateQueueName } from "@/stores/queues";
import { useSettingsStore } from "@/stores/settings";
import { parseUrls } from "@/lib/utils";
import { setPendingClipboardUrls } from "@/lib/events";
import { UpdateBadge } from "@/components/UpdateNotification";
import { importMetalinkFile } from "@/lib/metalink-import";
import { exportLinksToFile, importLinksFromFile } from "@/lib/link-collector";
import { exportDownloads, importDownloads, pauseAllQueues, pauseQueue, startAllQueues, startQueue } from "@/lib/app-actions";
import { stopDownloads, isStoppable } from "@/lib/download-actions";
import { MenuButton } from "./MenuButton";
import { OrderControls } from "./OrderControls";

const isTauri = () =>
  typeof window !== "undefined" &&
  (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !==
    undefined;

export function MenuBar() {
  const { t } = useTranslation();
  const {
    setShowNewDownloadDialog,
    setShowBatchImportDialog,
    setShowQueueManagerDialog,
    setShowSettingsDialog,
    setShowBulkDeleteDialog,
    openConfirmDialog,
  } = useUIStore();

  const { selectedIds, removeDownload } = useDownloadStore();
  const downloads = useFilteredDownloads();
  const queues = useQueuesArray();
  const devMode = useSettingsStore((s) => s.settings.dev_mode);

  const canStartAny = downloads.some(
    (d) => d.status === "paused" || d.status === "queued" || d.status === "pending"
  );
  const canPauseAny = downloads.some((d) => d.status === "downloading");

  const startableQueues = queues.filter((q) =>
    downloads.some(
      (d) =>
        d.queue_id === q.id &&
        (d.status === "paused" || d.status === "queued" || d.status === "pending")
    )
  );
  const pausableQueues = queues.filter((q) =>
    downloads.some((d) => d.queue_id === q.id && d.status === "downloading")
  );

  const hasCompletedDownloads = downloads.some((d) => d.status === "completed");
  const hasFailedDownloads = downloads.some((d) => d.status === "failed");
  const hasSelection = selectedIds.size > 0;
  const canStopAny = downloads.some(isStoppable);
  const selectedDownloads = () => {
    const all = useDownloadStore.getState().downloads;
    return Array.from(selectedIds).map((id) => all.get(id)).filter((d) => d !== undefined);
  };
  const canStopSelected = hasSelection && selectedDownloads().some(isStoppable);

  /** Tools → Export links (DL-010): the selected downloads, or all of them. URLs and names only. */
  const exportDownloadLinks = () => {
    const all = Array.from(useDownloadStore.getState().downloads.values());
    const chosen = hasSelection ? all.filter((d) => selectedIds.has(d.id)) : all;
    return exportLinksToFile(
      chosen.map((d) => ({ url: d.url, filename: d.filename, size: d.size, status: d.status })),
      "fdownly-downloads.txt"
    );
  };

  const handleAddFromClipboard = async () => {
    try {
      const text = await navigator.clipboard.readText();
      const urls = parseUrls(text);
      if (urls.length === 0) {
        toast.info(t('toasts.noUrlsInClipboard'));
        return;
      }
      setPendingClipboardUrls(urls);

      if (urls.length === 1) {
        setShowNewDownloadDialog(true);
      } else {
        setShowBatchImportDialog(true);
      }
    } catch (error) {
      console.error("Failed to read clipboard:", error);
      toast.error(t('toasts.clipboardReadFailed'));
    }
  };

  const handleDeleteSelected = () => {
    if (selectedIds.size === 0) return;
    setShowBulkDeleteDialog(true);
  };

  const handleStartAll = () => void startAllQueues();
  const handlePauseAll = () => void pauseAllQueues();

  const handleClearCompleted = async () => {
    const completedDownloads = downloads.filter((d) => d.status === "completed");
    if (completedDownloads.length === 0) return;

    openConfirmDialog({
      title: t('menu.confirmClearCompleted.title'),
      description: t('menu.confirmClearCompleted.description', { n: completedDownloads.length }),
      confirmLabel: t('common.clear'),
      cancelLabel: t('common.cancel'),
      variant: "primary",
      onConfirm: async () => {
        for (const d of completedDownloads) {
          removeDownload(d.id);
          if (isTauri()) {
            try {
              // eslint-disable-next-line no-await-in-loop
              await invoke("delete_download", { id: d.id, delete_file: false });
            } catch (err) {
              console.error(`Failed to delete download ${d.id}:`, err);
            }
          }
        }
        toast.success(t('toasts.clearedCompleted', { n: completedDownloads.length }));
      },
    });
  };

  const handleClearFailed = async () => {
    const failedDownloads = downloads.filter((d) => d.status === "failed");
    if (failedDownloads.length === 0) return;

    openConfirmDialog({
      title: t('menu.confirmClearFailed.title'),
      description: t('menu.confirmClearFailed.description', { n: failedDownloads.length }),
      confirmLabel: t('common.clear'),
      cancelLabel: t('common.cancel'),
      variant: "destructive",
      onConfirm: async () => {
        for (const d of failedDownloads) {
          removeDownload(d.id);
          if (isTauri()) {
            try {
              // eslint-disable-next-line no-await-in-loop
              await invoke("delete_download", { id: d.id, delete_file: false });
            } catch (err) {
              console.error(`Failed to delete download ${d.id}:`, err);
            }
          }
        }
        toast.success(t('toasts.clearedFailed', { n: failedDownloads.length }));
      },
    });
  };

  // Dev Mode handlers
  const handleClearAllData = async () => {
    openConfirmDialog({
      title: t('menu.confirmResetData.title'),
      description: t('menu.confirmResetData.description'),
      confirmLabel: t('menu.confirmResetData.confirm'),
      variant: "destructive",
      onConfirm: async () => {
        // Clear all localStorage for this app
        const keysToRemove = ['dlman-downloads', 'dlman-categories', 'dlman-queues', 'dlman-settings', 'dlman-ui'];
        keysToRemove.forEach(key => localStorage.removeItem(key));
        
        // Also clear backend if in Tauri
        if (isTauri()) {
          try {
            await invoke("clear_all_downloads");
          } catch (err) {
            console.warn("Backend clear failed:", err);
          }
        }
        
        toast.success(t('toasts.allDataCleared'));
        setTimeout(() => window.location.reload(), 1000);
      },
    });
  };

  const handleOpenDevTools = () => {
    if (isTauri()) {
      invoke("open_devtools").catch(() => {
        toast.error(t('toasts.devtoolsUnavailable'));
      });
    } else {
      toast.info(t('toasts.devtoolsBrowserHint'));
    }
  };

  const startDisabled = !canStartAny || startableQueues.length === 0;
  const pauseDisabled = !canPauseAny || pausableQueues.length === 0;

  return (
    <div className="flex items-center gap-0.5 border-b bg-card px-3 py-1.5">
      {/* Add */}
      <div className="flex items-center gap-0.5">
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <MenuButton icon={AddSquare} label={t('common.add')} variant="primary" />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start">
            <DropdownMenuItem onClick={() => setShowNewDownloadDialog(true)}>
              <Plus className="h-4 w-4 mr-2" />
              {t('menu.newDownload')}
            </DropdownMenuItem>
            <DropdownMenuItem onClick={handleAddFromClipboard}>
              <ClipboardPaste className="h-4 w-4 mr-2" />
              {t('menu.fromClipboard')}
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem onClick={() => setShowBatchImportDialog(true)}>
              <FolderDown className="h-4 w-4 mr-2" />
              {t('menu.importLinks')}
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => void importLinksFromFile()}>
              <FileUp className="h-4 w-4 mr-2" />
              {t('collector.importMenu')}
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => void importMetalinkFile()}>
              <FileDown className="h-4 w-4 mr-2" />
              {t('metalink.menu')}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>

      {/* Start/Pause */}
      <div className="flex items-center gap-0.5">
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <MenuButton
              icon={Play}
              label={t('common.start')}
              variant="success"
              disabled={startDisabled}
            />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start">
            <DropdownMenuItem onClick={handleStartAll} disabled={startableQueues.length === 0}>
              <Play className="h-4 w-4 mr-2" />
              {t('queues.startAll')}
            </DropdownMenuItem>
            {startableQueues.length > 0 && (
              <>
                <DropdownMenuSeparator />
                {startableQueues.map((q) => (
                  <DropdownMenuItem key={q.id} onClick={() => void startQueue(q)}>
                    <div
                      className="h-3 w-3 rounded-full mr-2 bg-muted"
                      style={{ backgroundColor: appColor(q.color) }}
                    />
                    {t('menu.startQueueNamed', { name: translateQueueName(q.name) })}
                  </DropdownMenuItem>
                ))}
              </>
            )}
          </DropdownMenuContent>
        </DropdownMenu>

        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <MenuButton
              icon={Pause}
              label={t('common.pause')}
              variant="warning"
              disabled={pauseDisabled}
            />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start">
            <DropdownMenuItem onClick={handlePauseAll} disabled={pausableQueues.length === 0}>
              <Pause className="h-4 w-4 mr-2" />
              {t('queues.pauseAll')}
            </DropdownMenuItem>
            {pausableQueues.length > 0 && (
              <>
                <DropdownMenuSeparator />
                {pausableQueues.map((q) => (
                  <DropdownMenuItem key={q.id} onClick={() => void pauseQueue(q)}>
                    <div
                      className="h-3 w-3 rounded-full mr-2 bg-muted"
                      style={{ backgroundColor: appColor(q.color) }}
                    />
                    {t('menu.pauseQueueNamed', { name: translateQueueName(q.name) })}
                  </DropdownMenuItem>
                ))}
              </>
            )}
          </DropdownMenuContent>
        </DropdownMenu>

        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <MenuButton icon={Stop} label={t('common.stop')} disabled={!canStopAny} />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start">
            <DropdownMenuItem onClick={() => void stopDownloads(selectedDownloads())} disabled={!canStopSelected}>
              <Stop className="h-4 w-4 mr-2" />
              {t('menu.stopSelected')}
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => void stopDownloads(Array.from(useDownloadStore.getState().downloads.values()))}>
              <Stop className="h-4 w-4 mr-2" />
              {t('menu.stopEverything')}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>

      {/* Delete/Clear + Queues */}
      <div className="flex items-center gap-0.5 pe-2 me-2 border-e h-10">
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <MenuButton
              icon={Trash2}
              label={t('common.remove')}
              variant="destructive"
              disabled={!hasSelection && !hasCompletedDownloads && !hasFailedDownloads}
            />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start">
            <DropdownMenuItem onClick={handleDeleteSelected} disabled={!hasSelection}>
              <Trash2 className="h-4 w-4 mr-2" />
              {t('menu.removeSelected')}
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem onClick={handleClearCompleted} disabled={!hasCompletedDownloads}>
              <CheckCircle className="h-4 w-4 mr-2 text-success" />
              {t('menu.clearCompleted')}
            </DropdownMenuItem>
            <DropdownMenuItem onClick={handleClearFailed} disabled={!hasFailedDownloads}>
              <AlertCircle className="h-4 w-4 mr-2 text-destructive" />
              {t('menu.clearFailed')}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>

      {/* Manual order */}
      <OrderControls />

      <div className="flex-1" />

      {/* Queues + Tools + Dev + Settings (About lives in the Help menu) */}
      <div className="flex items-center gap-0.5">
        <MenuButton icon={QueueList} label={t('menu.queues')} onClick={() => setShowQueueManagerDialog(true)} />

        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <MenuButton icon={Wrench} label={t('menu.tools')} />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <DropdownMenuItem onClick={() => void exportDownloads()}>
              <DownloadIcon className="h-4 w-4 mr-2" />
              {t('menu.exportData')}
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => void importDownloads()}>
              <Upload className="h-4 w-4 mr-2" />
              {t('menu.importData')}
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem onClick={() => void exportDownloadLinks()}>
              <FileDown className="h-4 w-4 mr-2" />
              {hasSelection ? t('collector.exportSelectedDownloads', { count: selectedIds.size }) : t('collector.exportAllDownloads')}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>

        {/* Dev Mode Menu - only shown when dev_mode is enabled */}
        {devMode && (
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <MenuButton icon={Bug} label={t('menu.dev')} variant="warning" />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuItem onClick={handleOpenDevTools}>
                <Bug className="h-4 w-4 mr-2" />
                {t('menu.openDevtools')}
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem onClick={handleClearAllData} className="text-destructive">
                <Database className="h-4 w-4 mr-2" />
                {t('menu.resetAllData')}
              </DropdownMenuItem>
              <DropdownMenuItem onClick={() => window.location.reload()}>
                <RefreshCw className="h-4 w-4 mr-2" />
                {t('menu.reloadApp')}
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        )}

        <div className="relative">
          <MenuButton icon={Settings2} label={t('settings.title')} onClick={() => setShowSettingsDialog(true)} />
          <UpdateBadge />
        </div>
      </div>
    </div>
  );
}
