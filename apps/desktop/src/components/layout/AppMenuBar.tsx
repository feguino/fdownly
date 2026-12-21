import { appColor } from "@/lib/app-colors";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import {
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useUIStore } from "@/stores/ui";
import { useDownloadStore } from "@/stores/downloads";
import { useQueuesArray, translateQueueName } from "@/stores/queues";
import { useExtractionStore, type Workspace } from "@/stores/extraction";
import { useViewPreferences, type Density } from "@/stores/view-preferences";
import { DOCS_URL, HELP_URL, NEW_ISSUE_URL, openExternal } from "@/lib/links";
import { canCheckForUpdates } from "@/lib/distribution";
import {
  checkForUpdatesNow,
  editCommand,
  editPaste,
  editSelectAll,
  exportDownloads,
  hideWindowToTray,
  importDownloads,
  minimizeWindow,
  openDownloadFolder,
  pauseAllQueues,
  pauseQueue,
  queueActivity,
  quitApp,
  reloadApp,
  resetZoom,
  shortcutLabel,
  startAllQueues,
  startQueue,
  toggleFullscreen,
  toggleMaximize,
  zoomIn,
  zoomOut,
} from "@/lib/app-actions";
import { cn } from "@/lib/utils";
import { openTorrentFile } from "@/lib/torrent";

type MenuId = "file" | "edit" | "view" | "queues" | "window" | "help";
const MENUS: MenuId[] = ["file", "edit", "view", "queues", "window", "help"];

/**
 * Application menu bar for Windows and Linux, drawn by the app so it matches
 * the rest of the window (macOS keeps its native menu at the top of the
 * screen). Opening one menu and moving the pointer to another switches
 * between them; Alt or F10 focuses the bar, and the arrow keys move along it.
 */
export function AppMenuBar() {
  const { t } = useTranslation();
  const [open, setOpen] = useState<MenuId | null>(null);
  const triggers = useRef<Partial<Record<MenuId, HTMLButtonElement | null>>>({});
  // The field that had focus before a menu opened: Edit commands act on it.
  const previousFocus = useRef<Element | null>(null);
  const pending = useRef<(() => void) | null>(null);

  const sidebarCollapsed = useUIStore((s) => s.sidebarCollapsed);
  const workspace = useExtractionStore((s) => s.workspace);
  const zoom = useViewPreferences((s) => s.zoom);
  const density = useViewPreferences((s) => s.density);
  const queues = useQueuesArray();
  const downloads = useDownloadStore((s) => s.downloads);
  const { startable, pausable } = queueActivity(Array.from(downloads.values()), queues);

  const rememberFocus = () => {
    const active = document.activeElement;
    if (active && !active.closest("[data-app-menubar]")) previousFocus.current = active;
  };

  // Alt (pressed and released alone) or F10 moves focus to the menu bar.
  useEffect(() => {
    let altAlone = false;
    const down = (e: KeyboardEvent) => {
      altAlone = e.key === "Alt" && !e.ctrlKey && !e.shiftKey && !e.metaKey;
      if (e.key === "F10" && !e.shiftKey) {
        e.preventDefault();
        rememberFocus();
        triggers.current.file?.focus();
      }
    };
    const up = (e: KeyboardEvent) => {
      if (e.key !== "Alt" || !altAlone) return;
      altAlone = false;
      if (document.querySelector('[role="dialog"], [role="alertdialog"]')) return;
      e.preventDefault();
      const inBar = document.activeElement?.closest("[data-app-menubar]");
      if (inBar) (previousFocus.current as HTMLElement | null)?.focus?.();
      else {
        rememberFocus();
        triggers.current.file?.focus();
      }
    };
    const cancel = () => (altAlone = false);
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    window.addEventListener("pointerdown", cancel);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
      window.removeEventListener("pointerdown", cancel);
    };
  }, []);

  const neighbour = (id: MenuId, step: number) => {
    const rtl = document.documentElement.dir === "rtl";
    const i = MENUS.indexOf(id) + (rtl ? -step : step);
    return MENUS[(i + MENUS.length) % MENUS.length];
  };

  /** Run after the menu closes, with focus back where it was. */
  const run = (action: () => unknown) => () => {
    pending.current = () => void action();
  };

  const item = (label: string, action: () => unknown, shortcut?: string, disabled = false) => (
    <DropdownMenuItem onSelect={run(action)} disabled={disabled}>
      {label}
      {shortcut && <DropdownMenuShortcut>{shortcutLabel(shortcut)}</DropdownMenuShortcut>}
    </DropdownMenuItem>
  );

  const menu = (id: MenuId, children: ReactNode) => (
    <DropdownMenu
      key={id}
      modal={false}
      open={open === id}
      onOpenChange={(next) => setOpen(next ? id : open === id ? null : open)}
    >
      <DropdownMenuTrigger asChild>
        <button
          ref={(el) => {
            triggers.current[id] = el;
          }}
          type="button"
          className={cn(
            "rounded px-2.5 py-1 text-[13px] leading-none outline-none transition-colors",
            "hover:bg-accent focus-visible:bg-accent data-[state=open]:bg-accent"
          )}
          onPointerDown={rememberFocus}
          onPointerEnter={() => open !== null && open !== id && setOpen(id)}
          onKeyDown={(e) => {
            if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
              e.preventDefault();
              triggers.current[neighbour(id, e.key === "ArrowRight" ? 1 : -1)]?.focus();
            } else if (e.key === "Escape") {
              (previousFocus.current as HTMLElement | null)?.focus?.();
            } else {
              rememberFocus();
            }
          }}
        >
          {t(`appMenu.${id}`)}
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="start"
        sideOffset={2}
        className="min-w-56"
        onKeyDown={(e) => {
          const fromSubmenu = (e.target as HTMLElement).closest("[aria-haspopup]");
          if ((e.key === "ArrowRight" && !fromSubmenu) || e.key === "ArrowLeft") {
            e.preventDefault();
            setOpen(neighbour(id, e.key === "ArrowRight" ? 1 : -1));
          }
        }}
        onCloseAutoFocus={(e) => {
          e.preventDefault();
          (previousFocus.current as HTMLElement | null)?.focus?.();
          const action = pending.current;
          pending.current = null;
          action?.();
        }}
      >
        {children}
      </DropdownMenuContent>
    </DropdownMenu>
  );

  const ui = useUIStore.getState();
  const showDocument = (doc: Parameters<typeof ui.setDocumentView>[0]) => () => useUIStore.getState().setDocumentView(doc);
  const target = () => previousFocus.current;

  return (
    <nav
      data-app-menubar
      aria-label={t("appMenu.label")}
      className="flex h-8 shrink-0 items-center gap-0.5 border-b bg-card px-2"
    >
      {menu(
        "file",
        <>
          {item(t("menu.newDownload"), () => ui.setShowNewDownloadDialog(true), "Ctrl+N")}
          {item(t("appMenu.batchImport"), () => ui.setShowBatchImportDialog(true), "Ctrl+Shift+I")}
          {item(t("appMenu.openTorrent"), () => void openTorrentFile(), "Ctrl+O")}
          <DropdownMenuSeparator />
          {item(t("appMenu.exportDownloads"), exportDownloads)}
          {item(t("appMenu.importDownloads"), importDownloads)}
          <DropdownMenuSeparator />
          {item(t("appMenu.openDownloadFolder"), openDownloadFolder)}
          <DropdownMenuSeparator />
          {item(t("appMenu.settings"), () => ui.setShowSettingsDialog(true), "Ctrl+,")}
          <DropdownMenuSeparator />
          {item(t("appMenu.exit"), quitApp, "Ctrl+Q")}
        </>
      )}
      {menu(
        "edit",
        <>
          {item(t("appMenu.undo"), () => editCommand("undo"), "Ctrl+Z")}
          {item(t("appMenu.redo"), () => editCommand("redo"), "Ctrl+Y")}
          <DropdownMenuSeparator />
          {item(t("appMenu.cut"), () => editCommand("cut"), "Ctrl+X")}
          {item(t("appMenu.copy"), () => editCommand("copy"), "Ctrl+C")}
          {item(t("appMenu.paste"), () => editPaste(target()), "Ctrl+V")}
          <DropdownMenuSeparator />
          {item(t("appMenu.selectAll"), () => editSelectAll(target()), "Ctrl+A")}
        </>
      )}
      {menu(
        "view",
        <>
          <DropdownMenuCheckboxItem checked={!sidebarCollapsed} onSelect={run(() => useUIStore.getState().toggleSidebar())}>
            {t("appMenu.sidebar")}
            <DropdownMenuShortcut>{shortcutLabel("Ctrl+B")}</DropdownMenuShortcut>
          </DropdownMenuCheckboxItem>
          <DropdownMenuSeparator />
          <DropdownMenuRadioGroup value={workspace}>
            {(
              [
                ["downloads", t("appMenu.downloads")],
                ["collector", t("collector.title")],
                ["unpack", t("extraction.title")],
              ] as [Workspace, string][]
            ).map(([value, label]) => (
              <DropdownMenuRadioItem
                key={value}
                value={value}
                onSelect={run(() => useExtractionStore.getState().setWorkspace(value))}
              >
                {label}
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
          <DropdownMenuSeparator />
          <DropdownMenuLabel className="text-xs font-normal text-muted-foreground">{t("detailedView.rowDensity")}</DropdownMenuLabel>
          <DropdownMenuRadioGroup value={density}>
            {(
              [
                ["comfortable", t("detailedView.comfortable")],
                ["compact", t("detailedView.compact")],
              ] as [Density, string][]
            ).map(([value, label]) => (
              <DropdownMenuRadioItem
                key={value}
                value={value}
                onSelect={run(() => useViewPreferences.getState().setDensity(value))}
              >
                {label}
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
          <DropdownMenuSeparator />
          {item(t("appMenu.statistics"), () => ui.setShowStatisticsDialog(true))}
          <DropdownMenuSeparator />
          {item(t("appMenu.fullscreen"), toggleFullscreen, "F11")}
          <DropdownMenuSeparator />
          <DropdownMenuItem onSelect={run(resetZoom)}>
            {t("appMenu.actualSize")}
            <span className="ms-2 text-xs text-muted-foreground tabular-nums">{Math.round(zoom * 100)}%</span>
            <DropdownMenuShortcut>{shortcutLabel("Ctrl+0")}</DropdownMenuShortcut>
          </DropdownMenuItem>
          {item(t("appMenu.zoomIn"), zoomIn, "Ctrl++", zoom >= 2)}
          {item(t("appMenu.zoomOut"), zoomOut, "Ctrl+-", zoom <= 0.5)}
          <DropdownMenuSeparator />
          {item(t("appMenu.reload"), reloadApp, "Ctrl+R")}
        </>
      )}
      {menu(
        "queues",
        <>
          {item(t("appMenu.manageQueues"), () => ui.setShowQueueManagerDialog(true), "Ctrl+J")}
          <DropdownMenuSeparator />
          {item(t("queues.startAll"), startAllQueues, undefined, startable.length === 0)}
          {item(t("queues.pauseAll"), pauseAllQueues, undefined, pausable.length === 0)}
          <DropdownMenuSeparator />
          {queues.length === 0 ? (
            <DropdownMenuItem disabled>{t("appMenu.noQueues")}</DropdownMenuItem>
          ) : (
            queues.map((q) => (
              <DropdownMenuSub key={q.id}>
                <DropdownMenuSubTrigger>
                  <span className="me-2 h-2.5 w-2.5 shrink-0 rounded-full bg-muted" style={{ backgroundColor: appColor(q.color) }} />
                  {translateQueueName(q.name)}
                </DropdownMenuSubTrigger>
                <DropdownMenuSubContent>
                  {item(t("common.start"), () => startQueue(q), undefined, !startable.includes(q))}
                  {item(t("common.pause"), () => pauseQueue(q), undefined, !pausable.includes(q))}
                </DropdownMenuSubContent>
              </DropdownMenuSub>
            ))
          )}
        </>
      )}
      {menu(
        "window",
        <>
          {item(t("appMenu.minimize"), minimizeWindow)}
          {item(t("appMenu.maximize"), toggleMaximize)}
          <DropdownMenuSeparator />
          {item(t("appMenu.hideToTray"), hideWindowToTray)}
        </>
      )}
      {menu(
        "help",
        <>
          {item(t("appMenu.documentation"), () => openExternal(DOCS_URL))}
          {item(t("appMenu.helpCenter"), () => openExternal(HELP_URL))}
          {item(t("appMenu.shortcuts"), showDocument("shortcuts"), "Ctrl+/")}
          {item(t("appMenu.changelog"), showDocument("changelog"))}
          {item(t("appMenu.reportIssue"), () => openExternal(NEW_ISSUE_URL))}
          <DropdownMenuSeparator />
          {item(t("appMenu.usagePolicy"), showDocument("usage"))}
          {item(t("appMenu.privacyPolicy"), showDocument("privacy"))}
          {item(t("appMenu.termsOfService"), showDocument("terms"))}
          <DropdownMenuSeparator />
          {canCheckForUpdates && item(t("appMenu.checkUpdates"), checkForUpdatesNow)}
          {item(t("appMenu.about"), () => ui.setShowAboutDialog(true))}
        </>
      )}
    </nav>
  );
}
