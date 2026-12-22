import type { Package } from "@/types";
import { useDownloadStore } from "@/stores/downloads";
import { usePackageStore } from "@/stores/packages";
import { useViewPreferences } from "@/stores/view-preferences";

export function selectionMembers(ids: Set<string>, packageIds: Set<string>, packages: Map<string, Package>) {
  const members = new Set(ids);
  for (const id of packageIds) {
    for (const member of packages.get(id)?.member_ids ?? []) members.add(member);
  }
  return [...members];
}

export function clearWorkspaceSelection() {
  const prefs = useViewPreferences.getState();
  if (prefs.viewMode === "list") {
    useViewPreferences.setState({ openDetails: [] });
  } else if (prefs.inspectorOpen && (useDownloadStore.getState().selectedIds.size || usePackageStore.getState().selectedPackageIds.size)) {
    useViewPreferences.setState({ keepEmptyInspector: true });
  }
  usePackageStore.getState().setActivePackageId(null);
  useDownloadStore.getState().clearSelection();
}

export function selectContextDownload(id: string) {
  const store = useDownloadStore.getState();
  const prefs = useViewPreferences.getState();
  if (!store.selectedIds.has(id)) {
    usePackageStore.getState().setActivePackageId(null);
    store.setSelected([id]);
  }
  if (prefs.viewMode === "list") {
    const { selectedIds } = useDownloadStore.getState();
    const openDetails = prefs.openDetails.filter((open) => selectedIds.has(open));
    if (openDetails.length !== prefs.openDetails.length) useViewPreferences.setState({ openDetails });
  }
  store.setFocusedId(id);
}

// Scrollbar presses, menus rendered in portals and row controls are not blank space.
export function isWorkspaceBackground(e: React.MouseEvent<Element>) {
  const el = e.currentTarget;
  const target = e.target as Element;
  const rect = el.getBoundingClientRect();
  const x = e.clientX - rect.left - el.clientLeft;
  const y = e.clientY - rect.top - el.clientTop;
  return el.contains(target) && x >= 0 && x < el.clientWidth && y >= 0 && y < el.clientHeight &&
    !target.closest('[data-download-item], [role="row"], button, a, input, textarea, [role="checkbox"], [role="menuitem"]');
}
