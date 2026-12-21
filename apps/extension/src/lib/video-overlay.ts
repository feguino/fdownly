/**
 * Video Overlay — IDM-style download button on detected videos.
 *
 * Design: A single compact pill button at the top-right of the video.
 * Click → downloads best quality (single variant) OR opens quality picker (multi).
 * Shown only while the mouse moves over the video (lib/hover-reveal.ts).
 *
 * ISOLATION: Each overlay lives inside a closed Shadow DOM so host-page
 * CSS cannot interfere (Pornhub, Aparat, etc.).
 *
 * Uses `position: fixed` on `<html>`, tracks video via getBoundingClientRect().
 */

import { buttonAllowed, placeHost, shieldPlayer } from './fullscreen';
import { HoverReveal } from './hover-reveal';
import { LANGUAGES, language } from './language';
import type { DetectedMedia, MediaVariant, MediaDownloadRequest } from './media-types';
import { brandMark, pageIcon } from './page-icons';
import { formatLabel, t } from './page-text';

const OVERLAY_ATTR = 'data-fdownly-overlay-id';
const Z = 2147483647;
const dismissed = new Set<string>();

// ============================================================================
// Styles (inside Shadow DOM — fully isolated from host page)
// ============================================================================

export function shadowCSS(): string {
  return `
:host{all:initial;position:fixed;z-index:${Z};display:block;pointer-events:none}
*,*::before,*::after{box-sizing:border-box;margin:0;padding:0}

/* Main pill button. The font is set here: the host's inline all:initial beats :host. */
.pill{font-family:'Geist Variable',system-ui,-apple-system,'Segoe UI',Roboto,Helvetica,Arial,sans-serif;display:inline-flex;align-items:center;gap:6px;height:32px;padding-block:0;padding-inline:8px 12px;background:rgba(28,37,46,.94);color:#e5eaf0;font-size:12px;font-weight:600;border:1px solid rgba(229,234,240,.14);border-radius:8px;cursor:pointer;pointer-events:auto;white-space:nowrap;backdrop-filter:blur(12px);-webkit-backdrop-filter:blur(12px);box-shadow:0 2px 12px rgba(4,14,26,.45);opacity:0;transform:translateY(-4px) scale(.96);transition:opacity .25s ease,transform .25s ease,background .15s,border-color .15s;position:relative;user-select:none}
.pill.show{opacity:1;transform:translateY(0) scale(1)}
.pill:not(.show),.pill:not(.show) *{pointer-events:none!important}
.pill:hover{background:rgba(42,58,74,.97);border-color:rgba(214,228,240,.35)}
.pill.hide{display:none}

/* Favicon / logo */
.logo{width:18px;height:18px;border-radius:4px;flex-shrink:0;background:#13293d;display:flex;align-items:center;justify-content:center;box-shadow:inset 0 0 0 1px rgba(255,255,255,.14)}
.logo svg{width:13px;height:13px}

/* Chevron for multi-quality */
.chev{display:flex;color:#8d99a6;margin-inline-start:-2px;transition:color .15s,transform .2s}
.chev svg{width:14px;height:14px}
.pill:hover .chev{color:#c3ccd5}
.pill.open .chev{transform:rotate(180deg)}

/* Close X */
.x{position:absolute;top:-6px;right:-6px;width:16px;height:16px;border-radius:50%;background:#212b35;color:#9aa5b1;border:1px solid #3a4754;display:flex;align-items:center;justify-content:center;cursor:pointer;opacity:0;transition:opacity .15s,background .12s,color .12s;pointer-events:auto}
.x svg{width:10px;height:10px}
.pill:hover .x{opacity:1}
.x:hover{background:#b42318;color:#fff;border-color:#b42318}

/* Dropdown */
.dd{position:absolute;top:calc(100% + 6px);right:0;min-width:220px;background:rgba(33,43,53,.98);border:1px solid rgba(229,234,240,.14);border-radius:8px;box-shadow:0 8px 32px rgba(4,14,26,.55);backdrop-filter:blur(16px);-webkit-backdrop-filter:blur(16px);padding:4px 0;opacity:0;transform:translateY(-4px);transition:opacity .15s,transform .15s;pointer-events:none}
.dd.open{opacity:1;transform:translateY(0);pointer-events:auto}
.dd-hdr{padding:6px 12px 4px;font-size:11px;font-weight:500;color:#8d99a6}
.dd-item{display:flex;align-items:center;justify-content:space-between;gap:8px;padding:7px 12px;font-size:12px;color:#e5eaf0;cursor:pointer;transition:background .1s;border-radius:0}
.dd-item:hover{background:#2a3a4a;color:#fff}
.dd-lbl{font-weight:600}
.dd-meta{font-size:11px;color:#8d99a6;font-variant-numeric:tabular-nums}
.dd-item:hover .dd-meta{color:#b9c3cd}
.dd-item-all{border-bottom:none}
.dd-item-all .dd-lbl{color:#e9a13f}
.dd-item-all:hover{background:#3a2e1a}
`;
}

// ============================================================================
// Helpers
// ============================================================================

/** The chevron that says the button opens a menu. */
export function chevron(): HTMLElement {
  const chev = document.createElement('span');
  chev.className = 'chev';
  chev.appendChild(pageIcon('ChevronDown'));
  return chev;
}

/** Mark an overlay with the app's language and its direction. */
export function localize(host: HTMLElement): void {
  host.lang = language();
  host.dir = LANGUAGES[language()].dir;
}

export function fmtSize(b: number): string {
  if (b < 1024) return `${b} B`;
  if (b < 1048576) return `${(b / 1024).toFixed(0)} KB`;
  if (b < 1073741824) return `${(b / 1048576).toFixed(1)} MB`;
  return `${(b / 1073741824).toFixed(2)} GB`;
}

function fmtBitrate(bps: number): string {
  if (bps < 1000) return `${bps} bps`;
  if (bps < 1e6) return `${(bps / 1000).toFixed(0)} kbps`;
  return `${(bps / 1e6).toFixed(1)} Mbps`;
}

// ============================================================================
// VideoOverlayManager
// ============================================================================

export type OnDownloadRequest = (request: MediaDownloadRequest) => void;

interface Overlay {
  media: DetectedMedia;
  video: HTMLVideoElement | null;
  host: HTMLElement;
  shadow: ShadowRoot;
  pill: HTMLElement;
  label: HTMLElement;
  hide: HTMLElement;
  dropdown: HTMLElement | null;
  rafId: number | null;
  outsideListener: ((e: MouseEvent) => void) | null;
  reveal: HoverReveal;
}

export class VideoOverlayManager {
  private overlays = new Map<string, Overlay>();
  private onDownload: OnDownloadRequest;
  private scrollHandler: (() => void) | null = null;
  private resizeHandler: (() => void) | null = null;
  private showInFullscreen: () => boolean;
  private fullscreenHandler = () => {
    for (const o of this.overlays.values()) {
      this.closeDropdown(o);
      placeHost(o.host);
    }
    this.refresh();
  };

  constructor(onDownload: OnDownloadRequest, showInFullscreen: () => boolean) {
    this.onDownload = onDownload;
    this.showInFullscreen = showInFullscreen;
    document.addEventListener('fullscreenchange', this.fullscreenHandler);
    this.scrollHandler = () => this.repositionAll();
    this.resizeHandler = () => this.repositionAll();
    window.addEventListener('scroll', this.scrollHandler, { passive: true, capture: true });
    window.addEventListener('resize', this.resizeHandler, { passive: true });
  }

  // ---------- Public API ----------

  addOverlay(media: DetectedMedia, variants?: MediaVariant[]): void {
    if (dismissed.has(media.id)) return;
    if (this.overlays.has(media.id)) {
      const o = this.overlays.get(media.id)!;
      if (variants?.length) o.media = { ...media, variants };
      return;
    }

    const video = this.findVideo(media);
    if (!video) return;

    const hasMulti = variants && variants.length > 1;

    // Shadow DOM host
    const host = document.createElement('fdownly-overlay');
    host.style.cssText = `all:initial;position:fixed;z-index:${Z};display:block;pointer-events:none`;
    const shadow = host.attachShadow({ mode: 'closed' });

    const style = document.createElement('style');
    style.textContent = shadowCSS();
    shadow.appendChild(style);

    localize(host);

    // Build pill: [Logo] Download video [▾]  (×)
    const pill = document.createElement('div');
    pill.className = 'pill';

    // Logo badge
    const logo = document.createElement('div');
    logo.className = 'logo';
    logo.appendChild(brandMark());
    pill.appendChild(logo);

    // Label
    const label = document.createElement('span');
    label.textContent = t('button.video');
    pill.appendChild(label);

    // Chevron (multi-quality indicator)
    if (hasMulti) {
      pill.appendChild(chevron());
    }

    // Main click: single → download immediately, multi → toggle quality picker
    pill.addEventListener('click', (e) => {
      e.stopPropagation();
      e.preventDefault();
      if (hasMulti) {
        this.toggleDropdown(media.id, pill, variants!);
      } else {
        this.doDownload(media, variants, 0);
      }
    });

    // Close X (visible on hover)
    const x = document.createElement('div');
    x.className = 'x';
    x.setAttribute('role', 'button');
    x.setAttribute('aria-label', t('button.hide'));
    x.title = t('button.hide');
    x.appendChild(pageIcon('X'));
    x.addEventListener('click', (e) => {
      e.stopPropagation();
      e.preventDefault();
      dismissed.add(media.id);
      this.removeOverlay(media.id);
    });
    pill.appendChild(x);

    shadow.appendChild(pill);

    const overlay: Overlay = {
      media: variants ? { ...media, variants } : media,
      video,
      host,
      shadow,
      pill,
      label,
      hide: x,
      dropdown: null,
      rafId: null,
      outsideListener: null,
      // Shown only while the mouse moves over the video (see hover-reveal.ts).
      reveal: new HoverReveal(host, pill, () => video.getBoundingClientRect(), () => overlay.dropdown !== null),
    };

    this.positionFixed(host, video);
    shieldPlayer(host);
    placeHost(host);

    this.overlays.set(media.id, overlay);
    video.setAttribute(OVERLAY_ATTR, media.id);
  }

  removeOverlay(id: string): void {
    const o = this.overlays.get(id);
    if (o) {
      this.cleanup(o);
      this.overlays.delete(id);
    }
  }

  /** Place or hide every button again, e.g. after a settings change. */
  refresh(): void {
    this.repositionAll();
  }

  /** The language changed: say the same things in the new one. */
  relabel(): void {
    for (const o of this.overlays.values()) {
      this.closeDropdown(o);
      localize(o.host);
      o.label.textContent = t('button.video');
      o.hide.title = t('button.hide');
      o.hide.setAttribute('aria-label', t('button.hide'));
    }
  }

  destroy(): void {
    document.removeEventListener('fullscreenchange', this.fullscreenHandler);
    for (const o of this.overlays.values()) this.cleanup(o);
    this.overlays.clear();
    if (this.scrollHandler) window.removeEventListener('scroll', this.scrollHandler, true);
    if (this.resizeHandler) window.removeEventListener('resize', this.resizeHandler);
  }

  // ---------- Positioning ----------

  private repositionAll(): void {
    for (const o of this.overlays.values()) {
      if (!o.video) continue;
      if (o.rafId) cancelAnimationFrame(o.rafId);
      o.rafId = requestAnimationFrame(() => {
        this.positionFixed(o.host, o.video!);
        o.rafId = null;
      });
    }
  }

  private positionFixed(host: HTMLElement, video: HTMLVideoElement): void {
    const vr = video.getBoundingClientRect();
    if (!buttonAllowed(video, this.showInFullscreen()) || vr.bottom < 0 || vr.top > window.innerHeight || vr.right < 0 || vr.left > window.innerWidth) {
      host.style.display = 'none';
      return;
    }
    host.style.display = 'block';
    const top = vr.top + 8;
    const right = window.innerWidth - vr.right + 8;
    host.style.top = `${top}px`;
    host.style.right = `${right}px`;
    host.style.left = 'auto';
  }

  // ---------- Dropdown ----------

  private toggleDropdown(id: string, anchor: HTMLElement, variants: MediaVariant[]): void {
    const o = this.overlays.get(id);
    if (!o) return;
    if (o.dropdown) { this.closeDropdown(o); return; }

    const dd = document.createElement('div');
    dd.className = 'dd';

    const hdr = document.createElement('div');
    hdr.className = 'dd-hdr';
    hdr.textContent = t('menu.choose');
    dd.appendChild(hdr);

    // "Download All" option — downloads every variant at once
    if (variants.length > 1) {
      const allItem = document.createElement('div');
      allItem.className = 'dd-item dd-item-all';
      const allLbl = document.createElement('span');
      allLbl.className = 'dd-lbl';
      allLbl.textContent = t('menu.all');
      const allMeta = document.createElement('span');
      allMeta.className = 'dd-meta';
      allMeta.textContent = t('menu.qualities', { count: variants.length });
      allItem.appendChild(allLbl);
      allItem.appendChild(allMeta);
      allItem.addEventListener('click', (e) => {
        e.stopPropagation();
        e.preventDefault();
        this.doDownloadAll(o.media, variants);
        this.closeDropdown(o);
      });
      dd.appendChild(allItem);

      // Separator
      const sep = document.createElement('div');
      sep.style.cssText = 'height:1px;background:rgba(255,255,255,.08);margin:4px 8px';
      dd.appendChild(sep);
    }

    variants.forEach((v, i) => {
      const item = document.createElement('div');
      item.className = 'dd-item';

      const lbl = document.createElement('span');
      lbl.className = 'dd-lbl';
      lbl.dir = 'auto';
      lbl.textContent = formatLabel(v.label);

      const meta = document.createElement('span');
      meta.className = 'dd-meta';
      meta.dir = 'ltr';
      const parts: string[] = [];
      if (v.codecs) parts.push(v.codecs.split(',')[0]);
      if (v.estimated_size) parts.push(fmtSize(v.estimated_size));
      if (v.bandwidth) parts.push(fmtBitrate(v.bandwidth));
      meta.textContent = parts.join(' · ');

      item.appendChild(lbl);
      if (parts.length) item.appendChild(meta);
      item.addEventListener('click', (e) => {
        e.stopPropagation();
        e.preventDefault();
        this.doDownload(o.media, variants, i);
        this.closeDropdown(o);
      });
      dd.appendChild(item);
    });

    anchor.appendChild(dd);
    o.dropdown = dd;
    anchor.classList.add('open');
    requestAnimationFrame(() => dd.classList.add('open'));

    const outside = (e: MouseEvent) => {
      const path = e.composedPath();
      if (!path.includes(o.host)) {
        this.closeDropdown(o);
      }
    };
    o.outsideListener = outside;
    setTimeout(() => document.addEventListener('click', outside, true), 0);
  }

  private closeDropdown(o: Overlay): void {
    if (!o.dropdown) return;
    o.pill.classList.remove('open');
    o.dropdown.classList.remove('open');
    if (o.outsideListener) {
      document.removeEventListener('click', o.outsideListener, true);
      o.outsideListener = null;
    }
    const dd = o.dropdown;
    o.dropdown = null;
    setTimeout(() => dd.remove(), 180);
    o.reveal.check();
  }

  // ---------- Download ----------

  private doDownload(media: DetectedMedia, variants?: MediaVariant[], idx?: number): void {
    this.onDownload({ media: variants ? { ...media, variants } : media, variant_index: idx });
  }

  /** Download every variant — fires a separate request for each quality */
  private doDownloadAll(media: DetectedMedia, variants: MediaVariant[]): void {
    for (let i = 0; i < variants.length; i++) {
      this.onDownload({
        media: { ...media, variants },
        variant_index: i,
      });
    }
  }

  // ---------- Find Video ----------

  private findVideo(media: DetectedMedia): HTMLVideoElement | null {
    for (const v of document.querySelectorAll('video')) {
      const el = v as HTMLVideoElement;
      if (el.getAttribute(OVERLAY_ATTR)) continue;
      const src = el.currentSrc || el.src;
      if (src && this.urlMatch(src, media.master_url)) return el;
      for (const s of el.querySelectorAll('source')) {
        if ((s as HTMLSourceElement).src && this.urlMatch((s as HTMLSourceElement).src, media.master_url)) return el;
      }
    }
    let best: HTMLVideoElement | null = null;
    let area = 0;
    for (const v of document.querySelectorAll('video')) {
      const el = v as HTMLVideoElement;
      if (el.getAttribute(OVERLAY_ATTR)) continue;
      const r = el.getBoundingClientRect();
      const a = r.width * r.height;
      if (a > area && r.width > 200 && r.height > 120) { area = a; best = el; }
    }
    return best;
  }

  private urlMatch(a: string, b: string): boolean {
    try {
      const ua = new URL(a);
      const ub = new URL(b);
      return ua.origin === ub.origin && ua.pathname === ub.pathname;
    } catch { return a === b; }
  }

  // ---------- Cleanup ----------

  private cleanup(o: Overlay): void {
    o.reveal.destroy();
    o.host.remove();
    if (o.rafId) cancelAnimationFrame(o.rafId);
    if (o.video) o.video.removeAttribute(OVERLAY_ATTR);
    if (o.outsideListener) document.removeEventListener('click', o.outsideListener, true);
  }
}
