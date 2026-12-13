import { useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { PanelGroup, Panel, PanelResizeHandle, type ImperativePanelHandle } from "react-resizable-panels";
import { MenuBar } from "./MenuBar";
import { AppMenuBar } from "./AppMenuBar";
import { isMac } from "@/lib/app-actions";
import { Sidebar } from "@/components/sidebar/Sidebar";
import { MainContent } from "./MainContent";
import { DevConsole } from "./DevConsole";
import { StatusBar } from "./StatusBar";
import { useSettingsStore } from "@/stores/settings";
import { useUIStore } from "@/stores/ui";
import { cn } from "@/lib/utils";
import { Inspector, useInspectorTarget } from "@/components/inspector/Inspector";
import { useViewPreferences } from "@/stores/view-preferences";
import { useExtractionStore } from "@/stores/extraction";
import { UnpackTasksView } from "@/components/extraction/UnpackTasksView";
import { LinkCollectorView } from "@/components/collector/LinkCollectorView";

export function Layout() {
  const { t } = useTranslation();
  const devMode = useSettingsStore((s) => s.settings.dev_mode);
  const { sidebarCollapsed, setSidebarCollapsed, showDevConsole } = useUIStore();
  const sidebarPanel = useRef<ImperativePanelHandle>(null);
  const [consoleCollapsed, setConsoleCollapsed] = useState(false);
  const inspectorTarget = useInspectorTarget();
  const inspectorOpen = useViewPreferences((s) => s.inspectorOpen);
  const workspace = useExtractionStore((s) => s.workspace);
  // The inspector describes the download selection, so it belongs to the downloads workspace.
  const showInspector = inspectorOpen && inspectorTarget !== null && workspace === "downloads";

  useLayoutEffect(() => {
    if (sidebarCollapsed) {
      sidebarPanel.current?.collapse();
    } else {
      sidebarPanel.current?.expand();
    }
  }, [sidebarCollapsed]);

  return (
    <div className="flex flex-col h-screen overflow-hidden bg-ground">
      {/* Application menu (macOS uses its native one) and toolbar */}
      {!isMac && <AppMenuBar />}
      <MenuBar />

      {/* Main Content Area */}
      <div className="flex-1 overflow-hidden">
        <PanelGroup direction="horizontal" className="h-full">
          {/* Sidebar */}
          <Panel
            id="workspace-sidebar"
            ref={sidebarPanel}
            defaultSize={17}
            minSize={13}
            maxSize={40}
            collapsible
            onCollapse={() => setSidebarCollapsed(true)}
            onExpand={() => setSidebarCollapsed(false)}
            className={cn(
              "min-w-[13rem] transition-all duration-200",
              sidebarCollapsed && "hidden"
            )}
          >
            <Sidebar />
          </Panel>

          {/* Resize handle: one line; the grab area around it is wider than it looks */}
          <PanelResizeHandle
            disabled={sidebarCollapsed}
            hitAreaMargins={{ coarse: 15, fine: 5 }}
            className={cn(
              "w-px shrink-0 bg-border transition-colors data-[resize-handle-state=hover]:bg-primary/40 data-[resize-handle-active]:bg-primary/60 focus-visible:bg-ring focus-visible:outline-none",
              sidebarCollapsed && "hidden"
            )}
          />

          {/* Main Content */}
          <Panel defaultSize={80} minSize={50} className="bg-ground">
            {/* autoSaveId persists the workspace/inspector split between sessions */}
            <PanelGroup direction="vertical" className="h-full" autoSaveId="dlman-workspace-split">
              <Panel id="workspace" order={1} defaultSize={devMode && showDevConsole ? 70 : 100} minSize={30}>
                {workspace === "unpack" ? (
                  <UnpackTasksView />
                ) : workspace === "collector" ? (
                  <LinkCollectorView />
                ) : (
                  <MainContent />
                )}
              </Panel>

              {/* Contextual inspector (design.md §10) */}
              {showInspector && (
                <>
                  <PanelResizeHandle
                    className="group h-1.5 bg-ground cursor-row-resize flex items-center justify-center"
                    aria-label={t("inspector.resize")}
                  >
                    <div className="w-8 h-0.5 rounded-full bg-muted-foreground/30" />
                  </PanelResizeHandle>
                  <Panel id="inspector" order={2} defaultSize={35} minSize={15} maxSize={70} className="bg-ground px-4 pb-4">
                    <div className="h-full overflow-hidden rounded-xl border bg-card">
                      <Inspector target={inspectorTarget} />
                    </div>
                  </Panel>
                </>
              )}

              {/* Dev Console - resizable, collapsible */}
              {devMode && showDevConsole && (
                <>
                  <PanelResizeHandle className="h-1.5 bg-border hover:bg-primary/50 transition-colors cursor-row-resize flex items-center justify-center">
                    <div className="w-8 h-0.5 rounded-full bg-muted-foreground/30" />
                  </PanelResizeHandle>
                  <Panel 
                    id="dev-console"
                    order={3}
                    defaultSize={30} 
                    minSize={consoleCollapsed ? 3 : 10} 
                    maxSize={consoleCollapsed ? 3 : 60}
                    collapsible
                  >
                    <DevConsole 
                      isCollapsed={consoleCollapsed} 
                      onToggleCollapse={() => setConsoleCollapsed(!consoleCollapsed)} 
                    />
                  </Panel>
                </>
              )}
            </PanelGroup>
          </Panel>
        </PanelGroup>
      </div>

      {/* Global status (design.md §14) */}
      <StatusBar />
    </div>
  );
}
