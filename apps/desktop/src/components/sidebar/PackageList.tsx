import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Layers, Folder, FolderPlus, Settings2, Trash2 } from "@/components/ui/icons";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { SidebarSectionHeader } from "./SidebarSection";
import { COUNT, SUB_ICON, addItemClass, subItemClass } from "./sidebar-styles";
import { usePackageStore, usePackagesArray, type PackageFilter } from "@/stores/packages";
import { useViewPreferences } from "@/stores/view-preferences";
import { useDownloadStore } from "@/stores/downloads";
import { openCreatePackageDialog } from "@/components/dialogs/CreatePackageDialog";
import { confirmDeletePackage } from "@/components/downloads/detailed/package-commands";
import type { Package } from "@/types";
import { showDownloadsWorkspace, useExtractionStore } from "@/stores/extraction";

/** Sidebar "Packages" section (design.md §5). Selecting one switches to the grouped Detailed view. */
export function PackageList() {
  const { t } = useTranslation();
  const [expanded, setExpanded] = useState(true);
  const packages = usePackagesArray();
  const packageFilter = usePackageStore((s) => s.packageFilter);
  const inDownloads = useExtractionStore((s) => s.workspace === "downloads");

  const select = (filter: PackageFilter, pkg?: Package) => {
    showDownloadsWorkspace();
    const store = usePackageStore.getState();
    // Clicking the active filter again clears it.
    store.setPackageFilter(packageFilter === filter ? null : filter);
    const prefs = useViewPreferences.getState();
    if (filter !== null) {
      prefs.setViewMode("detailed");
      prefs.setGroupByPackage(true);
    }
    if (pkg) {
      store.setActivePackageId(pkg.id);
      useDownloadStore.getState().clearSelection();
    }
  };

  const openSettings = (pkg: Package) => {
    usePackageStore.getState().setActivePackageId(pkg.id);
    useDownloadStore.getState().clearSelection();
    const prefs = useViewPreferences.getState();
    prefs.setInspectorOpen(true);
    prefs.setInspectorTab("package");
  };

  return (
    <div>
      <SidebarSectionHeader icon={Layers} label={t("packages.title")} expanded={expanded} onToggle={() => setExpanded(!expanded)} />

      {expanded && (
        <div className="mt-0.5 space-y-0.5">
          <button type="button" className={subItemClass(inDownloads && packageFilter === "all")} onClick={() => select("all")}>
            <Layers className={SUB_ICON} />
            <span className="truncate flex-1">{t("packages.allPackages")}</span>
          </button>

          {packages.map((pkg) => (
            <ContextMenu key={pkg.id}>
              <ContextMenuTrigger asChild>
                <button
                  type="button"
                  className={subItemClass(inDownloads && packageFilter === pkg.id)}
                  onClick={() => select(pkg.id, pkg)}
                  title={pkg.name}
                >
                  <Folder className={`${SUB_ICON} text-warning`} />
                  <span className="truncate flex-1">{pkg.name}</span>
                  <span className={COUNT}>{pkg.member_ids.length}</span>
                </button>
              </ContextMenuTrigger>
              <ContextMenuContent>
                <ContextMenuItem onClick={() => openSettings(pkg)}>
                  <Settings2 className="me-2 h-4 w-4" />
                  {t("packages.settings")}
                </ContextMenuItem>
                <ContextMenuSeparator />
                <ContextMenuItem className="text-destructive focus:text-destructive" onClick={() => confirmDeletePackage(pkg)}>
                  <Trash2 className="me-2 h-4 w-4" />
                  {t("packages.removePackage")}
                </ContextMenuItem>
              </ContextMenuContent>
            </ContextMenu>
          ))}

          <button
            type="button"
            className={addItemClass}
            onClick={() => openCreatePackageDialog(Array.from(useDownloadStore.getState().selectedIds))}
          >
            <FolderPlus className="h-3.5 w-3.5 shrink-0" />
            {t("packages.newPackage")}
          </button>
        </div>
      )}
    </div>
  );
}
