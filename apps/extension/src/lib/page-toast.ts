/**
 * In-page toasts: small cards in the page's top-right corner that say what
 * the extension just sent to FDownly. Drawn in a closed shadow root so the
 * page's CSS can't restyle them, in the app's palette (ink #13293D, amber for
 * the brand mark and timer, teal for video, red for errors), light or dark
 * with the system theme.
 *
 * Built with DOM calls, not innerHTML, to pass Firefox add-on validation.
 */

import { placeHost, shieldPlayer } from './fullscreen';

export type ToastKind = 'sent' | 'video' | 'error';

const MAX_VISIBLE = 3;
const DURATION_MS: Record<ToastKind, number> = { sent: 3500, video: 3500, error: 6000 };

const CSS = `
:host{all:initial}
*,*::before,*::after{box-sizing:border-box;margin:0;padding:0}
.stack{position:fixed;top:16px;right:16px;z-index:2147483647;width:340px;max-width:calc(100vw - 32px);display:flex;flex-direction:column;gap:8px;pointer-events:none;font-family:'Geist Variable',system-ui,-apple-system,'Segoe UI',Roboto,Helvetica,Arial,sans-serif;
  --bg:#fff;--fg:#172430;--muted:#57636f;--border:#d9dee4;--track:#e6eaee;--hover:#eef1f4;--shadow:0 10px 28px rgba(19,41,61,.14),0 2px 6px rgba(19,41,61,.06);
  --mark-ring:transparent;--teal-bg:#ddefec;--teal:#1a6b60;--red-bg:#f8e3e1;--red:#b42318}
@media (prefers-color-scheme:dark){.stack{
  --bg:#1c252e;--fg:#e5eaf0;--muted:#98a4b0;--border:#303c48;--track:#2a3541;--hover:#26313c;--shadow:0 10px 28px rgba(4,14,26,.5);
  --mark-ring:rgba(255,255,255,.14);--teal-bg:#173530;--teal:#5cc2b2;--red-bg:#3d1f1c;--red:#f0756a}}
.toast{position:relative;overflow:hidden;display:flex;gap:12px;align-items:flex-start;padding:12px 10px 14px 12px;background:var(--bg);color:var(--fg);border:1px solid var(--border);border-radius:10px;box-shadow:var(--shadow);pointer-events:auto;
  opacity:0;transform:translateY(-8px);transition:opacity .2s ease,transform .25s cubic-bezier(.16,1,.3,1)}
.toast.in{opacity:1;transform:none}
.toast.out{opacity:0;transform:translateY(-8px);transition-duration:.18s}
.tile{flex:none;width:32px;height:32px;border-radius:8px;display:flex;align-items:center;justify-content:center}
.tile svg{width:18px;height:18px}
.sent .tile{background:#13293d;color:#e8a33d;box-shadow:inset 0 0 0 1px var(--mark-ring)}
.video .tile{background:var(--teal-bg);color:var(--teal)}
.error .tile{background:var(--red-bg);color:var(--red)}
.body{flex:1;min-width:0;padding-top:1px}
.title{font-size:13px;font-weight:600;line-height:1.35}
.msg{font-size:12px;line-height:1.4;color:var(--muted);overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.error .msg{white-space:normal;display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical}
.close{flex:none;width:24px;height:24px;border:0;border-radius:6px;background:transparent;color:var(--muted);display:flex;align-items:center;justify-content:center;cursor:pointer;transition:background .12s,color .12s}
.close:hover{background:var(--hover);color:var(--fg)}
.close:focus-visible{outline:2px solid var(--fg);outline-offset:1px}
.close svg{width:14px;height:14px}
.timer{position:absolute;left:0;right:0;bottom:0;height:2px;background:var(--track)}
.bar{height:100%;width:100%;background:#e8a33d;transform-origin:left;animation:fd-timer linear forwards}
.error .bar{background:var(--red)}
.toast:hover .bar,.toast:focus-within .bar{animation-play-state:paused}
@keyframes fd-timer{from{transform:scaleX(1)}to{transform:scaleX(0)}}
@media (prefers-reduced-motion:reduce){.toast,.toast.out{transition:none}}
`;

/** Stroke icons in the app's style (24px grid, 2px rounded strokes). */
const ICONS: Record<ToastKind | 'close', Array<[string, Record<string, string>]>> = {
  sent: [
    ['path', { d: 'M12 4v11' }],
    ['path', { d: 'M7.5 10.5 12 15l4.5-4.5' }],
    ['path', { d: 'M5 20h14' }],
  ],
  video: [
    ['rect', { x: '3', y: '5', width: '18', height: '14', rx: '3' }],
    ['path', { d: 'M10 9.5v5l4.5-2.5z' }],
  ],
  error: [
    ['circle', { cx: '12', cy: '12', r: '9' }],
    ['path', { d: 'M12 7.5v5.5' }],
    ['path', { d: 'M12 16.5h.01' }],
  ],
  close: [['path', { d: 'M6 6l12 12M18 6 6 18' }]],
};

function icon(name: keyof typeof ICONS): SVGSVGElement {
  const ns = 'http://www.w3.org/2000/svg';
  const svg = document.createElementNS(ns, 'svg');
  for (const [k, v] of Object.entries({
    viewBox: '0 0 24 24',
    fill: 'none',
    stroke: 'currentColor',
    'stroke-width': '2',
    'stroke-linecap': 'round',
    'stroke-linejoin': 'round',
    'aria-hidden': 'true',
  })) svg.setAttribute(k, v);
  for (const [tag, attrs] of ICONS[name]) {
    const el = document.createElementNS(ns, tag);
    for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
    svg.appendChild(el);
  }
  return svg;
}

function el(tag: string, className: string, text?: string): HTMLElement {
  const node = document.createElement(tag);
  node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

let stack: HTMLElement | null = null;
let host: HTMLElement | null = null;

function ensureStack(): HTMLElement {
  if (stack?.isConnected) return stack;
  host = document.createElement('fdownly-toasts');
  host.style.cssText = 'all:initial;position:fixed;z-index:2147483647';
  const shadow = host.attachShadow({ mode: 'closed' });
  const style = document.createElement('style');
  style.textContent = CSS;
  stack = el('div', 'stack');
  stack.setAttribute('role', 'region');
  stack.setAttribute('aria-label', 'FDownly notifications');
  shadow.append(style, stack);
  shieldPlayer(host);
  document.documentElement.appendChild(host);
  return stack;
}

function dismiss(toast: HTMLElement) {
  if (toast.classList.contains('out')) return;
  toast.classList.add('out');
  toast.classList.remove('in');
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  setTimeout(() => toast.remove(), reduced ? 0 : 200);
}

/**
 * Show a toast. Newest goes on top; past three, the oldest leaves.
 * `overFullscreen`: the answer to a click on a button shown in fullscreen;
 * other toasts stay behind the video.
 */
export function showPageToast(kind: ToastKind, title: string, message: string, overFullscreen = false) {
  const root = ensureStack();
  // After fullscreen, the next toast brings the stack back to the page.
  if (host && (overFullscreen || !document.fullscreenElement)) placeHost(host);

  const toast = el('div', `toast ${kind}`);
  toast.setAttribute('role', kind === 'error' ? 'alert' : 'status');

  const tile = el('div', 'tile');
  tile.appendChild(icon(kind));

  const body = el('div', 'body');
  const msg = el('div', 'msg', message);
  msg.title = message;
  body.append(el('div', 'title', title), msg);

  const close = el('button', 'close') as HTMLButtonElement;
  close.type = 'button';
  close.setAttribute('aria-label', 'Dismiss');
  close.appendChild(icon('close'));
  close.addEventListener('click', () => dismiss(toast));

  // The bar's animation is the timer: it pauses while the pointer or focus
  // is on the toast, and the toast leaves when it runs out.
  const timer = el('div', 'timer');
  const bar = el('div', 'bar');
  bar.style.animationDuration = `${DURATION_MS[kind]}ms`;
  bar.addEventListener('animationend', () => dismiss(toast), { once: true });
  timer.appendChild(bar);

  toast.append(tile, body, close, timer);
  root.prepend(toast);

  const live = Array.from(root.children).filter((c) => !c.classList.contains('out'));
  for (const old of live.slice(MAX_VISIBLE)) dismiss(old as HTMLElement);

  requestAnimationFrame(() => requestAnimationFrame(() => toast.classList.add('in')));
}
