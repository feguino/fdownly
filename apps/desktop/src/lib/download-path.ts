// Utilities for determining download paths based on OS and category

import { homeDir } from '@tauri-apps/api/path';
import { useCategoryStore, type Category } from '@/stores/categories';
import { useSettingsStore } from '@/stores/settings';

// Check if we're in Tauri context
const isTauri = () => typeof window !== 'undefined' && (window as any).__TAURI_INTERNALS__ !== undefined;

/**
 * Resolve path with ~ replaced by home directory
 */
export async function resolvePath(path: string): Promise<string> {
  if (!isTauri()) {
    return path;
  }
  
  if (path.startsWith('~')) {
    try {
      const home = await homeDir();
      return path.replace(/^~/, home.replace(/\/$/, ''));
    } catch (err) {
      console.error('Failed to resolve home dir:', err);
      return path;
    }
  }
  
  return path;
}

/**
 * Get the default base download path from settings
 * This uses the user's configured default_download_path
 */
export async function getDefaultBasePath(): Promise<string> {
  const settings = useSettingsStore.getState().settings;
  const basePath = settings.default_download_path || '~/Downloads';
  
  // Resolve ~ to actual home directory
  return await resolvePath(basePath);
}

/**
 * Get the download path for a specific category
 * - If category has customPath set, use that
 * - Otherwise, use settings.default_download_path + /CategoryName
 */
export async function getCategoryDownloadPath(catId: string | null): Promise<string> {
  const basePath = await getDefaultBasePath();
  
  if (!catId) {
    return basePath;
  }
  
  const category = useCategoryStore.getState().categories.get(catId);
  if (!category) {
    return basePath;
  }
  
  // If category has a custom path, use it (resolve it too)
  if (category.customPath) {
    return await resolvePath(category.customPath);
  }
  
  // Otherwise, add category folder to base path
  return `${basePath}/${category.name}`;
}

/**
 * Detect category from file extension
 */
export function detectCategoryFromFilename(filename: string): Category | null {
  const name = filename.trim();
  const dot = name.lastIndexOf('.');
  if (dot <= 0 || dot === name.length - 1) return null;
  const ext = name.slice(dot + 1).toLowerCase();

  // Extensions typed by the user may carry a dot, capitals or spaces.
  const normalize = (e: string) => e.trim().replace(/^\.+/, '').toLowerCase();
  const categories = useCategoryStore.getState().categories;
  for (const category of categories.values()) {
    if (category.extensions.some((e) => normalize(e) === ext)) {
      return category;
    }
  }
  
  return null;
}

/**
 * Get full download path for a file, including category subfolder
 */
export async function getDownloadPathForFile(filename: string, overrideCategoryId?: string): Promise<{
  path: string;
  category: Category | null;
}> {
  // Detect category from filename if not overridden
  let category: Category | null = null;
  
  if (overrideCategoryId) {
    category = useCategoryStore.getState().categories.get(overrideCategoryId) || null;
  } else {
    category = detectCategoryFromFilename(filename);
  }
  
  const path = await getCategoryDownloadPath(category?.id || null);
  
  return { path, category };
}
