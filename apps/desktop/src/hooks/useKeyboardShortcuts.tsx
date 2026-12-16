import { usePackageStore } from "@/stores/packages";
import { useEffect, useCallback } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";
import { useUIStore } from "@/stores/ui";
import { useDownloadStore } from "@/stores/downloads";
import { useSettingsStore } from "@/stores/settings";
import { useViewPreferences } from "@/stores/view-preferences";
import {
  isTauri,
  pasteUrlsFromClipboard,
  quitApp,
  reloadApp,
  resetZoom,
  selectAllVisible,
  shortcutLabel,
  toggleFullscreen,
  zoomIn,
  zoomOut,
} from "@/lib/app-actions";
import { openTorrentFile } from "@/lib/torrent";

interface KeyboardShortcut {
  key: string;
  /** Ctrl on Windows and Linux, Cmd on macOS (either is accepted). */
  metaKey?: boolean;
  shiftKey?: boolean;
  altKey?: boolean;
  /** Extra keys that do the same, e.g. "+" next to "=". */
  aliases?: string[];
  /** Also run while a text field has focus (window-level commands). */
  global?: boolean;
  action: () => void;
  description: string;
}

export function useKeyboardShortcuts() {
  const { t } = useTranslation();
  const {
    setShowNewDownloadDialog,
    setShowBatchImportDialog,
    setShowSettingsDialog,
    setShowQueueManagerDialog,
    setShowBulkDeleteDialog,
  } = useUIStore();

  const { clearSelection, selectedIds } = useDownloadStore();

  // Check if dev mode is enabled for devtools shortcut
  const devMode = useSettingsStore((s) => s.settings.dev_mode);

  // New on every render; the listener is cheap to replace.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const shortcuts: KeyboardShortcut[] = [
    // New download
    {
      key: "n",
      metaKey: true,
      action: () => setShowNewDownloadDialog(true),
      description: t("shortcuts.newDownload"),
    },
    // Open a .torrent file
    {
      key: "o",
      metaKey: true,
      action: () => void openTorrentFile(),
      description: t("shortcuts.openTorrent"),
    },
    // Batch import
    {
      key: "i",
      metaKey: true,
      shiftKey: true,
      action: () => setShowBatchImportDialog(true),
      description: t("shortcuts.batchImport"),
    },
    // Settings
    {
      key: ",",
      metaKey: true,
      action: () => setShowSettingsDialog(true),
      description: t("shortcuts.settings"),
    },
    // Queue manager (Cmd+J for Jobs/Queue)
    {
      key: "j",
      metaKey: true,
      action: () => setShowQueueManagerDialog(true),
      description: t("shortcuts.queueManager"),
    },
    // Select all (only visible downloads - respects queue/category/filter selection)
    {
      key: "a",
      metaKey: true,
      action: selectAllVisible,
      description: t("shortcuts.selectAll"),
    },
    // View and workspace shortcuts (design.md §15)
    {
      key: "1",
      metaKey: true,
      action: () => useViewPreferences.getState().setViewMode("list"),
      description: t("shortcuts.listView"),
    },
    {
      key: "2",
      metaKey: true,
      action: () => useViewPreferences.getState().setViewMode("detailed"),
      description: t("shortcuts.detailedView"),
    },
    {
      key: "i",
      metaKey: true,
      action: () => {
        const prefs = useViewPreferences.getState();
        const empty = !useDownloadStore.getState().selectedIds.size && !usePackageStore.getState().activePackageId;
        const shown = prefs.inspectorOpen && (!empty || prefs.inspectorPinned);
        if (!shown && empty) prefs.setInspectorPinned(true);
        prefs.setInspectorOpen(!shown);
      },
      description: t("shortcuts.toggleInspector"),
    },
    {
      key: "b",
      metaKey: true,
      action: () => useUIStore.getState().toggleSidebar(),
      description: t("appMenu.sidebar"),
    },
    {
      key: "f",
      metaKey: true,
      action: () => document.getElementById("workspace-search")?.focus(),
      description: t("shortcuts.focusSearch"),
    },
    // Properties: show the selection in the inspector
    {
      key: "Enter",
      altKey: true,
      action: () => {
        if (selectedIds.size === 0) return;
        const prefs = useViewPreferences.getState();
        prefs.setInspectorOpen(true);
        if (selectedIds.size === 1) prefs.setInspectorTab("download");
      },
      description: t("shortcuts.properties"),
    },
    // Deselect all
    {
      key: "Escape",
      action: () => clearSelection(),
      description: t("shortcuts.clearSelection"),
    },
    // Paste from clipboard
    {
      key: "v",
      metaKey: true,
      action: () => void pasteUrlsFromClipboard(true),
      description: t("shortcuts.pasteUrl"),
    },
    // Delete selected downloads
    {
      key: "Delete",
      aliases: ["Backspace"],
      action: () => {
        if (selectedIds.size === 0) return;
        setShowBulkDeleteDialog(true);
      },
      description: t("shortcuts.deleteSelected"),
    },
    {
      key: "/",
      metaKey: true,
      action: () => useUIStore.getState().setDocumentView("shortcuts"),
      description: t("appMenu.shortcuts"),
    },
    // Window-level commands from the menu bar
    { key: "F11", global: true, action: () => void toggleFullscreen(), description: t("appMenu.fullscreen") },
    { key: "=", aliases: ["+"], metaKey: true, global: true, action: zoomIn, description: t("appMenu.zoomIn") },
    { key: "-", metaKey: true, global: true, action: zoomOut, description: t("appMenu.zoomOut") },
    { key: "0", metaKey: true, global: true, action: resetZoom, description: t("appMenu.actualSize") },
    { key: "r", metaKey: true, global: true, action: reloadApp, description: t("appMenu.reload") },
    { key: "q", metaKey: true, global: true, action: () => void quitApp(), description: t("appMenu.exit") },
  ];

  // Add devtools shortcut when dev mode is enabled
  if (devMode && isTauri()) {
    shortcuts.push({
      key: "d",
      metaKey: true,
      altKey: true,
      action: async () => {
        try {
          // Toggle devtools using Tauri's webview API
          const win = getCurrentWindow();
          // Try the internal toggle
          await (win as any).__TAURI_INTERNALS__?.invoke('plugin:webview|internal_toggle_devtools');
          toast.success(t('toasts.toggledDevtools'));
        } catch (err) {
          console.error('Failed to toggle devtools:', err);
          toast.error(t('toasts.toggleDevtoolsFailed'));
        }
      },
      description: t("shortcuts.toggleDevTools"),
    });
  }

  const handleKeyDown = useCallback(
    (e: KeyboardEvent) => {
      // Text fields keep their own keys; only window-level commands pass.
      const target = e.target as HTMLElement;
      const typing = target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable;
      // Don't trigger shortcuts when a dialog/modal is open
      // Radix dialogs add [role="dialog"] to the document
      const dialogOpen = document.querySelector('[role="dialog"], [role="alertdialog"]') !== null;

      for (const shortcut of shortcuts) {
        if ((typing || dialogOpen) && !shortcut.global) continue;
        // "+" needs Shift on most layouts, so Shift is not checked for aliases.
        const keys = [shortcut.key, ...(shortcut.aliases ?? [])].map((k) => k.toLowerCase());
        const key = e.key.toLowerCase();
        const shiftMatch = shortcut.shiftKey ? e.shiftKey : !e.shiftKey || (key !== shortcut.key.toLowerCase() && keys.includes(key));
        const altMatch = shortcut.altKey ? e.altKey : !e.altKey;

        // Special handling for meta key shortcuts - they should match Cmd on Mac, Ctrl on Windows
        const modifierMatch = shortcut.metaKey
          ? e.metaKey || e.ctrlKey
          : !e.metaKey && !e.ctrlKey;

        if (keys.includes(key) && modifierMatch && shiftMatch && altMatch) {
          e.preventDefault();
          shortcut.action();
          return;
        }
      }
    },
    [shortcuts]
  );

  useEffect(() => {
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [handleKeyDown]);

  return shortcuts;
}

// Component to display shortcuts help
export function KeyboardShortcutsHelp() {
  const { t } = useTranslation();
  const shortcuts = [
    { keys: "Ctrl+N", description: t("shortcuts.newDownload") },
    { keys: "Ctrl+Shift+I", description: t("shortcuts.batchImport") },
    { keys: "Ctrl+V", description: t("shortcuts.pasteUrl") },
    { keys: "Ctrl+,", description: t("shortcuts.settings") },
    { keys: "Ctrl+J", description: t("shortcuts.queueManager") },
    { keys: "Ctrl+A", description: t("shortcuts.selectAll") },
    { keys: "Esc", description: t("shortcuts.clearSelection") },
    { keys: "Delete", description: t("shortcuts.deleteSelected") },
    { keys: "Alt+Enter", description: t("shortcuts.properties") },
    { keys: "Alt+↑ / Alt+↓", description: t("shortcuts.moveInOrder") },
    { keys: "Ctrl+1 / Ctrl+2", description: t("shortcuts.listDetailedView") },
    { keys: "Ctrl+B", description: t("appMenu.sidebar") },
    { keys: "Ctrl+I", description: t("shortcuts.toggleInspector") },
    { keys: "Ctrl+F", description: t("shortcuts.focusSearch") },
    { keys: "F11", description: t("appMenu.fullscreen") },
    { keys: "Ctrl++ / Ctrl+-", description: `${t("appMenu.zoomIn")} / ${t("appMenu.zoomOut")}` },
    { keys: "Ctrl+0", description: t("appMenu.actualSize") },
    { keys: "Ctrl+R", description: t("appMenu.reload") },
    { keys: "Ctrl+/", description: t("appMenu.shortcuts") },
    { keys: "Alt / F10", description: t("appMenu.focusMenu") },
    { keys: "Ctrl+Q", description: t("appMenu.exit") },
  ];

  return (
    <div className="space-y-2">
      {shortcuts.map(({ keys, description }) => (
        <div key={keys} className="flex items-center justify-between gap-4 text-sm">
          <span className="text-muted-foreground">{description}</span>
          <kbd className="shrink-0 rounded bg-muted px-2 py-1 font-mono text-xs">{shortcutLabel(keys)}</kbd>
        </div>
      ))}
    </div>
  );
}
