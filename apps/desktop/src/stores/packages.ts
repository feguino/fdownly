import { create } from "zustand";
import { useShallow } from "zustand/react/shallow";
import { invoke } from "@tauri-apps/api/core";
import type { Package, PackageOptions } from "@/types";

/**
 * Packages (design.md §8). The backend (SQLite) is the source of truth; every
 * mutation goes through a Tauri command and replaces local state with the
 * result. In a plain browser (vite preview) a local fallback keeps the UI usable.
 */

const isTauri = () =>
  typeof window !== "undefined" &&
  (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

/** Sidebar package filter: null = no package filter, "all" = grouped overview, else one package. */
export type PackageFilter = null | "all" | string;

interface PackageState {
  packages: Map<string, Package>;
  /** downloadId → packageId, derived from `packages`. */
  membership: Map<string, string>;
  packageFilter: PackageFilter;
  /** Package header the user selected in the table (drives the inspector). */
  selectedPackageIds: Set<string>;
  togglePackageSelection: (id: string) => void;

  setPackages: (packages: Package[]) => void;
  setPackageFilter: (filter: PackageFilter) => void;
  setActivePackageId: (id: string | null) => void;

  loadFromBackend: () => Promise<void>;
  createPackage: (options: PackageOptions, memberIds: string[]) => Promise<Package>;
  updatePackage: (id: string, options: PackageOptions) => Promise<Package>;
  deletePackage: (id: string) => Promise<void>;
  setMembership: (downloadIds: string[], packageId: string | null) => Promise<void>;
}

function deriveMembership(packages: Map<string, Package>): Map<string, string> {
  const membership = new Map<string, string>();
  for (const pkg of packages.values()) {
    for (const id of pkg.member_ids) membership.set(id, pkg.id);
  }
  return membership;
}

function toMap(list: Package[]): Map<string, Package> {
  return new Map(list.map((p) => [p.id, p]));
}

/** Mirror of the backend's folder sanitizer, used only by the browser fallback and previews. */
export function sanitizeFolderName(raw: string): string {
  return raw
    .replace(/[<>:"/\\|?*\u0000-\u001f]/g, "_")
    .trim()
    .replace(/[. ]+$/, "");
}

/** Effective folder for new members; appends the subfolder exactly once. */
export function resolvePackageFolder(pkg: Pick<Package, "parent_path" | "create_subfolder" | "folder_name">, defaultPath: string): string {
  const parent = (pkg.parent_path || defaultPath).replace(/[\\/]+$/, "");
  if (!pkg.create_subfolder) return parent;
  const sep = parent.includes("\\") && !parent.includes("/") ? "\\" : "/";
  return `${parent}${sep}${pkg.folder_name}`;
}

// ---- Browser fallback (no backend) ---------------------------------------

function localApply(state: PackageState, fn: (draft: Map<string, Package>) => void): Package[] {
  const draft = new Map(
    Array.from(state.packages.entries()).map(([id, p]) => [id, { ...p, member_ids: [...p.member_ids] }])
  );
  fn(draft);
  return Array.from(draft.values());
}

function detach(draft: Map<string, Package>, ids: string[]) {
  for (const p of draft.values()) p.member_ids = p.member_ids.filter((m) => !ids.includes(m));
}

export const usePackageStore = create<PackageState>()((set, get) => ({
  packages: new Map(),
  membership: new Map(),
  packageFilter: null,
  selectedPackageIds: new Set(),

  setPackages: (list) => {
    const packages = toMap(list);
    const { selectedPackageIds, packageFilter } = get();
    set({
      packages,
      membership: deriveMembership(packages),
      selectedPackageIds: new Set([...selectedPackageIds].filter((id) => packages.has(id))),
      packageFilter:
        packageFilter && packageFilter !== "all" && !packages.has(packageFilter) ? null : packageFilter,
    });
  },
  setPackageFilter: (packageFilter) => set({ packageFilter }),
  setActivePackageId: (id) => set({ selectedPackageIds: new Set(id ? [id] : []) }),
  togglePackageSelection: (id) => set((state) => {
    const selectedPackageIds = new Set(state.selectedPackageIds);
    if (!selectedPackageIds.delete(id)) selectedPackageIds.add(id);
    return { selectedPackageIds };
  }),

  loadFromBackend: async () => {
    if (!isTauri()) return;
    get().setPackages(await invoke<Package[]>("get_packages"));
  },

  createPackage: async (options, memberIds) => {
    if (isTauri()) {
      const pkg = await invoke<Package>("create_package", { options, member_ids: memberIds });
      await get().loadFromBackend();
      return pkg;
    }
    const now = new Date().toISOString();
    const name = (options.name ?? "").trim();
    if (!name) throw new Error("Package name cannot be empty");
    const pkg: Package = {
      id: crypto.randomUUID(),
      name,
      parent_path: options.parent_path ?? null,
      create_subfolder: options.create_subfolder ?? true,
      folder_name: sanitizeFolderName(options.folder_name ?? name) || "_",
      default_queue_id: options.default_queue_id ?? null,
      created_at: now,
      updated_at: now,
      member_ids: [...memberIds],
    };
    get().setPackages(
      localApply(get(), (draft) => {
        detach(draft, memberIds);
        draft.set(pkg.id, pkg);
      })
    );
    return pkg;
  },

  updatePackage: async (id, options) => {
    if (isTauri()) {
      const pkg = await invoke<Package>("update_package", { id, options });
      const packages = new Map(get().packages);
      packages.set(id, pkg);
      get().setPackages(Array.from(packages.values()));
      return pkg;
    }
    const current = get().packages.get(id);
    if (!current) throw new Error("Package not found");
    if (options.name !== undefined && !options.name.trim()) throw new Error("Package name cannot be empty");
    const updated: Package = {
      ...current,
      ...options,
      name: options.name?.trim() ?? current.name,
      folder_name:
        options.folder_name !== undefined ? sanitizeFolderName(options.folder_name) || "_" : current.folder_name,
      updated_at: new Date().toISOString(),
    };
    get().setPackages(localApply(get(), (draft) => draft.set(id, updated)));
    return updated;
  },

  deletePackage: async (id) => {
    if (isTauri()) {
      await invoke("delete_package", { id });
      await get().loadFromBackend();
      return;
    }
    get().setPackages(localApply(get(), (draft) => draft.delete(id)));
  },

  setMembership: async (downloadIds, packageId) => {
    if (isTauri()) {
      const list = await invoke<Package[]>("set_package_membership", {
        download_ids: downloadIds,
        package_id: packageId,
      });
      get().setPackages(list);
      return;
    }
    get().setPackages(
      localApply(get(), (draft) => {
        detach(draft, downloadIds);
        const target = packageId ? draft.get(packageId) : undefined;
        if (target) target.member_ids.push(...downloadIds);
      })
    );
  },
}));

export const usePackagesArray = () =>
  usePackageStore(useShallow((s) => Array.from(s.packages.values())));

export async function loadPackagesFromBackend(): Promise<void> {
  await usePackageStore.getState().loadFromBackend();
}
