import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import { Power } from "@/components/ui/icons";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { useDownloadStore } from "@/stores/downloads";
import { useSettingsStore } from "@/stores/settings";
import { usePowerActionStore, type PendingPowerAction, type PowerAction } from "@/stores/power-action";
import { isTauri } from "@/lib/app-actions";
import { showMainWindow } from "@/lib/system-tray";
import { notifyAlways } from "@/lib/notifications";
import i18n from "@/i18n";
import type { Download } from "@/types";

/** Time for a queue to start its next download before "all finished" counts. */
const SETTLE_MS = 10_000;
/** Time the user has to cancel. */
const COUNTDOWN_S = 60;

async function runPowerAction(action: PowerAction) {
  usePowerActionStore.getState().clear();
  if (!isTauri()) {
    toast.info(i18n.t("appMenu.desktopOnly"));
    return;
  }
  try {
    await invoke("run_power_action", { action });
  } catch (err) {
    toast.error(i18n.t("afterDownloads.failed", { error: String(err) }));
  }
}

/**
 * The countdown before powering off, sleeping or hibernating. Two things ask
 * for it through usePowerActionStore: Settings ▸ General ▸ Sleep ▸ When all
 * downloads finish, watched here (every download that ran has finished, none
 * paused by the user, and nothing else starts), and a queue's "after the
 * queue finishes" action (checkQueueCompletion in lib/events.ts).
 */
export function AfterDownloadsDialog() {
  const pending = usePowerActionStore((s) => s.pending);
  // Downloads seen running since the last time everything finished.
  const ran = useRef(new Set<string>());

  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | null = null;
    const check = (downloads: Map<string, Download>) => {
      let running = false;
      for (const d of downloads.values()) {
        if (d.status === "downloading") {
          running = true;
          ran.current.add(d.id);
        }
      }
      if (timer) clearTimeout(timer);
      timer = null;
      if (running || ran.current.size === 0) return;
      timer = setTimeout(() => {
        const action = useSettingsStore.getState().settings.after_downloads_action ?? "none";
        const now = useDownloadStore.getState().downloads;
        const ids = [...ran.current];
        if ([...now.values()].some((d) => d.status === "downloading")) return;
        ran.current.clear();
        const finished = ids.map((id) => now.get(id)?.status);
        // A download the user paused means they are still at the computer.
        if (finished.includes("paused") || !finished.includes("completed")) return;
        if (action !== "none") usePowerActionStore.getState().request({ action });
      }, SETTLE_MS);
    };
    check(useDownloadStore.getState().downloads);
    const unsubscribe = useDownloadStore.subscribe((s, prev) => {
      if (s.downloads !== prev.downloads) check(s.downloads);
    });
    return () => {
      unsubscribe();
      if (timer) clearTimeout(timer);
    };
  }, []);

  return (
    <AlertDialog open={pending !== null} onOpenChange={(open) => !open && usePowerActionStore.getState().clear()}>
      {/* A new key per request restarts the countdown at 60. */}
      {pending && <Countdown key={pending.id} request={pending} />}
    </AlertDialog>
  );
}

function Countdown({ request }: { request: PendingPowerAction }) {
  const { t } = useTranslation();
  const [left, setLeft] = useState(COUNTDOWN_S);
  const { action, queueName } = request;
  const title = queueName ? t("afterDownloads.queueTitle", { name: queueName }) : t("afterDownloads.title");

  // Bring the window up so the countdown can be seen and cancelled.
  useEffect(() => {
    if (isTauri()) void showMainWindow();
    void notifyAlways(title, t(`afterDownloads.countdown.${action}`, { count: COUNTDOWN_S }));
    // Once per request.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (left <= 0) {
      void runPowerAction(action);
      return;
    }
    const id = setTimeout(() => setLeft((n) => n - 1), 1000);
    return () => clearTimeout(id);
  }, [left, action]);

  return (
    <AlertDialogContent>
      <AlertDialogHeader>
        <AlertDialogTitle className="flex items-center gap-2">
          <Power className="h-5 w-5" />
          {title}
        </AlertDialogTitle>
        <AlertDialogDescription>{t(`afterDownloads.countdown.${action}`, { count: left })}</AlertDialogDescription>
      </AlertDialogHeader>
      <AlertDialogFooter>
        <AlertDialogCancel autoFocus>{t("common.cancel")}</AlertDialogCancel>
        <AlertDialogAction onClick={() => void runPowerAction(action)}>{t(`afterDownloads.now.${action}`)}</AlertDialogAction>
      </AlertDialogFooter>
    </AlertDialogContent>
  );
}
