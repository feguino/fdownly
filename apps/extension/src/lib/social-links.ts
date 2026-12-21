/**
 * Which pages get the video button of lib/social-overlay.ts, and the link that
 * names their video to FDownly desktop. The app takes links of more sites than
 * these (crates/fdownly-core/src/social/other.rs); listed here are the ones
 * whose player is an ordinary <video> in the page itself.
 */

/** Their whole site plays through MediaSource: the generic detector has nothing to find. */
const ALWAYS = /(^|\.)(youtube\.com|facebook\.com|tiktok\.com)$/i;

/** Site and the path of its video pages. Other pages keep the generic detector. */
const PAGES: Array<[host: RegExp, path: RegExp]> = [
  [/(^|\.)vimeo\.com$/i, /^\/(?:\d+(?:\/[\da-f]+)?|(?:channels|groups|showcase|album)\/.+\/\d+)\/?$/],
  [/(^|\.)(x|twitter)\.com$/i, /^\/[^/]+(?:\/web)?\/status\/\d+/],
  [/(^|\.)instagram\.com$/i, /^\/(?:[\w.]+\/)?(?:reels?|p|tv)\/[\w-]+/],
  [/(^|\.)clips\.twitch\.tv$/i, /^\/[\w-]+/],
  [/(^|\.)twitch\.tv$/i, /^\/(?:videos\/\d+|[^/]+\/(?:clip\/[\w-]+|videos?\/\d+))/],
  // A channel's page shows its live stream.
  [
    /(^|\.)twitch\.tv$/i,
    /^\/(?!(?:directory|downloads|drops|inventory|jobs|login|search|settings|store|subscriptions)\/?$)\w{3,}(?=\/?$)/i,
  ],
  [/(^|\.)streamable\.com$/i, /^\/\w{5,}\/?$/],
  [/(^|\.)rumble\.com$/i, /^\/v[^/]+\.html$/],
  [/(^|\.)bilibili\.com$/i, /^\/video\/\w+/],
  [/(^|\.)ted\.com$/i, /^\/talks\/\w+/],
];

/** The page link of a video, without tracking parts; null for any other page. */
function pageLink({ hostname, pathname, origin, searchParams }: URL): string | null {
  const path = PAGES.filter(([host]) => host.test(hostname))
    .map(([, page]) => pathname.match(page)?.[0])
    .find(Boolean);
  if (!path) return null;
  // One link can hold several parts on Bilibili.
  const part = /bilibili/i.test(hostname) && searchParams.get('p');
  return origin + path + (part ? `?p=${encodeURIComponent(part)}` : '');
}

/** Whether the video button takes this page over from the generic detector. */
export function isSocialPage(href: string): boolean {
  const url = new URL(href);
  return ALWAYS.test(url.hostname) || pageLink(url) !== null;
}

/** The page link of the video currently on screen, or null (feed, channel, search). */
export function currentVideoLink(video: HTMLVideoElement | null, href = location.href): string | null {
  const url = new URL(href);
  const { hostname, pathname, searchParams } = url;
  const plain = href.split(/[?#]/)[0];
  if (/(^|\.)youtube\.com$/i.test(hostname)) {
    const v = searchParams.get('v');
    if (pathname === '/watch' && v) return `https://www.youtube.com/watch?v=${v}`;
    const m = pathname.match(/^\/shorts\/([\w-]{11})/);
    return m ? `https://www.youtube.com/shorts/${m[1]}` : null;
  }
  if (/(^|\.)tiktok\.com$/i.test(hostname)) {
    if (/\/video\/\d{15,}/.test(pathname)) return plain;
    // Feed, For You, a profile's player popup: the URL isn't the video's, but its
    // player box is "xgwrapper-0-<video id>".
    const id = video?.closest('[id^="xgwrapper-"]')?.id.match(/(\d{15,})$/)?.[1];
    if (!id) return null;
    // The author's handle from the same post (TikTok serves "/@/video/<id>" less reliably).
    const post = video!.closest('article') ?? document;
    const handle = post.querySelector<HTMLAnchorElement>('a[href^="/@"]')?.getAttribute('href')?.match(/^\/@([\w.-]+)/)?.[1] ?? '';
    return `https://www.tiktok.com/@${handle}/video/${id}`;
  }
  if (/(^|\.)facebook\.com$/i.test(hostname)) {
    // Only pages that are one video (reel / watch / videos). Feed posts
    // with inline video get no button; right-click → Download with FDownly instead.
    if (/^\/(reel|reels)\/\d+/.test(pathname) || /\/videos\//.test(pathname)) return plain;
    const v = searchParams.get('v');
    return pathname.startsWith('/watch') && v ? `https://www.facebook.com/watch/?v=${v}` : null;
  }
  const page = pageLink(url);
  if (page && /(^|\.)(x|twitter)\.com$/i.test(hostname)) {
    // The replies below a post can have videos too: the time in a post links to it.
    const own = video?.closest('article')?.querySelector('a[href*="/status/"] time')?.closest('a')?.getAttribute('href');
    if (own) return pageLink(new URL(own, url)) ?? page;
  }
  return page;
}

/** The link of the playlist the video was opened from, or null. */
export function currentPlaylistLink(href = location.href): string | null {
  const { hostname, pathname, searchParams } = new URL(href);
  const v = searchParams.get('v');
  const list = searchParams.get('list');
  if (!/(^|\.)youtube\.com$/i.test(hostname) || pathname !== '/watch' || !v || !list) return null;
  // The video goes along: a mix exists only next to one.
  return `https://www.youtube.com/watch?${new URLSearchParams({ v, list })}`;
}
