import { useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import i18n from "@/i18n";
import { useSettingsStore } from "@/stores/settings";
import { isTauri } from "@/lib/app-actions";

export function useNetworkPolicy() {
  const saver = useSettingsStore((s) => s.settings.data_saver);
  useEffect(() => {
    if (!isTauri()) return;
    const connection = (navigator as Navigator & {
      connection?: EventTarget & { saveData?: boolean; type?: string };
    }).connection;
    let disposed = false;
    let version = 0;
    let last: string | undefined;
    const check = async () => {
      const sample = ++version;
      const offline = !navigator.onLine;
      const metered = !offline && saver && (connection?.saveData || connection?.type === "cellular"
        || await invoke<boolean>("network_cost").catch(() => false));
      if (disposed || sample !== version) return;
      const reason = offline ? "offline" : metered ? "metered" : "";
      if (!reason && last === "") return;
      const previous = last;
      last = undefined;
      try {
        await invoke("set_network_blocked", { blocked: !!reason });
        if (disposed || sample !== version) return;
        if (reason !== previous && (previous || reason)) {
          const text = offline ? i18n.t("toasts.offline") : metered ? i18n.t("toasts.metered") : i18n.t("toasts.online");
          toast.info(text, { id: "network-policy" });
        }
        last = reason;
      } catch (error) {
        last = undefined;
        console.error("Could not update network policy", error);
      }
    };
    void check();
    const timer = setInterval(check, 5000);
    window.addEventListener("online", check);
    window.addEventListener("offline", check);
    connection?.addEventListener("change", check);
    return () => {
      disposed = true;
      clearInterval(timer);
      window.removeEventListener("online", check);
      window.removeEventListener("offline", check);
      connection?.removeEventListener("change", check);
    };
  }, [saver]);

  // The core stops and resumes downloads as the chosen adapter goes and comes.
  // This only says so.
  const adapter = useSettingsStore((s) => s.settings.network_adapter);
  useEffect(() => {
    if (!isTauri() || !adapter) return;
    let disposed = false;
    let gone = false;
    const check = async () => {
      const missing = await invoke<string | null>("missing_network_adapter").catch(() => null);
      if (disposed || !!missing === gone) return;
      gone = !!missing;
      if (gone) toast.warning(i18n.t("toasts.adapterGone", { name: adapter }), { id: "network-adapter", duration: Infinity });
      else toast.info(i18n.t("toasts.adapterBack", { name: adapter }), { id: "network-adapter", duration: 3000 });
    };
    void check();
    const timer = setInterval(check, 3000);
    return () => {
      disposed = true;
      clearInterval(timer);
      toast.dismiss("network-adapter");
    };
  }, [adapter]);
}
