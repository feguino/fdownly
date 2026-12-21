import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { ChartColumn, XCircle } from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { isTauri } from "@/lib/app-actions";
import { averageSpeed, bars, byMonth, totals, type Bar, type Range } from "@/lib/statistics";
import { formatBytes, formatSpeed } from "@/lib/utils";
import { useSettingsStore } from "@/stores/settings";
import { useUIStore } from "@/stores/ui";
import type { Statistics } from "@/types";

const RANGES: Range[] = [7, 30, 365, null];
const REFRESH_MS = 5000;
const NOTHING: Statistics = { days: [], sites: [] };

function Tile({ label, value, hint }: { label: string; value: string; hint?: string }) {
  return (
    <div className="min-w-0 rounded-md border px-3 py-2.5">
      <p className="truncate text-xs text-muted-foreground">{label}</p>
      <p className="break-words text-lg font-semibold leading-tight">{value}</p>
      <p className="truncate text-xs text-muted-foreground">{hint ?? "\u00a0"}</p>
    </div>
  );
}

/** Bytes per day or month: one measure, so one colour and no legend. */
function Chart({ data, monthly }: { data: Bar[]; monthly: boolean }) {
  const { t, i18n } = useTranslation();
  const [active, setActive] = useState<number | null>(null);
  const top = Math.max(...data.map((b) => b.bytes));
  const { long, short } = useMemo(() => {
    const make = (options: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(i18n.language, options);
    return monthly
      ? { long: make({ month: "long", year: "numeric" }), short: make({ month: "short" }) }
      : { long: make({ weekday: "long", day: "numeric", month: "long" }), short: make({ day: "numeric", month: "short" }) };
  }, [i18n.language, monthly]);
  // At most about seven dates fit under the bars.
  const every = Math.ceil(data.length / 7);
  const shown = active === null ? undefined : data[active];

  return (
    <figure className="space-y-1">
      <figcaption className="flex items-baseline justify-between gap-2 text-xs text-muted-foreground">
        <span>{t(monthly ? "statistics.perMonth" : "statistics.perDay")}</span>
        <span className="tabular-nums">{formatBytes(top, 1)}</span>
      </figcaption>
      {/* Time runs left to right in every language. The table below is for screen readers. */}
      <div dir="ltr" className="relative" onPointerLeave={() => setActive(null)} aria-hidden>
        <div className="flex h-32 items-stretch gap-[2px] border-b border-t border-t-border/50">
          {data.map((bar, i) => (
            // The whole column answers the pointer, not only the bar.
            <div key={bar.from.getTime()} className="flex min-w-0 flex-1 items-end justify-center" onPointerEnter={() => setActive(i)}>
              <div
                className={`w-full max-w-8 rounded-t bg-primary transition-opacity ${active !== null && active !== i ? "opacity-50" : ""}`}
                style={{ height: bar.bytes ? `max(2px, ${(bar.bytes / top) * 100}%)` : 0 }}
              />
            </div>
          ))}
        </div>
        {shown && active !== null && (
          <div
            className="pointer-events-none absolute top-1 z-10 flex gap-2 -translate-x-1/2 whitespace-nowrap rounded-md border bg-popover px-2 py-1 text-xs text-popover-foreground shadow-md"
            style={{ left: `clamp(7rem, ${((active + 0.5) / data.length) * 100}%, calc(100% - 7rem))` }}
          >
            <bdi className="font-medium tabular-nums">{formatBytes(shown.bytes)}</bdi>
            <bdi className="text-muted-foreground">{long.format(shown.from)}</bdi>
          </div>
        )}
        <div className="flex gap-[2px] pt-1 text-[11px] text-muted-foreground">
          {data.map((bar, i) => (
            <span key={bar.from.getTime()} className="flex h-4 min-w-0 flex-1 justify-center">
              {(data.length - 1 - i) % every === 0 && <span className="whitespace-nowrap">{short.format(bar.from)}</span>}
            </span>
          ))}
        </div>
      </div>
      <table className="sr-only">
        <tbody>
          {data.filter((b) => b.bytes > 0).map((b) => (
            <tr key={b.from.getTime()}>
              <th scope="row">{long.format(b.from)}</th>
              <td>{formatBytes(b.bytes)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </figure>
  );
}

/** How much was downloaded, how fast, from which sites and how reliably. */
export function StatisticsDialog() {
  const { t, i18n } = useTranslation();
  const open = useUIStore((s) => s.showStatisticsDialog);
  const setOpen = useUIStore((s) => s.setShowStatisticsDialog);
  const openConfirmDialog = useUIStore((s) => s.openConfirmDialog);
  const keep = useSettingsStore((s) => s.settings.keep_statistics ?? true);
  const updateSettings = useSettingsStore((s) => s.updateSettings);
  const [range, setRange] = useState<Range>(30);
  const [data, setData] = useState<{ range: Range; statistics: Statistics } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [reload, setReload] = useState(0);

  useEffect(() => {
    if (!open || !isTauri()) return;
    let cancelled = false;
    const load = () =>
      invoke<Statistics>("get_statistics", { days: range })
        .then((statistics) => {
          if (cancelled) return;
          setData({ range, statistics });
          setError(null);
        })
        .catch((e) => !cancelled && setError(String(e)));
    void load();
    const timer = setInterval(load, REFRESH_MS);
    return () => {
      cancelled = true;
      clearInterval(timer);
    };
  }, [open, range, reload]);

  // What is on screen stays until the new range is there.
  const { days, sites } = data?.statistics ?? NOTHING;
  const shownRange = data ? data.range : range;
  const all = useMemo(() => totals(sites), [sites]);
  const chart = useMemo(() => bars(days, shownRange), [days, shownRange]);
  const percent = new Intl.NumberFormat(i18n.language, { style: "percent", maximumFractionDigits: 0 });
  const speed = (value: number | null) => (value === null ? "–" : formatSpeed(Math.round(value)));
  const finished = (completed: number, ended: number) => t("statistics.ofEnded", { completed, ended });

  const clear = () =>
    openConfirmDialog({
      title: t("statistics.clearTitle"),
      description: t("statistics.clearDesc"),
      confirmLabel: t("common.clear"),
      variant: "destructive",
      onConfirm: () => {
        invoke("clear_statistics")
          .then(() => setReload((n) => n + 1))
          .catch((e) => toast.error(String(e)));
      },
    });

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent className="flex max-h-[88vh] flex-col gap-0 overflow-hidden p-0 sm:max-w-[640px]">
        <DialogHeader className="shrink-0 flex-row items-center gap-3 space-y-0 border-b px-6 py-4">
          <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-md bg-primary/10 text-primary">
            <ChartColumn className="h-4 w-4" />
          </div>
          <div className="min-w-0 text-start">
            <DialogTitle className="text-base">{t("statistics.title")}</DialogTitle>
            <DialogDescription className="mt-0.5 text-xs">{t("statistics.desc")}</DialogDescription>
          </div>
        </DialogHeader>

        <div className="min-h-0 flex-1 space-y-4 overflow-y-auto px-6 py-4">
          <ToggleGroup
            type="single"
            dir={i18n.dir()}
            size="sm"
            className="justify-start"
            aria-label={t("statistics.range")}
            value={String(range)}
            onValueChange={(v) => v && setRange(v === "null" ? null : (Number(v) as Range))}
          >
            {RANGES.map((r) => (
              <ToggleGroupItem key={String(r)} value={String(r)}>
                {r === null ? t("statistics.all") : r === 365 ? t("statistics.year") : t("statistics.lastDays", { days: r })}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>

          {error && (
            <div className="flex items-start gap-2 rounded-md border border-destructive/40 bg-destructive/5 p-3 text-sm" role="alert">
              <XCircle className="mt-0.5 h-4 w-4 shrink-0 text-destructive" />
              <span className="min-w-0 break-words">{error}</span>
            </div>
          )}

          {sites.length === 0 ? (
            <p className="py-12 text-center text-sm text-muted-foreground">
              {data && t(keep ? "statistics.empty" : "statistics.emptyOff")}
            </p>
          ) : (
            <>
              <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                <Tile label={t("statistics.downloaded")} value={formatBytes(all.bytes, 1)} />
                <Tile label={t("statistics.averageSpeed")} value={speed(all.speed)} hint={t("statistics.perDownload")} />
                <Tile label={t("statistics.fastest")} value={speed(all.peak || null)} hint={t("statistics.perDownload")} />
                <Tile
                  label={t("statistics.finished")}
                  value={all.ended ? percent.format(all.completed / all.ended) : "–"}
                  hint={all.ended ? finished(all.completed, all.ended) : undefined}
                />
              </div>
              <Chart data={chart} monthly={byMonth(shownRange)} />
              <div className="rounded-md border">
                <table className="w-full text-sm">
                  <thead className="text-xs text-muted-foreground">
                    <tr className="border-b [&>th]:px-3 [&>th]:py-2 [&>th]:font-medium">
                      <th scope="col" className="text-start">{t("statistics.site")}</th>
                      <th scope="col" className="text-end">{t("statistics.downloaded")}</th>
                      <th scope="col" className="hidden text-end sm:table-cell">{t("statistics.averageSpeed")}</th>
                      <th scope="col" className="text-end">{t("statistics.finished")}</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y">
                    {sites.map((s) => (
                      <tr key={s.site} className="[&>td]:whitespace-nowrap [&>td]:px-3 [&>td]:py-1.5 [&>td]:text-end [&>td]:tabular-nums">
                        <th scope="row" className="w-2/5 max-w-0 truncate px-3 py-1.5 text-start font-normal" title={s.site}>
                          {s.site}
                        </th>
                        <td>{formatBytes(s.bytes, 1)}</td>
                        <td className="hidden sm:table-cell">{speed(averageSpeed(s.bytes, s.busy_ms))}</td>
                        <td>{s.completed + s.failed ? finished(s.completed, s.completed + s.failed) : "–"}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </>
          )}
        </div>

        <DialogFooter className="shrink-0 flex-row items-center justify-between gap-2 border-t px-6 py-3 sm:justify-between">
          <div className="flex items-center gap-2">
            <Switch id="keep-statistics" checked={keep} onCheckedChange={(on) => updateSettings({ keep_statistics: on })} />
            <Label htmlFor="keep-statistics" className="cursor-pointer font-normal">{t("statistics.keep")}</Label>
          </div>
          <Button variant="ghost" size="sm" onClick={clear} disabled={sites.length === 0}>{t("statistics.clear")}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
