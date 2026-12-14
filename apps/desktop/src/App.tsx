import { useEffect, useCallback, useState } from "react";
import { Toaster } from "sonner";
import { toast } from "sonner";
import { invoke } from "@tauri-apps/api/core";
import { homeDir } from "@tauri-apps/api/path";
import { Layout } from "@/components/layout/Layout";
import {
  NewDownloadDialog,
  BatchImportDialog,
  SettingsDialog,
  QueueManagerDialog,
  AboutDialog,
  ConfirmDialog,
  BulkDeleteConfirmDialog,
  CredentialPromptDialog,
} from "@/components/dialogs";
import { DropZoneOverlay } from "@/components/DropZoneOverlay";
import { ContextMenuProvider } from "@/components/ContextMenu";
import { DndProvider } from "@/components/dnd/DndProvider";
import { SupportReminder } from "@/components/SupportReminder";
import { useSettingsStore, loadSettingsFromBackend } from "@/stores/settings";
import { useUIStore } from "@/stores/ui";
import { loadDownloadsFromBackend, useDownloadStore } from "@/stores/downloads";
import { loadCredentialsFromBackend } from "@/stores/credentials";
import { loadPackagesFromBackend } from "@/stores/packages";
import { loadSchedulingFromBackend } from "@/stores/scheduling";
import { useExtractionStore, watchDownloadsForArchives } from "@/stores/extraction";
import { CreatePackageDialog } from "@/components/dialogs/CreatePackageDialog";
import { ArchivePasswordDialog } from "@/components/dialogs/ArchivePasswordDialog";
import { LiveAnnouncer } from "@/components/LiveAnnouncer";
import { startActivityRecorder } from "@/stores/activity";
import { setupEventListeners } from "@/lib/events";
import { ingestDroppedUrls, ingestPastedUrls, extractUrlsFromDataTransfer } from "@/lib/url-intake";
import { useKeyboardShortcuts } from "@/hooks/useKeyboardShortcuts";
import { useUpdateCheck } from "@/hooks/useUpdateCheck";
import { useApplyLocale } from "@/i18n/useApplyLocale";
import { useTranslation } from "react-i18next";
import { initSystemIntegrations } from "@/lib/system-tray";
import { useApplyZoom } from "@/lib/app-actions";
import { DocumentDialog } from "@/components/dialogs/DocumentDialog";
import { AlertCircle, AlertTriangle, CheckCircle2, Info, Loader2 } from "@/components/ui/icons";
import { AfterDownloadsDialog } from "@/components/dialogs/AfterDownloadsDialog";
import { AddTorrentDialog } from "@/components/dialogs/AddTorrentDialog";
import { openMagnetIn, startTorrentIntake } from "@/lib/torrent";
import { initNotifications } from "@/lib/notifications";

// Check if we're in Tauri context
const isTauri = () => typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__ !== undefined;

function AppContent() {
  const theme = useSettingsStore((s) => s.settings.theme);
  const defaultDownloadPath = useSettingsStore((s) => s.settings.default_download_path);
  const setDefaultDownloadPath = useSettingsStore((s) => s.setDefaultDownloadPath);
  const { showBulkDeleteDialog, setShowBulkDeleteDialog } = useUIStore();
  const { selectedIds, downloads, removeDownload, clearSelection } = useDownloadStore();
  const [actualTheme, setActualTheme] = useState<"light" | "dark">("light");
  const { t } = useTranslation();

  // Get selected downloads for bulk delete dialog
  const selectedDownloads = Array.from(selectedIds)
    .map(id => downloads.get(id))
    .filter((d): d is NonNullable<typeof d> => Boolean(d));

  // Handle bulk delete confirmation
  const handleConfirmBulkDelete = useCallback(async (deleteFiles: boolean) => {
    setShowBulkDeleteDialog(false);
    
    const ids = Array.from(selectedIds);
    let successCount = 0;
    let fileDeleteCount = 0;
    
    for (const id of ids) {
      const download = downloads.get(id);
      if (!download) continue;
      
      // Remove from store first
      removeDownload(id);
      
      if (isTauri()) {
        try {
          // Only delete file for completed downloads if user requested
          const shouldDeleteFile = deleteFiles && download.status === 'completed';
          // eslint-disable-next-line no-await-in-loop
          await invoke('delete_download', { id, delete_file: shouldDeleteFile });
          successCount++;
          if (shouldDeleteFile) fileDeleteCount++;
        } catch (err) {
          console.error(`Failed to delete download ${id}:`, err);
        }
      } else {
        successCount++;
      }
    }
    
    clearSelection();
    
    if (fileDeleteCount > 0) {
      toast.success(t('toasts.bulkRemovedWithFiles', { n: successCount, files: fileDeleteCount }));
    } else {
      toast.success(t('toasts.bulkRemoved', { n: successCount }));
    }
  }, [selectedIds, downloads, removeDownload, clearSelection, setShowBulkDeleteDialog, t]);

  // Determine actual theme for Sonner (system theme needs real detection)
  const getActualTheme = useCallback((): "light" | "dark" => {
    if (theme !== "system") {
      return theme as "light" | "dark";
    }
    // Detect system theme preference
    if (typeof window !== "undefined" && window.matchMedia) {
      return window.matchMedia("(prefers-color-scheme: dark)").matches
        ? "dark"
        : "light";
    }
    return "light";
  }, [theme]);

  // Apply the persisted language, text direction, and font (and react to changes)
  useApplyLocale();

  // Enable keyboard shortcuts
  useKeyboardShortcuts();

  // Check for app updates on startup
  useUpdateCheck();

  // View → Zoom
  useApplyZoom();

  // Initialize system tray, native menu, and window close handler
  useEffect(() => {
    if (isTauri()) {
      initSystemIntegrations().catch(console.error);
      initNotifications().catch(console.error);
    }
  }, []);

  // Handle system theme changes
  useEffect(() => {
    setActualTheme(getActualTheme());
    
    if (typeof window !== "undefined" && window.matchMedia) {
      const mediaQuery = window.matchMedia("(prefers-color-scheme: dark)");
      const handleChange = () => {
        setActualTheme(getActualTheme());
      };
      mediaQuery.addEventListener("change", handleChange);
      return () => mediaQuery.removeEventListener("change", handleChange);
    }
  }, [theme, getActualTheme]);

  // Resolve default download path on startup
  useEffect(() => {
    const resolveDefaultPath = async () => {
      if (isTauri() && defaultDownloadPath.startsWith('~')) {
        try {
          const home = await homeDir();
          const resolvedPath = defaultDownloadPath.replace('~', home);
          setDefaultDownloadPath(resolvedPath);
        } catch (err) {
          console.error('Failed to resolve home directory:', err);
        }
      }
    };
    
    resolveDefaultPath();
  }, [defaultDownloadPath, setDefaultDownloadPath]);

  // Apply theme
  useEffect(() => {
    const root = document.documentElement;
    root.classList.remove("light", "dark");

    if (theme === "system") {
      const systemTheme = window.matchMedia("(prefers-color-scheme: dark)")
        .matches
        ? "dark"
        : "light";
      root.classList.add(systemTheme);
    } else {
      root.classList.add(theme);
    }

    localStorage.setItem("dlman-theme", theme);
  }, [theme]);

  // Load settings from backend (SQLite - single source of truth)
  useEffect(() => {
    // Load settings from SQLite on startup - this is the single source of truth
    loadSettingsFromBackend().catch(console.error);
    // Load the downloads
    loadDownloadsFromBackend().catch(console.error);
    // Load saved credentials
    loadCredentialsFromBackend().catch(console.error);
    // Load packages (logical download groups)
    loadPackagesFromBackend().catch(console.error);
    // Load priorities and manual order
    loadSchedulingFromBackend().catch(console.error);
    // Extraction tasks, policy and detected archive sets
    useExtractionStore.getState().loadFromBackend().catch(console.error);
    const stopWatching = watchDownloadsForArchives();
    // User-readable activity history (inspector Activity tab, announcements)
    const stopRecording = startActivityRecorder();
    return () => {
      stopWatching();
      stopRecording();
    };
  }, []);

  // Set up Tauri event listeners
  useEffect(() => {
    const cleanup = setupEventListeners();
    
    // Listen for deep link events from browser extension
    let unlisten: (() => void) | undefined;
    if (isTauri()) {
      import('@tauri-apps/api/event').then(({ listen }) => {
        listen<string>('set-download-url', (event) => {
          // Route through the shared intake so it opens (or re-fills) the dialog.
          ingestPastedUrls([event.payload]);
        }).then((unlistenFn) => {
          unlisten = unlistenFn;
        }).catch(console.error);
      }).catch(console.error);
    }
    
    return () => {
      cleanup();
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    if (!isTauri()) return;
    const stop = import('@tauri-apps/api/event').then(({ listen }) =>
      listen<[string, string]>('media-tool-update', ({ payload: [tool, version] }) => {
        toast.info(tool + ' · ' + t('dependencies.available', { version }), {
          description: t('settings.title') + ' → ' + t('dependencies.title'),
          id: 'tool-update-' + tool,
        });
      })
    );
    return () => { void stop.then(unlisten => unlisten()).catch(() => {}); };
  }, [t]);

  // Magnet links and .torrent files opened from the OS or the extension
  useEffect(() => {
    if (!(window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__) return;
    let stop: (() => void) | undefined;
    let cancelled = false;
    startTorrentIntake()
      .then((unlisten) => (cancelled ? unlisten() : (stop = unlisten)))
      .catch((err) => console.error('Torrent intake failed:', err));
    return () => {
      cancelled = true;
      stop?.();
    };
  }, []);

  // Handle paste for links
  useEffect(() => {
    const handlePaste = async (e: ClipboardEvent) => {
      // Don't intercept if pasting into an input or textarea
      const target = e.target as HTMLElement;
      if (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable) {
        return;
      }
      
      // Extract from the full clipboard payload (uri-list + plain text + HTML
      // anchor hrefs) — not just plain text. This is the reliable way to import
      // a multi-link selection (e.g. a GitHub release list, where the links live
      // in anchor hrefs): the clipboard keeps absolutized HTML even when a drag
      // would only carry plain text.
      // A magnet link opens the torrent dialog instead.
      if (openMagnetIn(e.clipboardData?.getData('text/plain'))) {
        e.preventDefault();
        return;
      }
      const urls = extractUrlsFromDataTransfer(e.clipboardData);
      if (urls.length === 0) return;

      // Prevent default paste behavior, then route through the shared intake.
      e.preventDefault();
      ingestPastedUrls(urls);
    };

    window.addEventListener("paste", handlePaste);
    return () => window.removeEventListener("paste", handlePaste);
  }, []);

  // Handle dropped URLs from DropZoneOverlay (routing + empty-drop feedback live
  // in the shared intake pipeline).
  const handleDrop = useCallback((urls: string[]) => {
    ingestDroppedUrls(urls);
  }, []);

  return (
    <div>
      <Layout />
      
      {/* Drop Zone Overlay */}
      <DropZoneOverlay onDrop={handleDrop} />
      
      {/* Dialogs */}
      <NewDownloadDialog />
      <AddTorrentDialog />
      <BatchImportDialog />
      <SettingsDialog />
      <QueueManagerDialog />
      <AboutDialog />
      <DocumentDialog />
      <AfterDownloadsDialog />
      <ConfirmDialog />
      <CredentialPromptDialog />
      <CreatePackageDialog />
      <ArchivePasswordDialog />
      <LiveAnnouncer />
      <BulkDeleteConfirmDialog
        open={showBulkDeleteDialog}
        onOpenChange={setShowBulkDeleteDialog}
        downloads={selectedDownloads}
        onConfirm={handleConfirmBulkDelete}
      />
      
      {/* Support Reminder */}
      <SupportReminder />
      
      <Toaster
        theme={actualTheme}
        position="bottom-right"
        closeButton
        duration={3000}
        visibleToasts={3}
        gap={8}
        icons={{
          success: <CheckCircle2 />,
          error: <AlertCircle />,
          warning: <AlertTriangle />,
          info: <Info />,
          loading: <Loader2 className="animate-spin" />,
        }}
        toastOptions={{
          classNames: { toast: 'fd-toast' },
        }}
      />
    </div>
  );
}

function App() {
  return (
    <ContextMenuProvider>
      <DndProvider>
        <AppContent />
      </DndProvider>
    </ContextMenuProvider>
  );
}

export default App;
