import { useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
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
      const reason = offline ? "Offline" : metered ? "Metered connection" : "";
      if (!reason && last === "") return;
      const previous = last;
      last = undefined;
      try {
        await invoke("set_network_blocked", { blocked: !!reason });
        if (disposed || sample !== version) return;
        if (reason !== previous && (previous || reason)) {
          toast.info(reason ? reason + " · Downloads paused" : "Connection available · Resuming downloads",
            { id: "network-policy" });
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
}
