import { appColor } from "@/lib/app-colors";
import { useState, useCallback } from "react";
import { motion, AnimatePresence } from "framer-motion";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";
import {
  Folder,
  FolderOpen,
  Plus,
  MoreHorizontal,
  Edit,
  Palette,
  Trash2,
} from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { useCategoryStore, useCategoriesArray, Category, translateCategoryName } from "@/stores/categories";
import { getCategoryDownloadPath } from "@/lib/download-path";
import { CategoryDialog } from "@/components/dialogs/CategoryDialog";
import { DroppableSidebarItem } from "@/components/dnd/DroppableSidebarItem";
import { SidebarSectionHeader } from "./SidebarSection";
import { ROW_COUNT, ROW_MENU, SUB_ICON, addItemClass, subItemClass } from "./sidebar-styles";
import { useSidebarCounts } from "@/lib/sidebar-counts";
import { getCategoryIcon } from "@/lib/categoryIcons";
import { showDownloadsWorkspace, useExtractionStore } from "@/stores/extraction";

// Check if we're in Tauri context
const isTauri = () => typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__ !== undefined;

export function FolderList() {
  const counts = useSidebarCounts();
  const inDownloads = useExtractionStore((s) => s.workspace === "downloads");
  const { t } = useTranslation();
  const [expanded, setExpanded] = useState(true);
  const [editingCategory, setEditingCategory] = useState<Category | null>(null);
  const [showCategoryDialog, setShowCategoryDialog] = useState(false);
  const categories = useCategoriesArray();
  const { selectedCategoryId, setSelectedCategory, removeCategory } = useCategoryStore();

  const handleAddCategory = useCallback(() => {
    setEditingCategory(null);
    setShowCategoryDialog(true);
  }, []);

  const handleEditCategory = useCallback((category: Category) => {
    setEditingCategory(category);
    setShowCategoryDialog(true);
  }, []);

  const handleDeleteCategory = useCallback((id: string) => {
    removeCategory(id);
  }, [removeCategory]);

  const handleOpenCategoryFolder = useCallback(async (category: Category) => {
    if (!isTauri()) {
      toast.info(t('toasts.openFolderDesktopOnly'));
      return;
    }

    try {
      const folderPath = await getCategoryDownloadPath(category.id);
      await invoke("open_folder", { path: folderPath });
    } catch (err) {
      console.error("Failed to open category folder:", err);
      toast.error(t('toasts.openFolderFailed'));
    }
  }, [t]);

  return (
    <>
      <div>
        {/* Header */}
        <SidebarSectionHeader icon={Folder} label={t('sidebar.categories')} expanded={expanded} onToggle={() => setExpanded(!expanded)} />

        {/* Category Items */}
        <AnimatePresence initial={false}>
          {expanded && (
            <motion.div
              initial={{ height: 0, opacity: 0 }}
              animate={{ height: "auto", opacity: 1 }}
              exit={{ height: 0, opacity: 0 }}
              transition={{ duration: 0.2 }}
              className="overflow-hidden"
            >
              <div className="mt-0.5 space-y-0.5">
                {/* All Categories option */}
                <div
                  onClick={() => { setSelectedCategory(null); showDownloadsWorkspace(); }}
                  className={subItemClass(inDownloads && selectedCategoryId === null)}
                >
                  <FolderOpen className={SUB_ICON} />
                  <span className="truncate flex-1">{t('sidebar.allCategories')}</span>
                </div>

                {categories.map((category) => {
                  const iconConfig = getCategoryIcon(category.icon, category.name);
                  const IconComponent = iconConfig.icon;
                  
                  return (
                    <DroppableSidebarItem key={category.id} id={category.id} type="category">
                      <ContextMenu>
                        <ContextMenuTrigger asChild>
                          <div
                            onClick={() => { setSelectedCategory(category.id); showDownloadsWorkspace(); }}
                            className={subItemClass(inDownloads && selectedCategoryId === category.id)}
                          >
                            <IconComponent className={SUB_ICON} style={{ color: appColor(category.color) }} />
                            <span className="truncate flex-1">
                              {translateCategoryName(category.name)}
                            </span>
                            <span className={ROW_COUNT}>{counts.byCategory.get(category.id) ?? 0}</span>

                            {/* More menu */}
                            <DropdownMenu>
                              <DropdownMenuTrigger asChild>
                                <Button
                                  variant="ghost"
                                  size="icon"
                                  className={ROW_MENU}
                                  onClick={(e) => e.stopPropagation()}
                                >
                                  <MoreHorizontal className="h-3 w-3" />
                                </Button>
                              </DropdownMenuTrigger>
                              <DropdownMenuContent align="end">
                                <DropdownMenuItem onClick={(e) => { e.stopPropagation(); handleOpenCategoryFolder(category); }}>
                                  <FolderOpen className="h-4 w-4 mr-2" />
                                  {t('categories.openFolder')}
                                </DropdownMenuItem>
                                <DropdownMenuSeparator />
                                <DropdownMenuItem onClick={(e) => { e.stopPropagation(); handleEditCategory(category); }}>
                                  <Edit className="h-4 w-4 mr-2" />
                                  {t('categories.editCategory')}
                                </DropdownMenuItem>
                                <DropdownMenuItem onClick={(e) => { e.stopPropagation(); handleEditCategory(category); }}>
                                  <Palette className="h-4 w-4 mr-2" />
                                  {t('categories.changeColor')}
                                </DropdownMenuItem>
                                <DropdownMenuSeparator />
                                <DropdownMenuItem
                                  className="text-destructive focus:text-destructive"
                                  onClick={(e) => { e.stopPropagation(); handleDeleteCategory(category.id); }}
                                >
                                  <Trash2 className="h-4 w-4 mr-2" />
                                  {t('categories.deleteCategory')}
                                </DropdownMenuItem>
                              </DropdownMenuContent>
                            </DropdownMenu>
                          </div>
                        </ContextMenuTrigger>
                        <ContextMenuContent>
                          <ContextMenuItem onClick={() => handleOpenCategoryFolder(category)}>
                            <FolderOpen className="h-4 w-4 mr-2" />
                            {t('categories.openFolder')}
                          </ContextMenuItem>
                          <ContextMenuSeparator />
                          <ContextMenuItem onClick={() => handleEditCategory(category)}>
                            <Edit className="h-4 w-4 mr-2" />
                            {t('categories.editCategory')}
                          </ContextMenuItem>
                          <ContextMenuItem onClick={() => handleEditCategory(category)}>
                            <Palette className="h-4 w-4 mr-2" />
                            {t('categories.changeColor')}
                          </ContextMenuItem>
                          <ContextMenuSeparator />
                          <ContextMenuItem
                            className="text-destructive focus:text-destructive"
                            onClick={() => handleDeleteCategory(category.id)}
                          >
                            <Trash2 className="h-4 w-4 mr-2" />
                            {t('categories.deleteCategory')}
                          </ContextMenuItem>
                        </ContextMenuContent>
                      </ContextMenu>
                    </DroppableSidebarItem>
                  );
                })}


                {/* Add Category Button */}
                <button type="button" className={addItemClass} onClick={handleAddCategory}>
                  <Plus className="h-3.5 w-3.5 shrink-0" />
                  {t('categories.addCategory')}
                </button>
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>

      {/* Category Dialog */}
      <CategoryDialog
        open={showCategoryDialog}
        onOpenChange={setShowCategoryDialog}
        editCategory={editingCategory}
      />
    </>
  );
}
