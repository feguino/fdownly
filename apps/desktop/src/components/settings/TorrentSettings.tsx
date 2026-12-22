import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import { AlertTriangle, ArrowUp, ExternalLink, Link2, Network, Share2 } from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { isTauri } from "@/lib/app-actions";
import { DEFAULT_TORRENT_SETTINGS, type TorrentSettings as TorrentSettingsType } from "@/types";

interface HandlerStatus {
  mode: "registry" | "store" | "linux" | "none";
  magnet: boolean;
  torrent_file: boolean;
  /** Windows kept another app, so its Default apps settings were opened. */
  settings_opened?: boolean;
}

interface EngineStatus {
  listen_port: number | null;
  restart_needed: boolean;
}

/** Settings ▸ Torrents. Saved with the dialog, except the link handler,
 *  which the OS applies as soon as it is switched. */
export function TorrentSettings({
  value,
  onChange,
}: {
  value: TorrentSettingsType | undefined;
  onChange: (value: TorrentSettingsType) => void;
}) {
  const { t } = useTranslation();
  const s = { ...DEFAULT_TORRENT_SETTINGS, ...value };
  const set = (patch: Partial<TorrentSettingsType>) => onChange({ ...s, ...patch });

  const [handler, setHandler] = useState<HandlerStatus | null>(null);
  const [engine, setEngine] = useState<EngineStatus | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!isTauri()) return;
    const refresh = () => invoke<HandlerStatus>("torrent_handler_status").then(setHandler).catch(console.error);
    void refresh();
    invoke<EngineStatus>("torrent_engine_status").then(setEngine).catch(console.error);
    // The user may have picked FDownly in Windows Settings meanwhile.
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, []);

  const openDefaultApps = useCallback(async () => {
    try {
      await invoke("open_default_apps_settings");
    } catch (err) {
      toast.error(String(err));
    }
  }, []);

  const toggleHandler = useCallback(async (enabled: boolean) => {
    setBusy(true);
    try {
      const status = await invoke<HandlerStatus>("set_torrent_handler", { enabled });
      setHandler(status);
      if (status.settings_opened) toast.info(t("settings.torrents.handlerSettingsOpened"), { duration: 10000 });
      else if (enabled && !(status.magnet || status.torrent_file)) toast.info(t("settings.torrents.handlerPickInWindows"));
    } catch (err) {
      toast.error(String(err));
    } finally {
      setBusy(false);
    }
  }, [t]);

  const handlerOn = !!handler && (handler.magnet || handler.torrent_file);
  /** On, but Windows still opens one of the two with another app. */
  const handlerPartial = !!handler && handler.mode === "registry" && handlerOn && !(handler.magnet && handler.torrent_file);
  const uploadKb = s.upload_limit ? Math.round(s.upload_limit / 1024) : "";

  return (
    <div className="space-y-6">
      <div className="space-y-4">
        <h3 className="text-sm font-medium flex items-center gap-2">
          <Share2 className="h-4 w-4" />
          {t("settings.torrents.sharing")}
        </h3>
        <div className="pl-6 grid gap-4 sm:grid-cols-2">
          <div className="space-y-2">
            <Label htmlFor="torrent-seed-ratio">{t("settings.torrents.seedRatio")}</Label>
            <Input
              id="torrent-seed-ratio"
              type="number"
              min={0}
              max={100}
              step={0.1}
              value={s.seed_ratio}
              onChange={(e) => set({ seed_ratio: Math.max(0, Math.min(100, parseFloat(e.target.value) || 0)) })}
              className="w-28"
            />
            <p className="text-xs text-muted-foreground">{t("settings.torrents.seedRatioHint")}</p>
          </div>
          <div className="space-y-2">
            <Label htmlFor="torrent-upload-limit" className="flex items-center gap-1">
              <ArrowUp className="h-3.5 w-3.5" />
              {t("settings.torrents.uploadLimit")}
            </Label>
            <div className="flex items-center gap-2">
              <Input
                id="torrent-upload-limit"
                type="number"
                min={0}
                placeholder={t("settings.torrents.noLimit")}
                value={uploadKb}
                onChange={(e) => {
                  const kb = Math.max(0, parseInt(e.target.value) || 0);
                  set({ upload_limit: kb > 0 ? kb * 1024 : null });
                }}
                className="w-28"
              />
              <span className="text-xs text-muted-foreground">KB/s</span>
            </div>
            <p className="text-xs text-muted-foreground">{t("settings.torrents.uploadLimitHint")}</p>
          </div>
          <div className="space-y-2">
            <Label htmlFor="torrent-max-sharing">{t("settings.torrents.maxSharing")}</Label>
            <Input
              id="torrent-max-sharing"
              type="number"
              min={0}
              max={999}
              placeholder={t("settings.torrents.noLimit")}
              value={s.max_sharing || ""}
              onChange={(e) => set({ max_sharing: Math.max(0, Math.min(999, parseInt(e.target.value) || 0)) })}
              className="w-28"
            />
            <p className="text-xs text-muted-foreground">{t("settings.torrents.maxSharingHint")}</p>
          </div>
        </div>
      </div>

      <div className="space-y-4">
        <h3 className="text-sm font-medium flex items-center gap-2">
          <Network className="h-4 w-4" />
          {t("settings.torrents.connection")}
        </h3>
        <div className="pl-6 space-y-4">
          <div className="space-y-2">
            <Label htmlFor="torrent-port">{t("settings.torrents.port")}</Label>
            <Input
              id="torrent-port"
              type="number"
              min={0}
              max={65535}
              value={s.listen_port}
              onChange={(e) => set({ listen_port: Math.max(0, Math.min(65535, parseInt(e.target.value) || 0)) })}
              className="w-28"
            />
            <p className="text-xs text-muted-foreground">
              {t("settings.torrents.portHint")}
              {engine?.listen_port ? " " + t("settings.torrents.listeningOn", { port: engine.listen_port }) : ""}
            </p>
          </div>
          <div className="flex items-center justify-between gap-4">
            <div>
              <Label htmlFor="torrent-dht">{t("settings.torrents.dht")}</Label>
              <p className="text-xs text-muted-foreground">{t("settings.torrents.dhtHint")}</p>
            </div>
            <Switch id="torrent-dht" checked={s.dht} onCheckedChange={(dht) => set({ dht })} />
          </div>
          <div className="flex items-center justify-between gap-4">
            <div>
              <Label htmlFor="torrent-upnp">{t("settings.torrents.upnp")}</Label>
              <p className="text-xs text-muted-foreground">{t("settings.torrents.upnpHint")}</p>
            </div>
            <Switch id="torrent-upnp" checked={s.upnp} onCheckedChange={(upnp) => set({ upnp })} />
          </div>
          <p className="text-xs text-muted-foreground">{t("settings.torrents.noProxy")}</p>
          <p className="text-xs text-muted-foreground" role={engine?.restart_needed ? "status" : undefined}>
            {engine?.restart_needed ? t("settings.torrents.restartNeeded") : t("settings.torrents.restartNote")}
          </p>
        </div>
      </div>

      {handler && handler.mode !== "none" && (
        <div className="space-y-4">
          <h3 className="text-sm font-medium flex items-center gap-2">
            <Link2 className="h-4 w-4" />
            {t("settings.torrents.handlerTitle")}
          </h3>
          <div className="pl-6 space-y-2">
            {handler.mode === "store" ? (
              <>
                <p className="text-xs text-muted-foreground">
                  {handler.magnet && handler.torrent_file ? t("settings.torrents.handlerOn") : t("settings.torrents.handlerStore")}
                </p>
                <Button size="sm" variant="outline" onClick={() => void openDefaultApps()}>
                  <ExternalLink className="me-1.5 h-3.5 w-3.5" />
                  {t("settings.torrents.handlerOpenSettings")}
                </Button>
              </>
            ) : (
              <>
                <div className="flex items-center justify-between gap-4">
                  <Label htmlFor="torrent-handler">
                    {handler.mode === "linux" ? t("settings.torrents.handlerMagnetOnly") : t("settings.torrents.handler")}
                  </Label>
                  <Switch id="torrent-handler" checked={handlerOn} disabled={busy} onCheckedChange={toggleHandler} />
                </div>
                <p className="text-xs text-muted-foreground">
                  {handlerOn
                    ? t("settings.torrents.handlerOn")
                    : t("settings.torrents.handlerHint")}
                </p>
                {handlerPartial && (
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="inline-flex items-center gap-1 text-xs text-warning">
                      <AlertTriangle className="h-3.5 w-3.5" aria-hidden />
                      {handler.torrent_file ? t("settings.torrents.handlerOtherMagnet") : t("settings.torrents.handlerOtherTorrent")}
                    </span>
                    <Button size="sm" variant="outline" className="h-7" onClick={() => void openDefaultApps()}>
                      <ExternalLink className="me-1.5 h-3.5 w-3.5" />
                      {t("settings.torrents.handlerOpenSettings")}
                    </Button>
                  </div>
                )}
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
