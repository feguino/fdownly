import { useTranslation } from "react-i18next";
import { PackageOpen } from "@/components/ui/icons";
import { COUNT, MAIN_ICON, mainItemClass } from "./sidebar-styles";
import { useExtractionStore } from "@/stores/extraction";

/** Sidebar entry for the Unpack Tasks workspace (design.md §5, §11.5). */
export function UnpackTasksEntry() {
  const { t } = useTranslation();
  const active = useExtractionStore((s) => s.workspace === "unpack");
  // Items that need the user: running, waiting for a password, failed, or ready to extract.
  const attention = useExtractionStore((s) => {
    const keys = new Set<string>();
    let n = 0;
    for (const task of s.tasks.values()) {
      keys.add(task.archive_key);
      if (["queued", "extracting", "needs_decision", "needs_password", "failed"].includes(task.status)) n++;
    }
    for (const set of s.sets) if (!keys.has(set.key) && set.state === "ready") n++;
    return n;
  });

  return (
    <button
      type="button"
      onClick={() => useExtractionStore.getState().setWorkspace(active ? "downloads" : "unpack")}
      aria-pressed={active}
      className={mainItemClass(active)}
    >
      <PackageOpen className={MAIN_ICON} />
      <span className="truncate flex-1">{t("extraction.title")}</span>
      {attention > 0 && <span className={COUNT}>{attention}</span>}
    </button>
  );
}
