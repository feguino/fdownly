import { invoke } from "@tauri-apps/api/core";
import { isTauri } from "@/lib/app-actions";
import { toast } from "sonner";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Gauge } from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { useSettingsStore } from "@/stores/settings";
import { formatSpeed } from "@/lib/utils";

const KB = 1024;
const PRESETS = [512, 1024, 5 * 1024, 10 * 1024];
/** 1 TB/s in KB/s: far above any real limit, and still an exact integer in bytes. */
const MAX_KB = 1024 ** 3;

/** Status bar: shows the global speed limit and changes it in place. */
export function SpeedLimitControl({ className }: { className?: string }) {
  const { t } = useTranslation();
  const saved = useSettingsStore((s) => s.settings.global_speed_limit);
  const [duration, setDuration] = useState(0);
  const [temporary, setTemporary] = useState<{ limit: number; until: number } | null>(null);
  const limit = temporary ? temporary.limit : saved;
  useEffect(() => setTemporary(null), [saved]);
  useEffect(() => {
    if (!temporary) return;
    const timer = setInterval(() => {
      if (Date.now() >= temporary.until) setTemporary(null);
    }, 1000);
    return () => clearInterval(timer);
  }, [temporary]);
  const [open, setOpen] = useState(false);
  const [value, setValue] = useState("");

  const onOpenChange = (next: boolean) => {
    if (next) setDuration(0);
    if (next) setValue(limit ? String(Math.round(limit / KB)) : "");
    setOpen(next);
  };

  const apply = async (kb: number, minutes = duration) => {
    const clean = Math.min(MAX_KB, Math.max(0, Math.floor(kb) || 0));
    try {
      if (isTauri()) await invoke("temporary_speed", { limit: clean * KB, minutes });
      setTemporary(minutes ? { limit: clean * KB, until: Date.now() + minutes * 60000 } : null);
      if (!minutes) useSettingsStore.getState().updateSettings({ global_speed_limit: clean * KB || null });
    } catch (error) {
      toast.error(String(error));
      return;
    }
    setOpen(false);
  };

  return (
    <Popover open={open} onOpenChange={onOpenChange}>
      <PopoverTrigger asChild>
        <button type="button" className={className} title={t("statusBar.limitHint")}>
          {temporary && <span>Until {new Date(temporary.until).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}</span>}
          <Gauge className="h-3.5 w-3.5" aria-hidden />
          {limit ? t("statusBar.limit", { speed: formatSpeed(limit) }) : t("statusBar.noLimit")}
        </button>
      </PopoverTrigger>
      <PopoverContent align="end" side="top" className="w-72 space-y-3 p-3">
        <div className="flex items-center justify-between">
          <Label htmlFor="limit-duration">Duration</Label>
          <select id="limit-duration" className="bg-background text-xs" value={duration}
            onChange={(e) => setDuration(Number(e.target.value))}>
            <option value={0}>Until changed</option>
            {[15, 30, 60].map((n) => <option key={n} value={n}>{n} min</option>)}
          </select>
        </div>
        {temporary && <Button size="sm" variant="outline" onClick={() => apply((saved ?? 0) / KB, 0)}>
          Restore saved limit
        </Button>}
        <form
          className="space-y-1.5"
          onSubmit={(e) => {
            e.preventDefault();
            apply(Number(value));
          }}
        >
          <Label htmlFor="status-speed-limit" className="text-xs">{t("statusBar.limitTitle")}</Label>
          <div className="flex items-center gap-2">
            <Input
              id="status-speed-limit"
              type="number"
              min={0}
              max={MAX_KB}
              step={1}
              placeholder="0"
              autoFocus
              value={value}
              onChange={(e) => setValue(e.target.value)}
              className="h-8 flex-1"
            />
            <span className="text-xs text-muted-foreground">KB/s</span>
            <Button type="submit" size="sm" className="h-8">{t("statusBar.limitApply")}</Button>
          </div>
        </form>
        <div className="flex flex-wrap gap-1.5">
          <Button
            variant={limit ? "outline" : "secondary"}
            size="sm"
            className="h-7 px-2 text-xs"
            aria-pressed={!limit}
            onClick={() => apply(0)}
          >
            {t("statusBar.unlimited")}
          </Button>
          {PRESETS.map((kb) => (
            <Button
              key={kb}
              variant={limit === kb * KB ? "secondary" : "outline"}
              size="sm"
              className="h-7 px-2 text-xs"
              aria-pressed={limit === kb * KB}
              onClick={() => apply(kb)}
            >
              {formatSpeed(kb * KB)}
            </Button>
          ))}
        </div>
        <p className="text-xs text-muted-foreground">{t("statusBar.limitScope")}</p>
      </PopoverContent>
    </Popover>
  );
}
