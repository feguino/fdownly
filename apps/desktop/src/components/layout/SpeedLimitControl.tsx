import { useState } from "react";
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
  const limit = useSettingsStore((s) => s.settings.global_speed_limit);
  const [open, setOpen] = useState(false);
  const [value, setValue] = useState("");

  const onOpenChange = (next: boolean) => {
    if (next) setValue(limit ? String(Math.round(limit / KB)) : "");
    setOpen(next);
  };

  const apply = (kb: number) => {
    const clean = Math.min(MAX_KB, Math.max(0, Math.floor(kb) || 0));
    useSettingsStore.getState().updateSettings({ global_speed_limit: clean > 0 ? clean * KB : null });
    setOpen(false);
  };

  return (
    <Popover open={open} onOpenChange={onOpenChange}>
      <PopoverTrigger asChild>
        <button type="button" className={className} title={t("statusBar.limitHint")}>
          <Gauge className="h-3.5 w-3.5" aria-hidden />
          {limit ? t("statusBar.limit", { speed: formatSpeed(limit) }) : t("statusBar.noLimit")}
        </button>
      </PopoverTrigger>
      <PopoverContent align="end" side="top" className="w-72 space-y-3 p-3">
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
