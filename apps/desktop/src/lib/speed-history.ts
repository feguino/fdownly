/**
 * How fast each running download went during the last minute, second by second.
 *
 * Measured from the bytes that arrived: the reported speed of a normal download
 * is smoothed, and that of a stream is its average since the start. Nothing
 * subscribes to this, so it is not a store; the graph reads it once a second.
 */

export const HISTORY_SECONDS = 60;
/** The newest second shown ended this long ago, so that its last progress event is in. */
const SETTLE_MS = 1200;
/** Bytes reported after a longer silence arrived at its end, not throughout. */
const MAX_SPREAD_MS = 2000;

interface History {
  /** The first full second that was measured. */
  first: number;
  /** Bytes per second of the clock. */
  seconds: Map<number, number>;
  last: { time: number; downloaded: number } | null;
}

const histories = new Map<string, History>();

/**
 * Take in a progress event. `torrentSpeed` is for torrents, whose speed is live
 * but whose progress moves a piece at a time.
 */
export function recordSpeed(id: string, downloaded: number, torrentSpeed?: number, now = performance.now()) {
  let h = histories.get(id);
  if (!h) {
    h = { first: Math.ceil(now / 1000), seconds: new Map(), last: null };
    histories.set(id, h);
  }
  const last = h.last;
  h.last = { time: now, downloaded };
  // What was there at the start, or before a pause, did not arrive just now.
  if (!last || now <= last.time) return;

  const span = Math.min(now - last.time, MAX_SPREAD_MS);
  // A retry takes back what it will fetch again.
  const bytes = torrentSpeed !== undefined ? (torrentSpeed * span) / 1000 : Math.max(0, downloaded - last.downloaded);
  const from = now - span;
  for (let s = Math.floor(from / 1000); s * 1000 < now; s++) {
    const overlap = Math.min(now, (s + 1) * 1000) - Math.max(from, s * 1000);
    h.seconds.set(s, (h.seconds.get(s) ?? 0) + (bytes * overlap) / span);
  }
  const oldest = Math.floor(now / 1000) - HISTORY_SECONDS - 5;
  for (const s of h.seconds.keys()) if (s < oldest) h.seconds.delete(s);
}

/** The transfer stopped: the next event is a new starting point. */
export function pauseSpeedHistory(id: string) {
  const h = histories.get(id);
  if (h) h.last = null;
}

export function forgetSpeedHistory(id: string) {
  histories.delete(id);
}

/** Bytes per second, oldest first and ending now. Shorter than a minute when less was measured. */
export function speedHistory(id: string, now = performance.now()): number[] {
  const h = histories.get(id);
  if (!h) return [];
  const end = Math.floor((now - SETTLE_MS) / 1000) - 1;
  const points: number[] = [];
  for (let s = Math.max(h.first, end - HISTORY_SECONDS); s <= end; s++) points.push(h.seconds.get(s) ?? 0);
  return points;
}
