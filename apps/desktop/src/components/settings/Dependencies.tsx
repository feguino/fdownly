import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useTranslation } from "react-i18next";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { CheckCircle2, Download, Loader2, RefreshCw } from "@/components/ui/icons";
import { SettingRow } from "./SettingRow";
import type { Settings } from "@/types";

type Preference = "auto_install_tools" | "check_tool_updates";
type Action = "install" | "update" | "remove" | "rollback" | "check";
interface Entry {
  tool: "yt-dlp" | "ffmpeg";
  source: "managed" | "system" | "missing";
  path: string | null;
  version: string | null;
  checked: boolean;
  available: string | null;
  progress: number | null;
  action: Action | null;
  rollback: boolean;
  supported: boolean;
  error: string | null;
}

export function Dependencies({ settings, onChange }: {
  settings: Settings;
  onChange: (key: Preference, value: boolean) => void;
}) {
  const { t } = useTranslation();
  const [entries, setEntries] = useState<Entry[]>([]);
  const [failure, setFailure] = useState("");
  const [confirm, setConfirm] = useState<string>();
  const [pending, setPending] = useState<string>();

  const refresh = useCallback(async () => {
    try {
      setEntries(await invoke<Entry[]>("media_tools"));
      setFailure("");
    } catch (e) {
      setFailure(String(e));
    }
  }, []);

  const busy = entries.some((entry) => entry.action);
  useEffect(() => {
    void refresh();
    const timer = window.setInterval(refresh, busy ? 750 : 5000);
    return () => window.clearInterval(timer);
  }, [refresh, busy]);

  async function run(tool: string, action: Action) {
    setConfirm(undefined);
    setPending(tool);
    try {
      await invoke("manage_media_tool", { tool, action });
      await refresh();
    } catch (e) {
      setFailure(String(e));
    } finally {
      setPending(undefined);
    }
  }

  return (
    <div className="space-y-4">
      <header>
        <h3 className="text-base font-semibold">{t("dependencies.title")}</h3>
        <p className="mt-1 text-xs text-muted-foreground">{t("dependencies.intro")}</p>
      </header>
      {failure && <p role="alert" className="text-sm text-destructive break-words">{failure}</p>}
      {!entries.length && !failure && <Loader2 className="size-5 animate-spin" />}
      {entries.some((entry) => entry.supported) && (
        <>
          <SettingRow htmlFor="auto-tools" label={t("dependencies.auto")} hint={t("dependencies.autoHint")}>
            <Switch id="auto-tools" checked={settings.auto_install_tools} onCheckedChange={(v) => onChange("auto_install_tools", v)} />
          </SettingRow>
          <SettingRow htmlFor="check-tools" label={t("dependencies.check")} hint={t("dependencies.checkHint")}>
            <Switch id="check-tools" checked={settings.check_tool_updates} onCheckedChange={(v) => onChange("check_tool_updates", v)} />
          </SettingRow>
        </>
      )}
      {entries.map((entry) => {
        const { tool, action, progress, source, supported } = entry;
        const working = !!action || pending === tool;
        const name = tool === "ffmpeg" ? "FFmpeg + FFprobe" : "yt-dlp";
        return (
          <section key={tool} aria-label={name} className="space-y-2 rounded-xl border bg-card p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h4 className="font-semibold text-sm">{name}</h4>
              <span className="flex items-center gap-1.5 text-xs text-muted-foreground" aria-live="polite">
                {working ? <Loader2 className="size-3.5 animate-spin" /> :
                  source !== "missing" && <CheckCircle2 className="size-3.5 text-success" />}
                {action ? t("dependencies.working") : t(`dependencies.${source}`)}
                {progress != null && ` ${progress}%`}
              </span>
            </div>
            <p className="text-xs text-muted-foreground">{t(tool === "ffmpeg" ? "dependencies.merge" : "dependencies.resolve")}</p>
            {entry.version && <p dir="ltr" className="text-xs tabular-nums">{entry.version}</p>}
            {entry.path && <p dir="ltr" className="break-all text-xs text-muted-foreground select-text">{entry.path}</p>}
            {entry.checked && !entry.available && !working && !entry.error && (
              <p className="text-xs text-success" role="status">{t("dependencies.current")}</p>
            )}
            {entry.available && <p className="text-xs font-medium">{t("dependencies.available", { version: entry.available })}</p>}
            {progress != null && <div role="progressbar" aria-label={name} aria-valuenow={progress} className="h-1.5 overflow-hidden rounded-full bg-track">
              <div className="h-full bg-flow" style={{ width: progress + "%" }} />
            </div>}
            {entry.error && <p role="alert" className="break-words text-xs text-destructive">{entry.error}</p>}
            {!supported && <p className="text-xs text-muted-foreground">{t("dependencies.unsupported")}</p>}
            {supported && !working && (
              <div className="flex flex-wrap items-center gap-2 pt-1">
                {source !== "managed" ? (
                  <Button size="sm" variant={source === "system" ? "outline" : "default"} onClick={() => run(tool, "install")}>
                    <Download className="size-4 me-1.5" />{t(source === "system" ? "dependencies.privateCopy" : "dependencies.install")}
                  </Button>
                ) : confirm === tool ? (
                  <>
                    <p className="basis-full text-xs">{t("dependencies.confirm", { name })}</p>
                    <Button size="sm" variant="destructive" onClick={() => run(tool, "remove")}>{t("dependencies.remove")}</Button>
                    <Button size="sm" variant="outline" onClick={() => setConfirm(undefined)}>{t("common.cancel")}</Button>
                  </>
                ) : (
                  <>
                    <Button size="sm" variant={entry.available ? "default" : "outline"} onClick={() => run(tool, entry.available ? "update" : "check")}>
                      <RefreshCw className="size-4 me-1.5" />{t(entry.available ? "dependencies.update" : "about.checkUpdates")}
                    </Button>
                    {entry.rollback && <Button size="sm" variant="outline" onClick={() => run(tool, "rollback")}>{t("dependencies.rollback")}</Button>}
                    <Button size="sm" variant="ghost" onClick={() => setConfirm(tool)}>{t("dependencies.remove")}</Button>
                  </>
                )}
              </div>
            )}
          </section>
        );
      })}
    </div>
  );
}
