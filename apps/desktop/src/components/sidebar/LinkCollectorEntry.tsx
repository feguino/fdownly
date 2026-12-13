import { useTranslation } from "react-i18next";
import { Inbox } from "@/components/ui/icons";
import { COUNT, MAIN_ICON, mainItemClass } from "./sidebar-styles";
import { useExtractionStore } from "@/stores/extraction";
import { useLinkCollector } from "@/stores/link-collector";

/** Sidebar entry for the Link Collector workspace (DL-009). */
export function LinkCollectorEntry() {
  const { t } = useTranslation();
  const active = useExtractionStore((s) => s.workspace === "collector");
  const count = useLinkCollector((s) => s.links.length);

  return (
    <button
      type="button"
      onClick={() => useExtractionStore.getState().setWorkspace(active ? "downloads" : "collector")}
      aria-pressed={active}
      className={mainItemClass(active)}
    >
      <Inbox className={MAIN_ICON} />
      <span className="truncate flex-1">{t("collector.title")}</span>
      {count > 0 && <span className={COUNT}>{count}</span>}
    </button>
  );
}
