import { bootLanguage, initialLanguage } from "@/i18n/apply";
import { LanguageSelect } from "@/components/settings/LanguageSelect";
import { useSettingsStore } from "@/stores/settings";
import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useTranslation } from "react-i18next";
import { CheckCircle2, Download, Loader2 } from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { BrowserSetup } from "@/components/settings/BrowserSetup";

interface Tool {
  tool: string;
  source: "managed" | "system" | "missing";
  supported: boolean;
  action: string | null;
  progress: number | null;
  error: string | null;
}

const NAMES: Record<string, string> = { "yt-dlp": "yt-dlp", ffmpeg: "FFmpeg" };

/**
 * The last step of installing, shown once at the first start: download the video
 * tools and add the browser extension. Both can wait; Settings has them too.
 */
export function SetupDialog() {
  const { t } = useTranslation();
  const language = useSettingsStore((s) => s.settings.language);
  const loaded = useSettingsStore((s) => s.loaded);
  const languageInitialized = useRef(false);
  const [open, setOpen] = useState(false);
  const [tools, setTools] = useState<Tool[]>([]);
  const [failure, setFailure] = useState("");

  useEffect(() => {
    if (!("__TAURI_INTERNALS__" in window)) return;
    invoke<boolean>("setup_pending").then(setOpen).catch(console.error);
  }, []);

  useEffect(() => {
    if (!open || !loaded || languageInitialized.current) return;
    languageInitialized.current = true;
    const detected = bootLanguage();
    if (!initialLanguage && language === "en" && detected !== language) {
      useSettingsStore.getState().updateSettings({ language: detected });
    }
  }, [open, loaded, language]);

  const refresh = useCallback(async () => {
    try {
      setTools((await invoke<Tool[]>("media_tools")).filter((tool) => tool.supported));
    } catch (error) {
      setFailure(String(error));
    }
  }, []);

  useEffect(() => {
    if (!open) return;
    void refresh();
    const timer = window.setInterval(refresh, 750);
    return () => window.clearInterval(timer);
  }, [open, refresh]);

  const missing = tools.filter((tool) => tool.source === "missing");
  const working = tools.some((tool) => tool.action);

  async function install() {
    setFailure("");
    try {
      await Promise.all(
        missing.filter((tool) => !tool.action).map(({ tool }) => invoke("manage_media_tool", { tool, action: "install" })),
      );
    } catch (error) {
      setFailure(String(error));
    }
    await refresh();
  }

  // Downloads that are running go on after the dialog closes.
  function close() {
    setOpen(false);
    invoke("finish_setup").catch(console.error);
  }

  return (
    <Dialog open={open} onOpenChange={(next) => !next && close()}>
      <DialogContent
        className="max-h-[90vh] overflow-y-auto focus:outline-none"
        onInteractOutside={(event) => event.preventDefault()}
        // Not on the first button: a focus ring there reads as a recommendation.
        onOpenAutoFocus={(event) => { event.preventDefault(); (event.currentTarget as HTMLElement).focus(); }}
      >
        <DialogHeader>
          <DialogTitle>{t("setup.title")}</DialogTitle>
          <DialogDescription>{t("setup.intro")}</DialogDescription>
        </DialogHeader>

        {loaded && (
          <LanguageSelect value={language} onChange={(code) => useSettingsStore.getState().updateSettings({ language: code })} />
        )}

        {tools.length > 0 && (
          <section className="space-y-3">
            <h3 className="text-sm font-semibold">{t("setup.tools")}</h3>
            <p className="text-xs text-muted-foreground">{t("setup.toolsHint")}</p>
            {tools.map(({ tool, source, action, progress, error }) => (
              <div key={tool} className="space-y-1.5">
                <div className="flex items-center justify-between text-xs">
                  <span className="font-medium">{NAMES[tool] ?? tool}</span>
                  <span className="flex items-center gap-1.5 text-muted-foreground" aria-live="polite">
                    {action ? <Loader2 className="size-3.5 animate-spin" /> : source !== "missing" && <CheckCircle2 className="size-3.5 text-success" />}
                    {action ? t("dependencies.working") : t(source === "missing" ? "dependencies.missing" : "setup.ready")}
                    {progress != null && ` ${progress}%`}
                  </span>
                </div>
                {progress != null && (
                  <div role="progressbar" aria-label={NAMES[tool] ?? tool} aria-valuenow={progress} className="h-1.5 overflow-hidden rounded-full bg-track">
                    <div className="h-full bg-flow" style={{ width: `${progress}%` }} />
                  </div>
                )}
                {error && <p role="alert" className="break-words text-xs text-destructive">{error}</p>}
              </div>
            ))}
            {missing.length > 0 && !working && (
              <Button size="sm" onClick={install}>
                <Download className="size-4 me-1.5" />{t("setup.download")}
              </Button>
            )}
            {failure && <p role="alert" className="break-words text-xs text-destructive">{failure}</p>}
          </section>
        )}

        <section className="space-y-3">
          <h3 className="text-sm font-semibold">{t("setup.extension")}</h3>
          <BrowserSetup />
        </section>

        <DialogFooter className="items-center gap-2 sm:justify-between">
          <p className="text-xs text-muted-foreground">{t("setup.later")}</p>
          <Button variant="outline" onClick={close}>{t(missing.length && !working ? "setup.skip" : "setup.done")}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
