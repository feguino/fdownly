import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { HISTORY_SECONDS, speedHistory } from "@/lib/speed-history";
import { formatSpeed } from "@/lib/utils";
import type { DetailedDownload } from "@/components/downloads/detailed/DetailedCells";

/** Room above the fastest second, so the line does not touch the top. */
const HEADROOM = 1.15;

/** Sum simultaneous samples, aligning each history at the newest second. */
export function SpeedGraph({ downloads }: { downloads: DetailedDownload[] }) {
  const { t } = useTranslation();
  // The clock moves the graph, not progress events: a stalled download has none.
  const [now, setNow] = useState(() => performance.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(performance.now()), 1000);
    return () => clearInterval(timer);
  }, []);

  const points: number[] = [];
  let speed = 0;
  for (const d of downloads) {
    const history = speedHistory(d.id, now);
    for (let i = 0; i < history.length; i++) {
      points[i] = (points[i] ?? 0) + history[history.length - 1 - i];
    }
    // Streams report a lifetime average, so use their last three samples.
    const isStream = !!d.live || /\.(m3u8|mpd)(\?|$)/i.test(d.url);
    const recent = history.slice(-3);
    speed += isStream && recent.length ? recent.reduce((sum, p) => sum + p, 0) / recent.length : d.speed ?? 0;
  }
  points.reverse();

  const top = Math.max(1, ...points) * HEADROOM;
  const x = (i: number) => 100 - ((points.length - 1 - i) / HISTORY_SECONDS) * 100;
  const y = (p: number) => 100 - (p / top) * 100;
  const line = points.map((p, i) => `${x(i).toFixed(2)},${y(p).toFixed(2)}`).join(" L");

  return (
    <section>
      <div className="flex items-baseline justify-between gap-2">
        <h3 className="text-xs font-semibold">{t("inspector.speedGraph.title")}</h3>
        <span className="text-muted-foreground">{t("inspector.speedGraph.window")}</span>
      </div>
      <p className="mt-1 text-sm font-medium tabular-nums">{formatSpeed(speed)}</p>
      {/* Time runs left to right in every language. */}
      <div dir="ltr" className="mt-2">
        <div className="relative me-1 h-20" role="img" aria-label={`${t("inspector.speedGraph.title")}, ${t("inspector.speedGraph.window")}`}>
          <svg data-chart="speed-history" className="h-full w-full overflow-visible text-flow" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden>
            <defs>
              <linearGradient id="speed-graph-fill" x1="0" y1="0" x2="0" y2="100" gradientUnits="userSpaceOnUse">
                <stop offset="0" stopColor="currentColor" stopOpacity="0.4" />
                <stop offset="1" stopColor="currentColor" stopOpacity="0.05" />
              </linearGradient>
            </defs>
            {[10, 50, 90].map((at) => (
              <line key={at} x1="0" x2="100" y1={at} y2={at} className="stroke-border" strokeDasharray="3 3" vectorEffect="non-scaling-stroke" />
            ))}
            {points.length > 1 && (
              <>
                <path d={`M${x(0)},100 L${line} L100,100 Z`} fill="url(#speed-graph-fill)" />
                <path d={`M${line}`} fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round" vectorEffect="non-scaling-stroke" />
              </>
            )}
          </svg>
          {points.length > 0 && (
            <span
              className="absolute left-full h-2 w-2 -translate-x-1/2 -translate-y-1/2 rounded-full bg-flow"
              style={{ top: `${y(points[points.length - 1])}%` }}
              aria-hidden
            />
          )}
        </div>
        <div className="mt-1.5 flex justify-between text-muted-foreground">
          <span dir="auto">{t("inspector.speedGraph.start")}</span>
          <span dir="auto">{t("inspector.speedGraph.now")}</span>
        </div>
      </div>
    </section>
  );
}
