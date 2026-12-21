/**
 * IDM-style "Download this video" button for YouTube, Facebook and TikTok.
 *
 * These sites play through MediaSource (blob: URLs), so the generic detector
 * finds nothing useful. Instead the page link goes to FDownly desktop, which
 * resolves the real files (YouTube InnerTube player API, Facebook/TikTok page
 * JSON) and downloads the chosen quality — YouTube HD video + audio joined
 * with ffmpeg. The button reuses the generic overlay's look, and like it shows
 * only while the mouse moves over the player (lib/hover-reveal.ts).
 */

import { buttonAllowed, placeHost, shieldPlayer } from './fullscreen';
import { HoverReveal } from './hover-reveal';
import { awaitMediaTools } from './media-tools';
import { brandMark } from './page-icons';
import { errorText, formatLabel, t } from './page-text';
import { chevron, fmtSize, localize, shadowCSS } from './video-overlay';
import type { showPageToast } from './page-toast';

type ShowToast = typeof showPageToast;

const SOCIAL_HOSTS = /(^|\.)(youtube\.com|facebook\.com|tiktok\.com)$/i;

interface SocialFormat {
  id: string;
  label: string;
  size?: number | null;
}

type Resolved = { success: true; video: { site: string; title: string; formats: SocialFormat[] } } | { success: false; error: string };

/** The app labels audio choices like this, in every language; the menu lists them under their own heading. */
const AUDIO_PREFIX = 'Audio only · ';

export function isSocialSite(host: string): boolean {
  return SOCIAL_HOSTS.test(host);
}

/** Resting on the button this long means a click is likely; passing over it is not. */
const INTENT_MS = 120;

/** The page link of the video currently on screen, or null (feed, channel, search). */
function currentVideoLink(video: HTMLVideoElement | null): string | null {
  const { hostname, pathname, href } = location;
  if (/youtube\.com$/i.test(hostname)) {
    if (pathname === '/watch' && new URLSearchParams(location.search).get('v')) {
      return `https://www.youtube.com/watch?v=${new URLSearchParams(location.search).get('v')}`;
    }
    const m = pathname.match(/^\/shorts\/([\w-]{11})/);
    return m ? `https://www.youtube.com/shorts/${m[1]}` : null;
  }
  if (/tiktok\.com$/i.test(hostname)) {
    if (/\/video\/\d{15,}/.test(pathname)) return href.split('?')[0];
    // Feed, For You, a profile's player popup: the URL isn't the video's, but its
    // player box is "xgwrapper-0-<video id>".
    const id = video?.closest('[id^="xgwrapper-"]')?.id.match(/(\d{15,})$/)?.[1];
    if (!id) return null;
    // The author's handle from the same post (TikTok serves "/@/video/<id>" less reliably).
    const post = video!.closest('article') ?? document;
    const handle = post.querySelector<HTMLAnchorElement>('a[href^="/@"]')?.getAttribute('href')?.match(/^\/@([\w.-]+)/)?.[1] ?? '';
    return `https://www.tiktok.com/@${handle}/video/${id}`;
  }
  if (/facebook\.com$/i.test(hostname)) {
    // Only pages that are one video (reel / watch / videos). Feed posts
    // with inline video get no button; right-click → Download with FDownly instead.
    if (/^\/(reel|reels)\/\d+/.test(pathname) || /\/videos\//.test(pathname)) return href.split('?')[0];
    const v = new URLSearchParams(location.search).get('v');
    return pathname.startsWith('/watch') && v ? `https://www.facebook.com/watch/?v=${v}` : null;
  }
  return null;
}

/** Where the picture is drawn inside a <video> (letterboxed unless object-fit says otherwise). */
function pictureRect(v: HTMLVideoElement): DOMRect {
  const r = v.getBoundingClientRect();
  const fit = getComputedStyle(v).objectFit;
  if (!v.videoWidth || !v.videoHeight || fit === 'cover' || fit === 'fill') return r;
  const k = Math.min(r.width / v.videoWidth, r.height / v.videoHeight);
  const w = v.videoWidth * k, h = v.videoHeight * k;
  return new DOMRect(r.left + (r.width - w) / 2, r.top + (r.height - h) / 2, w, h);
}

/** The biggest visible video on the page (the one being watched). */
function mainVideo(): HTMLVideoElement | null {
  let best: HTMLVideoElement | null = null;
  let area = 0;
  for (const v of document.querySelectorAll('video')) {
    const r = v.getBoundingClientRect();
    const visible = r.bottom > 0 && r.top < innerHeight && r.right > 0 && r.left < innerWidth;
    const a = r.width * r.height;
    if (visible && a > area && r.width > 200 && r.height > 120) {
      area = a;
      best = v;
    }
  }
  return best;
}

function send<T>(msg: object): Promise<T> {
  return browser.runtime.sendMessage(msg) as Promise<T>;
}

export class SocialOverlay {
  private host: HTMLElement;
  private pill: HTMLElement;
  private label: HTMLElement;
  private dd: HTMLElement | null = null;
  private link: string | null = null;
  /** The link FDownly was already asked to look up ahead of the click. */
  private looked: string | null = null;
  private intent?: number;
  private video: HTMLVideoElement | null = null;
  /** The player's box on screen; the mouse must be over it for the button to show. */
  private area: DOMRect | null = null;
  private reveal: HoverReveal;
  private scrollTimer?: number;
  private frame?: number;
  private resize = new ResizeObserver(() => this.schedule());
  private schedule = () => {
    if (document.hidden || this.frame !== undefined) return;
    this.frame = requestAnimationFrame(() => {
      this.frame = undefined;
      this.tick();
    });
  };
  private onScroll = () => {
    // Bound layout reads on long feeds, including nested scrolling players.
    if (document.hidden || this.scrollTimer !== undefined) return;
    this.scrollTimer = window.setTimeout(() => {
      this.scrollTimer = undefined;
      this.schedule();
    }, 100);
  };
  private cancelPending() {
    if (this.frame !== undefined) cancelAnimationFrame(this.frame);
    clearTimeout(this.scrollTimer);
    this.frame = this.scrollTimer = undefined;
  }
  private onVisibility = () => {
    if (document.hidden) {
      this.cancelPending();
      this.close();
      this.host.style.display = 'none';
    } else this.schedule();
  };
  private onToast: ShowToast;
  private showInFullscreen: () => boolean;
  private onFullscreen = () => {
    this.close();
    placeHost(this.host);
    this.tick();
  };
  private outside = (e: MouseEvent) => {
    if (this.dd && !e.composedPath().includes(this.host)) this.close();
  };

  constructor(onToast: ShowToast, showInFullscreen: () => boolean) {
    this.onToast = onToast;
    this.showInFullscreen = showInFullscreen;
    this.host = document.createElement('fdownly-overlay');
    this.host.style.cssText = 'all:initial;position:fixed;z-index:2147483647;display:none;pointer-events:none';
    const shadow = this.host.attachShadow({ mode: 'closed' });
    const style = document.createElement('style');
    style.textContent = shadowCSS() + '.dd{max-height:60vh;overflow:auto}.pill.up .dd{top:auto;bottom:calc(100% + 6px)}.dd-sep{margin-top:4px;padding-top:8px;border-top:1px solid rgba(229,234,240,.14)}.dd-msg{padding:8px 12px;font-size:11.5px;color:#bbb;max-width:280px;white-space:normal}';
    shadow.appendChild(style);

    this.pill = document.createElement('div');
    this.pill.className = 'pill';
    this.pill.setAttribute('role', 'button');
    this.pill.setAttribute('tabindex', '0');
    const logo = document.createElement('div');
    logo.className = 'logo';
    logo.appendChild(brandMark());
    this.label = document.createElement('span');
    this.pill.append(logo, this.label, chevron());
    localize(this.host);
    this.label.textContent = t('button.thisVideo');
    this.pill.addEventListener('click', (e) => {
      e.stopPropagation();
      e.preventDefault();
      if (!e.composedPath().some((n) => n instanceof HTMLElement && n.classList.contains('dd'))) this.toggle();
    });
    this.pill.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        this.toggle();
      } else if (e.key === 'Escape') this.close();
    });
    this.pill.addEventListener('pointerenter', () => {
      clearTimeout(this.intent);
      this.intent = window.setTimeout(() => this.lookAhead(), INTENT_MS);
    });
    this.pill.addEventListener('pointerleave', () => clearTimeout(this.intent));
    shadow.appendChild(this.pill);
    this.reveal = new HoverReveal(this.host, this.pill, () => this.area, () => this.dd !== null);
    shieldPlayer(this.host);
    placeHost(this.host);

    document.addEventListener('click', this.outside, true);
    document.addEventListener('fullscreenchange', this.onFullscreen);
    document.addEventListener('visibilitychange', this.onVisibility);
    document.addEventListener('scroll', this.onScroll, true);
    document.addEventListener('loadedmetadata', this.schedule, true);
    document.addEventListener('playing', this.schedule, true);
    document.addEventListener('emptied', this.schedule, true);
    window.addEventListener('resize', this.schedule);
    this.tick();
  }

  /** Show the texts in the new language. */
  relabel() {
    this.close();
    localize(this.host);
    this.label.textContent = t('button.thisVideo');
    this.schedule(); // The button's width changed.
  }

  /** Place or hide the button again, e.g. after a settings change. */
  refresh() {
    this.tick();
  }

  private tick() {
    if (document.hidden) return;
    const video = mainVideo();
    const link = currentVideoLink(video);
    if (link !== this.link) {
      this.link = link;
      this.close();
    }
    const next = link ? video : null;
    if (next !== this.video) {
      this.resize.disconnect();
      if (next) this.resize.observe(next);
      this.video = next;
    }
    if (!this.video || !buttonAllowed(this.video, this.showInFullscreen())) {
      this.area = null;
      this.close();
      this.host.style.display = 'none';
      return;
    }
    // Outside the picture, lined up with its edge. YouTube: the player box (its
    // <video> is letterboxed inside). Elsewhere: the picture itself — TikTok's
    // <video> spans the whole feed column with the picture centred in it.
    const yt = this.video.closest('#movie_player, .html5-video-player') as HTMLElement | null;
    const r = document.fullscreenElement
      ? new DOMRect(0, 0, innerWidth, innerHeight)
      : yt ? yt.getBoundingClientRect() : pictureRect(this.video);
    this.area = r;
    this.host.style.display = 'block';
    const w = this.pill.offsetWidth, h = this.pill.offsetHeight, gap = 8;
    const fitsBelow = r.bottom + gap + h <= innerHeight - gap;
    const fitsRight = r.right + gap + w <= innerWidth - gap;
    let top: number, left: number;
    // Portrait (TikTok, reels): beside it, tops aligned. Landscape: below, right edges aligned.
    if (fitsRight && (r.height > r.width || !fitsBelow)) {
      top = Math.max(r.top, gap);
      left = r.right + gap;
    } else if (fitsBelow) {
      top = r.bottom + gap;
      left = r.right - w;
    } else {
      top = Math.max(r.top - gap - h, gap);
      left = r.right - w;
    }
    this.host.style.top = `${top}px`;
    this.host.style.left = `${Math.min(Math.max(left, gap), innerWidth - w - gap)}px`;
    this.host.style.right = 'auto';
    // The menu opens toward the roomier side of the window.
    this.pill.classList.toggle('up', top > innerHeight / 2);
  }

  private close() {
    if (!this.dd) return;
    this.dd.remove();
    this.dd = null;
    this.pill.classList.remove('open');
    this.reveal.check();
  }

  private menu(): HTMLElement {
    this.close();
    const dd = document.createElement('div');
    dd.className = 'dd open';
    dd.setAttribute('role', 'menu');
    this.pill.appendChild(dd);
    this.pill.classList.add('open');
    // Never past the window edge: as tall as the room on the side it opens to.
    const pr = this.pill.getBoundingClientRect();
    const room = this.pill.classList.contains('up') ? pr.top : innerHeight - pr.bottom;
    dd.style.maxHeight = `${Math.max(room - 16, 120)}px`;
    this.dd = dd;
    return dd;
  }

  private message(text: string) {
    const m = document.createElement('div');
    m.className = 'dd-msg';
    m.textContent = text;
    this.menu().appendChild(m);
  }

  /** The mouse rests on the button: start the lookup, which the click then joins. */
  private lookAhead() {
    if (!this.link || this.link === this.looked || this.dd) return;
    this.looked = this.link;
    // The menu asks again and shows any error, so this answer is not needed.
    send({ type: 'social-resolve', url: this.link, prefetch: true }).catch(() => {});
  }

  private async toggle() {
    if (this.dd) return this.close();
    const link = this.link;
    if (!link) return;
    clearTimeout(this.intent);
    this.looked = link;
    this.message(t('menu.finding'));
    let res: Resolved;
    try {
      const menu = this.dd;
      const response = await awaitMediaTools<Resolved>(
        () => send({ type: 'social-resolve', url: link }),
        (message) => {
          const label = this.dd?.querySelector('.dd-msg');
          if (label) label.textContent = message;
        },
        () => this.link === link && this.dd === menu,
      );
      if (!response) return;
      res = response;
    } catch (e) {
      res = { success: false, error: String(e) };
    }
    if (this.link !== link || !this.dd) return; // navigated away / closed meanwhile
    if (!res.success) return this.message(res.error ? errorText(res.error) : t('error.notRunning'));

    const dd = this.menu();
    const hdr = document.createElement('div');
    hdr.className = 'dd-hdr';
    hdr.textContent = t('menu.chooseFrom', { site: res.video.site });
    dd.appendChild(hdr);
    const firstAudio = res.video.formats.find((f) => f.label.startsWith(AUDIO_PREFIX));
    for (const f of res.video.formats) {
      const audio = f.label.startsWith(AUDIO_PREFIX);
      if (f === firstAudio) {
        const heading = document.createElement('div');
        heading.className = 'dd-hdr dd-sep';
        heading.textContent = t('menu.audioOnly');
        dd.appendChild(heading);
      }
      const item = document.createElement('div');
      item.className = 'dd-item';
      item.setAttribute('role', 'menuitem');
      item.setAttribute('tabindex', '0');
      const lbl = document.createElement('span');
      lbl.className = 'dd-lbl';
      lbl.dir = 'auto';
      lbl.textContent = audio ? f.label.slice(AUDIO_PREFIX.length) : formatLabel(f.label);
      if (audio) item.setAttribute('aria-label', `${t('menu.audioOnly')} · ${lbl.textContent}`);
      item.appendChild(lbl);
      if (f.size) {
        const meta = document.createElement('span');
        meta.className = 'dd-meta';
        meta.dir = 'ltr';
        meta.textContent = fmtSize(f.size);
        item.appendChild(meta);
      }
      const go = async (e: Event) => {
        e.stopPropagation();
        e.preventDefault();
        this.message(t('menu.preparing'));
        const menu = this.dd;
        type Result = { success: boolean; error?: string; filename?: string };
        const r = await awaitMediaTools<Result>(
          () => send({ type: 'social-download', url: link, format_id: f.id }),
          (message) => {
            const label = this.dd?.querySelector('.dd-msg');
            if (label) label.textContent = message;
          },
          () => this.link === link && this.dd === menu,
        ).catch((err): Result => ({ success: false, error: String(err) }));
        if (!r) return;
        if (this.dd === menu) this.close();
        const over = this.showInFullscreen();
        if (r.success) this.onToast('video', t(audio ? 'toast.audioSent' : 'toast.videoSent'), r.filename || res.video.title, over);
        else this.onToast('error', t('toast.videoFailed'), errorText(r.error), over);
      };
      item.addEventListener('click', go);
      item.addEventListener('keydown', (e) => (e.key === 'Enter' || e.key === ' ') && go(e));
      dd.appendChild(item);
    }
    (dd.querySelector('.dd-item') as HTMLElement | null)?.focus();
  }

  destroy() {
    clearTimeout(this.intent);
    this.close();
    this.reveal.destroy();
    this.cancelPending();
    this.resize.disconnect();
    document.removeEventListener('visibilitychange', this.onVisibility);
    document.removeEventListener('scroll', this.onScroll, true);
    document.removeEventListener('loadedmetadata', this.schedule, true);
    document.removeEventListener('playing', this.schedule, true);
    document.removeEventListener('emptied', this.schedule, true);
    window.removeEventListener('resize', this.schedule);
    document.removeEventListener('click', this.outside, true);
    document.removeEventListener('fullscreenchange', this.onFullscreen);
    this.host.remove();
  }
}
