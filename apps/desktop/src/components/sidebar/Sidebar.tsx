import { ScrollArea } from "@/components/ui/scroll-area";
import { QueueList } from "./QueueList";
import { FolderList } from "./FolderList";
import { PackageList } from "./PackageList";
import { UnpackTasksEntry } from "./UnpackTasksEntry";
import { LinkCollectorEntry } from "./LinkCollectorEntry";
import { SidebarSeparator } from "./SidebarSection";

/**
 * Queues, categories and packages scroll; the two workspaces stay pinned at
 * the bottom. Live activity is in the status bar, so the sidebar stays a
 * navigation list (artboard: Detailed and List views).
 */
export function Sidebar() {
  return (
    <div className="flex flex-col h-full bg-ground overflow-hidden min-w-0">
      <ScrollArea className="flex-1 min-w-0 [&_[data-radix-scroll-area-viewport]>div]:!block">
        <div className="px-2.5 py-2 min-w-0 overflow-hidden">
          <QueueList />
          <SidebarSeparator />
          <FolderList />
          <SidebarSeparator />
          <PackageList />
        </div>
      </ScrollArea>

      {/* Workspaces: staged links (DL-009) and archive extraction */}
      <div className="px-2.5 pb-2">
        <SidebarSeparator />
        <LinkCollectorEntry />
        <UnpackTasksEntry />
      </div>
    </div>
  );
}
