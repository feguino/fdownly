/**
 * Polite screen-reader announcements at a controlled rate (design.md §15):
 * at most one message per second; a burst is summarised instead of read out.
 */

const MIN_INTERVAL_MS = 1000;
let region: HTMLElement | null = null;
let pending: string[] = [];
let timer: ReturnType<typeof setTimeout> | null = null;
let lastAt = 0;
let summarize: (n: number) => string = (n) => `${n} updates`;

/** Called once by <LiveAnnouncer/>. */
export function registerAnnouncer(el: HTMLElement | null, summary?: (n: number) => string) {
  region = el;
  if (summary) summarize = summary;
}

function flush() {
  timer = null;
  if (!region || pending.length === 0) return;
  const text = pending.length <= 2 ? pending.join(". ") : summarize(pending.length);
  pending = [];
  lastAt = Date.now();
  // Clearing first makes repeated identical messages announce again.
  region.textContent = "";
  const el = region;
  requestAnimationFrame(() => {
    el.textContent = text;
  });
}

export function announce(message: string) {
  pending.push(message);
  if (timer) return;
  const wait = Math.max(0, MIN_INTERVAL_MS - (Date.now() - lastAt));
  timer = setTimeout(flush, wait);
}
