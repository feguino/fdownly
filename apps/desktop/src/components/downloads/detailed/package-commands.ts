import { toast } from "sonner";
import i18n from "i18next";
import { usePackageStore } from "@/stores/packages";
import { useUIStore } from "@/stores/ui";
import type { Package } from "@/types";

const t = (key: string, opts?: Record<string, unknown>) => i18n.t(key, opts);

/** Logical membership change; never moves files (design.md §8.1). */
export async function assignToPackage(downloadIds: string[], pkg: Package) {
  try {
    await usePackageStore.getState().setMembership(downloadIds, pkg.id);
    toast.success(t("packages.toasts.assigned", { n: downloadIds.length, name: pkg.name }));
  } catch (err) {
    toast.error(t("packages.toasts.failed", { error: String(err) }));
  }
}

export async function removeFromPackage(downloadIds: string[]) {
  try {
    await usePackageStore.getState().setMembership(downloadIds, null);
    toast.success(t("packages.toasts.removedMembers", { n: downloadIds.length }));
  } catch (err) {
    toast.error(t("packages.toasts.failed", { error: String(err) }));
  }
}

/** Delete a package after confirmation; its downloads stay as standalone items. */
export function confirmDeletePackage(pkg: Package) {
  useUIStore.getState().openConfirmDialog({
    title: t("packages.confirmDelete.title", { name: pkg.name }),
    description: t("packages.confirmDelete.description", { n: pkg.member_ids.length }),
    confirmLabel: t("packages.removePackage"),
    cancelLabel: t("common.cancel"),
    variant: "destructive",
    onConfirm: async () => {
      try {
        await usePackageStore.getState().deletePackage(pkg.id);
        toast.success(t("packages.toasts.deleted", { name: pkg.name }));
      } catch (err) {
        toast.error(t("packages.toasts.failed", { error: String(err) }));
      }
    },
  });
}

/** Longest common filename prefix, trimmed to a readable name (e.g. "archive.part1.rar" → "archive"). */
export function suggestPackageName(filenames: string[]): string {
  if (filenames.length === 0) return "";
  if (filenames.length === 1) return filenames[0].replace(/(\.part\d+)?\.[^.]+$/i, "");
  let prefix = filenames[0];
  for (const f of filenames.slice(1)) {
    let i = 0;
    while (i < prefix.length && i < f.length && prefix[i].toLowerCase() === f[i].toLowerCase()) i++;
    prefix = prefix.slice(0, i);
  }
  const cleaned = prefix.replace(/[\s._-]*part\d*$/i, "").replace(/[\s._\-(]+$/, "");
  return cleaned.length >= 3 ? cleaned : "";
}
