import { create } from "zustand";

// Log limits per type
interface ConsoleLogLimits {
  info: number;
  warn: number;
  error: number;
  debug: number;
}

/** A text shown by DocumentDialog (Help menu). */
export type DocumentView = "shortcuts" | "changelog" | "usage" | "privacy" | "terms";

interface UIState {
  // Sidebar
  sidebarWidth: number;
  sidebarCollapsed: boolean;

  // Dialogs (with both naming conventions for flexibility)
  showNewDownloadDialog: boolean;
  showBatchImportDialog: boolean;
  showQueueManagerDialog: boolean;
  showCategoryDialog: boolean;
  showSettingsDialog: boolean;
  showAboutDialog: boolean;
  showStatisticsDialog: boolean;
  /** A video or playlist link to show in VideoDialog; null = closed. */
  videoRequest: VideoRequest | null;
  /** A page of files to show in FolderDialog; null = closed. */
  folderRequest: { url: string; nonce: number } | null;
  /** The download shown in PlayerDialog; null = closed. */
  playing: string | null;
  /** A video or folder link the user wants to download as an ordinary file instead. */
  plainUrl: string | null;
  /** A magnet link or .torrent file to show in AddTorrentDialog; null = closed. */
  torrentRequest: TorrentRequest | null;
  /** More requests, shown one after another as the dialog closes. */
  torrentQueue: Omit<TorrentRequest, "nonce">[];
  documentView: DocumentView | null;
  showDevConsole: boolean;
  confirmDialogOpen: boolean;
  confirmDialogConfig: ConfirmDialogConfig | null;
  
  // Bulk delete dialog
  showBulkDeleteDialog: boolean;

  // Drag and drop
  isDragging: boolean;
  dragOverTarget: string | null;

  // URL intake (drop / paste / extension) — bumped every time URLs are routed
  // to a dialog so the dialog re-consumes them even if it's already open.
  urlIntakeNonce: number;

  // Dev console
  consoleHeight: number;
  consoleLogs: ConsoleLog[];
  consoleLogLimits: ConsoleLogLimits;

  // Actions
  setSidebarWidth: (width: number) => void;
  setSidebarCollapsed: (collapsed: boolean) => void;
  toggleSidebar: () => void;

  setShowNewDownloadDialog: (open: boolean) => void;
  setShowBatchImportDialog: (open: boolean) => void;
  setShowQueueManagerDialog: (open: boolean) => void;
  setShowCategoryDialog: (open: boolean) => void;
  setShowSettingsDialog: (open: boolean) => void;
  setShowAboutDialog: (open: boolean) => void;
  setShowStatisticsDialog: (open: boolean) => void;
  openVideo: (request: Omit<VideoRequest, "nonce">) => void;
  closeVideo: () => void;
  openFolder: (url: string) => void;
  closeFolder: () => void;
  setPlaying: (id: string | null) => void;
  setPlainUrl: (url: string | null) => void;
  openTorrent: (source: { magnet?: string; filePath?: string }) => void;
  closeTorrent: () => void;
  setDocumentView: (view: DocumentView | null) => void;
  setShowDevConsole: (open: boolean) => void;
  setShowBulkDeleteDialog: (open: boolean) => void;

  openConfirmDialog: (config: ConfirmDialogConfig) => void;
  closeConfirmDialog: () => void;

  setIsDragging: (isDragging: boolean) => void;
  setDragOverTarget: (target: string | null) => void;

  // Open the correct import dialog for `count` URLs (1 → New Download, >1 →
  // Batch Import), closing the other, and bump the intake nonce so the target
  // dialog re-reads the pending URLs even when it was already open.
  routeUrlIntake: (count: number) => void;

  setConsoleHeight: (height: number) => void;
  setConsoleLogLimits: (limits: Partial<ConsoleLogLimits>) => void;
  addConsoleLog: (log: Omit<ConsoleLog, "id" | "timestamp">) => void;
  clearConsoleLogs: () => void;
}

export interface VideoRequest {
  page: string;
  /** The link names a playlist (it can name a video as well). */
  playlist: boolean;
  /** Show the playlist first, even if the link names a video too. */
  whole?: boolean;
  /** Changes on every request, so the dialog reloads even for the same link. */
  nonce: number;
}

export interface TorrentRequest {
  magnet?: string;
  filePath?: string;
  /** Changes on every request, so the dialog reloads even for the same link. */
  nonce: number;
}

interface ConfirmDialogConfig {
  title: string;
  description: string;
  confirmLabel?: string;
  cancelLabel?: string;
  variant?: "default" | "destructive" | "primary";
  onConfirm: () => void;
  onCancel?: () => void;
}

interface ConsoleLog {
  id: string;
  level: "info" | "warn" | "error" | "debug";
  message: string;
  timestamp: Date;
  data?: unknown;
}

export const useUIStore = create<UIState>((set) => ({
  // Initial state
  sidebarWidth: 260,
  sidebarCollapsed: false,
  showNewDownloadDialog: false,
  showBatchImportDialog: false,
  showQueueManagerDialog: false,
  showCategoryDialog: false,
  showSettingsDialog: false,
  showAboutDialog: false,
  showStatisticsDialog: false,
  videoRequest: null,
  folderRequest: null,
  playing: null,
  plainUrl: null,
  torrentRequest: null,
  torrentQueue: [],
  documentView: null,
  showDevConsole: true,
  confirmDialogOpen: false,
  confirmDialogConfig: null,
  showBulkDeleteDialog: false,
  isDragging: false,
  dragOverTarget: null,
  urlIntakeNonce: 0,
  consoleHeight: 200,
  consoleLogs: [],
  consoleLogLimits: { info: 200, warn: 100, error: 100, debug: 100 },

  // Actions
  setSidebarWidth: (sidebarWidth) => set({ sidebarWidth }),
  setSidebarCollapsed: (sidebarCollapsed) => set({ sidebarCollapsed }),
  toggleSidebar: () =>
    set((state) => ({ sidebarCollapsed: !state.sidebarCollapsed })),

  setShowNewDownloadDialog: (open) => set({ showNewDownloadDialog: open }),
  setShowBatchImportDialog: (open) => set({ showBatchImportDialog: open }),
  setShowQueueManagerDialog: (open) => set({ showQueueManagerDialog: open }),
  setShowCategoryDialog: (open) => set({ showCategoryDialog: open }),
  setShowSettingsDialog: (open) => set({ showSettingsDialog: open }),
  setShowAboutDialog: (open) => set({ showAboutDialog: open }),
  setShowStatisticsDialog: (open) => set({ showStatisticsDialog: open }),
  openVideo: (request) =>
    set({ videoRequest: { ...request, nonce: Date.now() }, showNewDownloadDialog: false }),
  closeVideo: () => set({ videoRequest: null }),
  openFolder: (url) => set({ folderRequest: { url, nonce: Date.now() }, showNewDownloadDialog: false }),
  closeFolder: () => set({ folderRequest: null }),
  setPlaying: (playing) => set({ playing }),
  setPlainUrl: (plainUrl) => set({ plainUrl }),
  openTorrent: (source) =>
    set((state) =>
      state.torrentRequest
        ? { torrentQueue: [...state.torrentQueue, source] }
        : {
            torrentRequest: { ...source, nonce: state.torrentQueue.length + Date.now() },
            showNewDownloadDialog: false,
          }
    ),
  closeTorrent: () =>
    set((state) => {
      const [next, ...rest] = state.torrentQueue;
      return {
        torrentRequest: next ? { ...next, nonce: Date.now() } : null,
        torrentQueue: rest,
      };
    }),
  setDocumentView: (documentView) => set({ documentView }),
  setShowDevConsole: (open) => set({ showDevConsole: open }),
  setShowBulkDeleteDialog: (open) => set({ showBulkDeleteDialog: open }),

  openConfirmDialog: (config) =>
    set({ confirmDialogOpen: true, confirmDialogConfig: config }),
  closeConfirmDialog: () =>
    set({ confirmDialogOpen: false, confirmDialogConfig: null }),

  setIsDragging: (isDragging) => set({ isDragging }),
  setDragOverTarget: (dragOverTarget) => set({ dragOverTarget }),

  routeUrlIntake: (count) =>
    set((state) => ({
      urlIntakeNonce: state.urlIntakeNonce + 1,
      showNewDownloadDialog: count === 1,
      showBatchImportDialog: count > 1,
    })),

  setConsoleHeight: (consoleHeight) => set({ consoleHeight }),
  setConsoleLogLimits: (limits) =>
    set((state) => ({
      consoleLogLimits: { ...state.consoleLogLimits, ...limits },
    })),
  addConsoleLog: (log) =>
    set((state) => {
      const newLog = {
        ...log,
        id: crypto.randomUUID(),
        timestamp: new Date(),
      };
      const allLogs = [...state.consoleLogs, newLog];
      
      // Apply per-type limits
      const limits = state.consoleLogLimits;
      const counts: Record<string, number> = { info: 0, warn: 0, error: 0, debug: 0 };
      
      // Keep logs from the end, respecting per-type limits
      const filteredLogs: typeof allLogs = [];
      for (let i = allLogs.length - 1; i >= 0; i--) {
        const l = allLogs[i];
        const limit = limits[l.level] || 100;
        if (counts[l.level] < limit) {
          counts[l.level]++;
          filteredLogs.unshift(l);
        }
      }
      
      return { consoleLogs: filteredLogs };
    }),
  clearConsoleLogs: () => set({ consoleLogs: [] }),
}));
