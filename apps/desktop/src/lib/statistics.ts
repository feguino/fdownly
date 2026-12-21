import type { SiteStatistics, Statistics } from "@/types";

/** Days shown in the Statistics window; null = everything. */
export type Range = 7 | 30 | 365 | null;

export interface Bar {
  /** First day the bar stands for. */
  from: Date;
  bytes: number;
}

/** "2026-12-20" is a local day, which `new Date(text)` reads as UTC. */
const localDay = (day: string) => {
  const [y, m, d] = day.split("-").map(Number);
  return new Date(y, m - 1, d);
};

export const byMonth = (range: Range) => range === null || range > 31;

/** One bar per day, or per month for a long range. Quiet ones are there too. */
export function bars(days: Statistics["days"], range: Range, today = new Date()): Bar[] {
  const monthly = byMonth(range);
  const start = (d: Date) => new Date(d.getFullYear(), d.getMonth(), monthly ? 1 : d.getDate());
  const next = (d: Date) => new Date(d.getFullYear(), d.getMonth() + (monthly ? 1 : 0), d.getDate() + (monthly ? 0 : 1));
  const bytes = new Map<number, number>();
  for (const { day, bytes: n } of days) {
    const key = start(localDay(day)).getTime();
    bytes.set(key, (bytes.get(key) ?? 0) + n);
  }
  const last = start(today);
  let first: Date;
  if (range === null) {
    // Never a single lonely bar: half a year at least.
    const halfYear = new Date(last.getFullYear(), last.getMonth() - 5, 1);
    const oldest = days.length ? start(localDay(days[0].day)) : last;
    first = oldest < halfYear ? oldest : halfYear;
  } else {
    first = start(new Date(today.getFullYear(), today.getMonth(), today.getDate() - range + 1));
  }
  const out: Bar[] = [];
  for (let d = first; d <= last; d = next(d)) out.push({ from: d, bytes: bytes.get(d.getTime()) ?? 0 });
  return out;
}

/** Bytes per second while a download was receiving; null when too short to say. */
export function averageSpeed(bytes: number, busyMs: number): number | null {
  return busyMs >= 500 ? (bytes / busyMs) * 1000 : null;
}

export function totals(sites: SiteStatistics[]) {
  const sum = (key: "bytes" | "completed" | "failed" | "busy_ms") => sites.reduce((n, s) => n + s[key], 0);
  const completed = sum("completed");
  return {
    bytes: sum("bytes"),
    completed,
    ended: completed + sum("failed"),
    speed: averageSpeed(sum("bytes"), sum("busy_ms")),
    peak: Math.max(0, ...sites.map((s) => s.peak_speed)),
  };
}
