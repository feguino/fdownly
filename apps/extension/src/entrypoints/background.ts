import { defineBackground } from 'wxt/sandbox';
import { FDownlyClient, getFDownlyClient, resetFDownlyClient } from '@/lib/api-client';
import type { WsEvent, Readiness } from '@/lib/api-client';
import { onLanguageChange, startLanguage } from '@/lib/language';
import { t } from '@/lib/ui-text';
import { settingsStorage, disabledSitesStorage, pairingStorage } from '@/lib/storage';
import { pairWithDesktop, retryPairing } from '@/lib/native-pairing';
import { isDownloadableUrl, isFetchableUrl, extractFilename } from '@/lib/utils';
import { matchesExclusion } from '@/lib/site-rules';
import type { ExtensionSettings } from '@/types';
import type { MediaDownloadRequest, DetectedMedia } from '@/lib/media-types';

export default defineBackground(() => {
  console.log('[FDownly] Background service worker started');

  // Compat shim: browser.action (MV3) vs browser.browserAction (Firefox MV2)
  const actionApi = browser.action ?? (browser as any).browserAction;

  let currentSettings: ExtensionSettings | null = null;
  // 'unpaired': the app runs but has not accepted (or has revoked) our token.
  let connectionStatus: 'connected' | 'disconnected' | 'connecting' | 'unpaired' = 'disconnected';
  let lastReadiness: Readiness = 'not-running';

  // Name for the periodic reconnection alarm
  const RECONNECT_ALARM = 'dlman-reconnect';

  // ============================================================================
  // Initialization
  // ============================================================================

  // The browser starts this script again and again to deliver an event, and
  // only to listeners added before the script's first wait. So every listener
  // is added right away, and waits for `ready` (the settings) itself.
  const ready = loadSettings();

  // Pair by itself: first through the app's native messaging host, then with
  // the code in setup.json, which only desktop-provisioned copies have.
  // Never retry on update, revocation or an explicit disconnect.
  browser.runtime.onInstalled.addListener(async ({ reason }) => {
    if (reason !== 'install') return;
    try {
      await ready;
      if (await pairingStorage.get()) return;
      await pairingStorage.setAutoPairPending();
      if ((await pairWithDesktop()).success) return;
      const response = await fetch(browser.runtime.getURL('/setup.json' as any));
      if (!response.ok) return;
      const { port, code } = await response.json();
      if (!Number.isInteger(port) || port < 1 || port > 65535 ||
          typeof code !== 'string' || !/^[A-Z0-9]{4}-[A-Z0-9]{4}$/.test(code)) return;
      if (currentSettings?.port !== port) await settingsStorage.update({ port });
      await new FDownlyClient({ port }).pair(code);
    } catch {
      // Standalone builds and expired setup sessions use manual pairing.
    }
  });

  // The extension was added before the app: try again once the app is there.
  browser.runtime.onStartup.addListener(async () => {
    await ready;
    await retryPairing();
  });

  async function loadSettings() {
    await startLanguage();
    currentSettings = await settingsStorage.get();
    // Requests made before connectToFDownly() go to the right port too.
    getFDownlyClient({ port: currentSettings.port });
  }

  async function init() {
    // Watch for setting changes
    settingsStorage.watch((settings) => {
      if (settings) {
        const portChanged = currentSettings?.port !== settings.port;
        currentSettings = settings;

        // Reconnect if port changed
        if (portChanged) {
          resetFDownlyClient();
          connectToFDownly();
        }

        updateBadge();
      }
    });

    // Pairing done or forgotten in the options page: start over.
    pairingStorage.watch(() => {
      resetFDownlyClient();
      connectToFDownly();
    });

    // Set up periodic reconnection via alarms API
    setupReconnectAlarm();

    // Set up download interception
    setupDownloadInterception();

    // Set up webRequest-based stream detection
    setupStreamDetection();

    await ready;
    // The menu and badge are kept by the browser: write them again in a new language.
    let menus = setupContextMenus();
    onLanguageChange(() => {
      menus = menus.then(setupContextMenus).catch((error) => console.error('[FDownly] Failed to set up menus:', error));
      updateBadge();
    });
    await menus;

    // Try to connect to FDownly
    await connectToFDownly();
  }

  // ============================================================================
  // Periodic reconnection via browser.alarms
  // ============================================================================

  function setupReconnectAlarm() {
    // Create alarm that fires every 30 seconds
    browser.alarms.create(RECONNECT_ALARM, { periodInMinutes: 0.5 });

    browser.alarms.onAlarm.addListener(async (alarm) => {
      if (alarm.name !== RECONNECT_ALARM) return;
      await ready;

      // Only reconnect if enabled and currently disconnected
      if (!currentSettings?.enabled || connectionStatus === 'connected') return;

      console.log('[FDownly] Alarm: attempting reconnection...');
      await connectToFDownly();
    });
  }

  // ============================================================================
  // FDownly Connection
  // ============================================================================

  async function connectToFDownly() {
    if (!currentSettings?.enabled) {
      connectionStatus = 'disconnected';
      updateBadge();
      return;
    }

    connectionStatus = 'connecting';
    updateBadge();

    const client = getFDownlyClient({
      port: currentSettings.port,
      onConnect: () => {
        connectionStatus = 'connected';
        updateBadge();
        console.log('[FDownly] Connected to desktop app');
      },
      onDisconnect: () => {
        connectionStatus = 'disconnected';
        updateBadge();
        console.log('[FDownly] Disconnected from desktop app');
      },
      onEvent: (event: WsEvent) => {
        if (event.type === 'renew_link' && event.id && event.message) {
          void findRenewedLink(event.id, event.message).catch(() => {});
          return;
        }
        // Broadcast real-time events to popup if open
        if (event.type === 'progress' && event.id) {
          browser.runtime.sendMessage({
            type: 'download_progress',
            payload: {
              id: event.id,
              downloaded: event.downloaded ?? 0,
              total: event.total ?? null,
              speed: event.speed ?? 0,
              eta: event.eta ?? null,
            },
          }).catch(() => {
            // Popup not open, ignore
          });
        } else if (event.type === 'status_changed' || event.type === 'download_added') {
          // Tell popup to refresh its data
          browser.runtime.sendMessage({
            type: 'data_changed',
          }).catch(() => {});
        }
      },
      onError: (error: string) => {
        console.error('[FDownly] Server error:', error);
      },
      onUnauthorized: () => {
        markUnpaired();
      },
    });

    // Is the app running, and does it accept our token?
    const access = await client.checkAccess();
    lastReadiness = access;
    if (access === 'not-running') {
      connectionStatus = 'disconnected';
      updateBadge();
      console.log('[FDownly] Desktop app not running');
      return;
    }
    if (access === 'unpaired') {
      markUnpaired();
      console.log('[FDownly] Not paired with the desktop app');
      return;
    }

    // App is running — try to open WebSocket for real-time events
    const wsConnected = await client.connect();
    if (wsConnected) {
      connectionStatus = 'connected';
    } else {
      // WS failed but HTTP ping works — mark as connected (HTTP-only mode)
      connectionStatus = 'connected';
      console.log('[FDownly] Connected via HTTP only (WebSocket unavailable)');
    }
    updateBadge();
  }

  function markUnpaired() {
    lastReadiness = 'unpaired';
    if (connectionStatus !== 'unpaired') {
      connectionStatus = 'unpaired';
      getFDownlyClient().disconnect();
      updateBadge();
    }
  }

  /** Can work be handed to FDownly now? Records why not for notifyNotReady(). */
  async function isFDownlyReady(): Promise<boolean> {
    const readiness = await getFDownlyClient().ready();
    lastReadiness = readiness;
    if (readiness === 'unpaired') markUnpaired();
    return readiness === 'ready';
  }

  function notifyNotReady() {
    const unpaired = lastReadiness === 'unpaired';
    browser.notifications.create({
      type: 'basic',
      iconUrl: 'icon/128.png',
      title: t(unpaired ? 'notify.unpairedTitle' : 'popup.notRunningTitle'),
      message: t(unpaired ? 'notify.unpairedBody' : 'popup.notRunningBody'),
    });
  }

  /** Friendly text for an error returned by the API client. */
  function describeError(error: string | undefined, fallback: string): string {
    if (error === 'unauthorized') {
      markUnpaired();
      return t('error.refused');
    }
    return error || fallback;
  }

  // ============================================================================
  // Context Menu
  // ============================================================================

  async function setupContextMenus() {
    await browser.contextMenus.removeAll();

    browser.contextMenus.create({
      id: 'download-with-fdownly',
      title: t('menu.link'),
      contexts: ['link', 'video', 'audio', 'image'],
    });

    // "Download Video" — appears when right-clicking near a video
    browser.contextMenus.create({
      id: 'download-video-fdownly',
      title: t('menu.video'),
      contexts: ['video', 'page'],
    });

    browser.contextMenus.create({
      id: 'download-selected-links',
      title: t('menu.selected'),
      contexts: ['selection'],
    });

    browser.contextMenus.create({
      id: 'download-all-links',
      title: t('menu.all'),
      contexts: ['page'],
    });

    browser.contextMenus.create({
      id: 'separator-1',
      type: 'separator',
      contexts: ['page', 'link', 'selection'],
    });

    browser.contextMenus.create({
      id: 'toggle-site',
      title: t('menu.site'),
      contexts: ['page', 'link'],
    });
  }

  browser.contextMenus.onClicked.addListener(async (info, tab) => {
    await ready;
    switch (info.menuItemId) {
      case 'download-with-fdownly':
        if (info.linkUrl) {
          await handleDownload(info.linkUrl, tab?.url);
          if (tab?.id) {
            browser.tabs.sendMessage(tab.id, { type: 'show-toast', count: 1 }).catch(() => {});
          }
        } else if (info.srcUrl) {
          await handleDownload(info.srcUrl, tab?.url);
          if (tab?.id) {
            browser.tabs.sendMessage(tab.id, { type: 'show-toast', count: 1 }).catch(() => {});
          }
        }
        break;

      case 'download-video-fdownly':
        // Ask content script for the detected video near the click point
        if (tab?.id) {
          try {
            // Read stored right-click coordinates from content script
            const stored = await browser.storage.local.get('lastRightClick') as { lastRightClick?: { x: number; y: number } };
            const x = stored?.lastRightClick?.x ?? 0;
            const y = stored?.lastRightClick?.y ?? 0;

            const resp = await browser.tabs.sendMessage(tab.id, {
              type: 'get-video-at-point',
              x,
              y,
            }) as { request?: MediaDownloadRequest };
            if (resp?.request) {
              const client = getFDownlyClient();
              const isAvailable = await isFDownlyReady();
              if (isAvailable) {
                await client.downloadMedia(resp.request);
              } else if (resp.request.media.protocol === 'direct') {
                await handleDownload(
                  resp.request.media.master_url,
                  resp.request.media.referrer,
                  resp.request.media.filename || undefined,
                );
              }
              browser.tabs.sendMessage(tab.id, { type: 'show-toast', count: 1 }).catch(() => {});
            } else {
              // No detected media — try srcUrl if it's a real media URL
              // (skip blob:, data:, and page URLs which are useless)
              const src = info.srcUrl;
              if (src && !src.startsWith('blob:') && !src.startsWith('data:') && !src.startsWith('http://www.') && !src.startsWith('https://www.') && /\.(mp4|webm|m3u8|mpd|mkv|mov|m4v|flv)/i.test(src)) {
                await handleDownload(src, tab.url);
                browser.tabs.sendMessage(tab.id, { type: 'show-toast', count: 1 }).catch(() => {});
              }
            }
          } catch {
            // Content script not ready — fall back to srcUrl only if it's a media URL
            const src = info.srcUrl;
            if (src && !src.startsWith('blob:') && !src.startsWith('data:') && /\.(mp4|webm|m3u8|mpd|mkv|mov|m4v|flv)/i.test(src)) {
              await handleDownload(src, tab?.url);
            }
          }
        }
        break;

      case 'download-selected-links':
        if (tab?.id) {
          try {
            const response = await browser.tabs.sendMessage(tab.id, { type: 'get-selected-links' }) as { links?: string[] };
            const links = response?.links || [];
            if (links.length === 0) {
              browser.notifications.create({
                type: 'basic',
                iconUrl: 'icon/128.png',
                title: 'FDownly',
                message: t('notify.noLinks'),
              });
            } else if (links.length === 1) {
              await handleDownload(links[0], tab.url);
              browser.tabs.sendMessage(tab.id, { type: 'show-toast', count: 1 }).catch(() => {});
            } else {
              await handleBatchDownload(links, tab.url);
              browser.tabs.sendMessage(tab.id, { type: 'show-toast', count: links.length }).catch(() => {});
            }
          } catch (error) {
            console.error('[FDownly] Failed to get selected links:', error);
          }
        }
        break;

      case 'download-all-links':
        if (tab?.id) {
          browser.tabs.sendMessage(tab.id, { type: 'get-all-links' });
        }
        break;

      case 'toggle-site':
        if (tab?.url) {
          try {
            const hostname = new URL(tab.url).hostname;
            const isNowDisabled = await disabledSitesStorage.toggle(tab.url);

            if (currentSettings?.showNotifications) {
              browser.notifications.create({
                type: 'basic',
                iconUrl: 'icon/128.png',
                title: 'FDownly',
                message: isNowDisabled
                  ? t('notify.siteOff', { site: hostname })
                  : t('notify.siteOn', { site: hostname }),
              });
            }
          } catch (error) {
            console.error('[FDownly] Failed to toggle site:', error);
          }
        }
        break;
    }
  });

  // ============================================================================
  // Download Interception
  // ============================================================================

  const DOWNLOADABLE_MIME_TYPES = [
    'application/zip',
    'application/x-rar-compressed',
    'application/x-7z-compressed',
    'application/x-tar',
    'application/gzip',
    'application/x-bzip2',
    'application/octet-stream',
    'application/x-msdownload',
    'application/x-msi',
    'application/x-apple-diskimage',
    'application/x-iso9660-image',
    'video/mp4',
    'video/x-matroska',
    'video/x-msvideo',
    'video/quicktime',
    'video/webm',
    'audio/mpeg',
    'audio/flac',
    'audio/wav',
    'audio/mp4',
    'audio/aac',
    'audio/ogg',
    'application/pdf',
    'application/vnd.ms-excel',
    'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
    'application/msword',
    'application/vnd.openxmlformats-officedocument.wordprocessingml.document',
    'application/vnd.ms-powerpoint',
    'application/vnd.openxmlformats-officedocument.presentationml.presentation',
  ];

  function isDownloadableMimeType(mimeType: string | undefined): boolean {
    if (!mimeType) return false;
    const lowerMime = mimeType.toLowerCase().split(';')[0].trim();
    return DOWNLOADABLE_MIME_TYPES.some(
      (mime) => lowerMime === mime || lowerMime.startsWith(mime + ';'),
    );
  }

  function setupDownloadInterception() {
    browser.downloads.onCreated.addListener(async (downloadItem) => {
      await ready;
      if (!currentSettings?.enabled || !currentSettings?.autoIntercept) {
        return;
      }

      const url = downloadItem.url;
      // Files a page builds itself (blob:, data:) exist only in the browser.
      if (!isFetchableUrl(url)) return;

      // A PDF viewer can save an already rendered response, including a
      // report generated by POST. Replaying its URL as GET may return HTML.
      // Keep viewer saves and indirect PDF endpoints in the browser.
      const source = downloadItem as typeof downloadItem & { byExtensionId?: string };
      const pdf = downloadItem.mime?.split(';')[0].trim().toLowerCase() === 'application/pdf'
        || /\.pdf$/i.test(downloadItem.filename ?? '');
      if (pdf && (source.byExtensionId
        || /^(?:chrome|moz)-extension:/i.test(downloadItem.referrer ?? '')
        || !/\.pdf$/i.test(new URL(url).pathname))) return;

      const matchesPattern = isDownloadableUrl(url, currentSettings.interceptPatterns);
      const matchesMimeType = isDownloadableMimeType(downloadItem.mime);

      if (!matchesPattern && !matchesMimeType) {
        return;
      }

      // Excluded if the page it came from, or the file's own site, is excluded.
      if (matchesExclusion(downloadItem.referrer, currentSettings.disabledSites) ||
          matchesExclusion(url, currentSettings.disabledSites)) {
        return;
      }

      // Check if FDownly is available
      const isAvailable = await isFDownlyReady();

      if (!isAvailable) {
        // Never cancel the browser's download when FDownly cannot take it.
        if (currentSettings.fallbackToBrowser) {
          console.log('[FDownly] App not running or not paired, using browser download');
          return;
        }
        notifyNotReady();
        return;
      }

      // Some links give the file only to the browser (a POST, a one-time link,
      // a session the app cannot use) and a web page to the app.
      const cookies = await getCookiesForUrl(url);
      if (!(await getFDownlyClient().canFetch({ url, referrer: downloadItem.referrer, cookies }))) {
        console.log('[FDownly] Only the browser gets this file, using browser download');
        return;
      }
      // A small file may be saved by now: do not offer it a second time.
      if (!(await isInProgress(downloadItem.id))) return;

      // The browser keeps downloading until FDownly has accepted the file, so a
      // refused request never loses it.
      if (!(await sendToFDownly(url, downloadItem.referrer, downloadItem.filename))) return;
      await dropBrowserDownload(downloadItem.id);

      // Show in-page toast so the user knows the download was redirected
      showToastInTab(1);
    });
  }

  async function isInProgress(id: number): Promise<boolean> {
    const [item] = await browser.downloads.search({ id });
    return item?.state === 'in_progress';
  }

  /** Cancel a download FDownly took over. One that already finished is kept. */
  async function dropBrowserDownload(id: number) {
    try {
      if (!(await isInProgress(id))) return;
      await browser.downloads.cancel(id);
      await browser.downloads.erase({ id });
    } catch (error) {
      console.error('[FDownly] Failed to cancel browser download:', error);
    }
  }

  // ============================================================================
  // Stream Detection via webRequest — catches HLS / DASH / direct video URLs
  // that are loaded by the page's JS (invisible to content script).
  //
  // Two strategies:
  // 1. onBeforeRequest: check URL patterns (extensions + keywords)
  // 2. onHeadersReceived: check Content-Type header (catches API-served streams)
  // ============================================================================

  // --- URL-based detection (protocol-based, NOT site-specific) ---
  // Match ONLY by file extension — this is the reliable, non-hardcoded approach.
  // .ts segments are excluded (HLS chunks, not manifests).
  // API endpoints without extensions are caught by onHeadersReceived (Content-Type).
  const EXT_PATTERN = /\.(m3u8|mpd|mp4|webm|mkv|mov|m4v|flv)(\?|#|$)/i;

  // --- MIME-based detection ---
  const MANIFEST_MIMES = new Set([
    'application/vnd.apple.mpegurl',
    'application/x-mpegurl',
    'audio/mpegurl',
    'audio/x-mpegurl',
    'application/dash+xml',
  ]);
  const VIDEO_MIMES = new Set([
    'video/mp4',
    'video/webm',
    'video/x-matroska',
    'video/mp2t',      // HLS .ts segments
    'video/quicktime',
    'video/x-flv',
  ]);

  // --- Noise filters ---
  // Skip ad/tracking/VAST domains that might serve video-like content or metadata
  const AD_DOMAINS = /doubleclick\.net|googlesyndication|googleadservices|facebook\.com\/tr|analytics|adserver|adsystem|sabavision\.com|imasdk\.googleapis|moatads|serving-sys\.com/i;
  // Skip browser resource types that are never video
  const SKIP_TYPES = new Set(['image', 'stylesheet', 'font', 'beacon', 'csp_report', 'ping']);
  // Already-sent URLs per tab (avoid flooding content script)
  const sentUrls = new Map<number, Set<string>>();
  // Buffered stream URLs per tab — flushed when content script sends 'content-script-ready'
  const pendingStreamUrls = new Map<number, Array<{ url: string; protocol?: string }>>();

  function urlBase(url: string): string {
    try { const u = new URL(url); return u.origin + u.pathname; } catch { return url; }
  }

  function markSent(tabId: number, url: string): boolean {
    let set = sentUrls.get(tabId);
    if (!set) { set = new Set(); sentUrls.set(tabId, set); }
    const key = urlBase(url);
    if (set.has(key)) return false;
    set.add(key);
    return true;
  }

  function notifyContentScript(tabId: number, url: string, protocol?: string): void {
    if (!markSent(tabId, url)) return;
    console.log('[FDownly] Stream detected:', url.substring(0, 120), protocol || '');
    browser.tabs.sendMessage(tabId, { type: 'stream-detected', url, protocol }).catch(() => {
      // Content script not ready yet — un-mark and buffer for later delivery
      const set = sentUrls.get(tabId);
      if (set) set.delete(urlBase(url));
      let pending = pendingStreamUrls.get(tabId);
      if (!pending) { pending = []; pendingStreamUrls.set(tabId, pending); }
      if (!pending.some(p => urlBase(p.url) === urlBase(url))) {
        pending.push({ url, protocol });
      }
      console.log('[FDownly] Buffered stream for tab', tabId, '(content script not ready)');
    });
  }

  function setupStreamDetection(): void {
    // Clean up per-tab data when tabs close or navigate
    browser.tabs.onRemoved.addListener((tabId) => {
      sentUrls.delete(tabId);
      pendingStreamUrls.delete(tabId);
    });
    browser.tabs.onUpdated.addListener((tabId, info) => {
      if (info.status === 'loading') {
        sentUrls.delete(tabId);
        pendingStreamUrls.delete(tabId);
      }
    });

    // Strategy 1: URL pattern matching (fires before request is made)
    try {
      browser.webRequest.onBeforeRequest.addListener(
        (details) => {
          if (details.tabId < 0) return;
          const url = details.url;
          if (!url || url.startsWith('http://localhost') || url.startsWith('http://127.0.0.1')) return;
          if (SKIP_TYPES.has(details.type as string)) return;
          if (AD_DOMAINS.test(url)) return;

          // Only match by file extension — pure protocol detection
          if (!EXT_PATTERN.test(url)) return;

          // Classify protocol from extension so content script knows the type
          let protocol: string | undefined;
          if (/\.m3u8(\?|#|$)/i.test(url)) protocol = 'hls';
          else if (/\.mpd(\?|#|$)/i.test(url)) protocol = 'dash';
          else protocol = 'direct';

          notifyContentScript(details.tabId, url, protocol);
        },
        { urls: ['<all_urls>'] },
        [],
      );
    } catch (e) {
      console.warn('[FDownly] webRequest.onBeforeRequest not available:', e);
    }

    // Strategy 2: Response Content-Type matching (catches API-served manifests)
    try {
      browser.webRequest.onHeadersReceived.addListener(
        (details) => {
          if (details.tabId < 0) return;
          if (!details.responseHeaders) return;
          if (details.url.startsWith('http://localhost') || details.url.startsWith('http://127.0.0.1')) return;
          if (AD_DOMAINS.test(details.url)) return;

          const ctHeader = details.responseHeaders.find(
            (h) => h.name.toLowerCase() === 'content-type',
          );
          if (!ctHeader?.value) return;
          const mime = ctHeader.value.toLowerCase().split(';')[0].trim();

          const isManifest = MANIFEST_MIMES.has(mime);
          const isVideo = VIDEO_MIMES.has(mime) || mime.startsWith('video/');

          if (!isManifest && !isVideo) return;

          // For direct video files, check Content-Length (skip tiny files < 100KB)
          // For manifests, allow ANY size (m3u8 playlists are typically 1-5KB)
          if (isVideo && !isManifest) {
            const clHeader = details.responseHeaders.find(
              (h) => h.name.toLowerCase() === 'content-length',
            );
            if (clHeader?.value) {
              const size = parseInt(clHeader.value, 10);
              if (size > 0 && size < 100_000) return; // Skip tiny video files
            }
          }

          // Determine protocol from MIME type for content script
          const protocol = isManifest
            ? (mime.includes('mpegurl') ? 'hls' : 'dash')
            : 'direct';

          notifyContentScript(details.tabId, details.url, protocol);
        },
        { urls: ['<all_urls>'] },
        ['responseHeaders'],
      );
    } catch (e) {
      console.warn('[FDownly] webRequest.onHeadersReceived not available:', e);
    }
  }

  // ============================================================================
  // Download Handler — opens dialog in desktop app, NEVER auto-starts
  // ============================================================================

  /**
   * Send a toast to the active tab's content script.
   */
  function showToastInTab(count: number) {
    // Get the active tab and send a toast message
    browser.tabs.query({ active: true, currentWindow: true }).then((tabs) => {
      const tabId = tabs[0]?.id;
      if (tabId) {
        browser.tabs.sendMessage(tabId, { type: 'show-toast', count }).catch(() => {});
      }
    }).catch(() => {});
  }

  /**
   * Read browser cookies for a URL's domain and format as HTTP Cookie header.
   * Returns `name1=value1; name2=value2` string, or undefined if no cookies.
   */
  async function findRenewedLink(request: string, key: string) {
    const [tab] = await browser.tabs.query({ active: true, lastFocusedWindow: true });
    if (tab?.id == null || !tab.url?.startsWith('https:') || tab.incognito ||
        await disabledSitesStorage.isDisabled(tab.url)) return;
    const url = await browser.tabs.sendMessage(tab.id, { type: 'renew-link', key });
    if (typeof url === 'string' && new URL(url).origin === new URL(tab.url).origin) {
      getFDownlyClient().sendRenewedLink(request, url);
    }
  }

  async function getCookiesForUrl(url: string): Promise<string | undefined> {
    try {
      const cookies = await browser.cookies.getAll({ url });
      if (!cookies || cookies.length === 0) return undefined;

      // Format as standard HTTP Cookie header
      const cookieStr = cookies
        .map((c) => `${c.name}=${c.value}`)
        .join('; ');

      return cookieStr || undefined;
    } catch (error) {
      console.error('[FDownly] Failed to read cookies for', url, error);
      return undefined;
    }
  }

  async function handleDownload(url: string, referrer?: string, suggestedFilename?: string) {
    // Check if FDownly is available
    const isMagnet = /^magnet:\?/i.test(url);
    const isAvailable = await isFDownlyReady();
    if (!isAvailable) {
      // The browser cannot download a magnet link itself.
      if (currentSettings?.fallbackToBrowser && !isMagnet) {
        browser.downloads.download({ url });
        return;
      }
      notifyNotReady();
      return;
    }

    await sendToFDownly(url, referrer, suggestedFilename);
  }

  /**
   * Hand a URL to the running app. Returns whether the app accepted it; if
   * not, the user has been told why.
   */
  async function sendToFDownly(url: string, referrer?: string, suggestedFilename?: string): Promise<boolean> {
    const client = getFDownlyClient();

    // Magnet links go to Add Torrent; they need no cookies or referrer.
    if (/^magnet:\?/i.test(url)) {
      const result = await client.openTorrent(url);
      if (!result.success) {
        browser.notifications.create({
          type: 'basic',
          iconUrl: 'icon/128.png',
          title: t('notify.failed'),
          message: describeError(result.error, t('error.torrent')),
        });
      }
      return result.success;
    }

    // Read browser cookies for this domain — enables session-authenticated downloads
    const cookies = await getCookiesForUrl(url);

    // Auto-detect HLS/DASH streaming URLs and route through the media pipeline
    // so the desktop app receives full media context (protocol, page title, etc.)
    const urlPath = url.split('?')[0].toLowerCase();
    const isHls = urlPath.endsWith('.m3u8') || urlPath.includes('.m3u8/');
    const isDash = urlPath.endsWith('.mpd') || urlPath.includes('.mpd/');

    if (isHls || isDash) {
      // Get page title from active tab for better filename
      let pageTitle: string | undefined;
      try {
        const tabs = await browser.tabs.query({ active: true, currentWindow: true });
        if (tabs[0]?.title) pageTitle = tabs[0].title;
      } catch { /* ignore */ }

      const result = await client.downloadMedia({
        media: {
          id: `manual-${Date.now()}`,
          page_url: referrer || '',
          page_title: pageTitle,
          master_url: url,
          protocol: isHls ? 'hls' : 'dash',
          variants: [],
          filename: suggestedFilename || undefined,
          cookies: cookies || undefined,
          referrer: referrer || undefined,
        },
        variant_index: undefined,
      });

      if (!result.success) {
        browser.notifications.create({
          type: 'basic',
          iconUrl: 'icon/128.png',
          title: t('notify.failed'),
          message: describeError(result.error, t('error.media')),
        });
      }
      return result.success;
    }

    // Regular file — open the download dialog in the desktop app
    const result = await client.showDialog({
      url,
      filename: suggestedFilename || extractFilename(url),
      referrer,
      cookies,
    });

    if (!result.success) {
      browser.notifications.create({
        type: 'basic',
        iconUrl: 'icon/128.png',
        title: t('notify.failed'),
        message: describeError(result.error, t('error.dialog')),
      });
    }
    return result.success;
  }

  /**
   * Handle bulk download — sends all URLs to the desktop app's batch dialog.
   */
  async function handleBatchDownload(urls: string[], referrer?: string) {
    const client = getFDownlyClient();

    const isAvailable = await isFDownlyReady();
    if (!isAvailable) {
      if (currentSettings?.fallbackToBrowser) {
        // Fallback: download each one via browser
        for (const url of urls) {
          browser.downloads.download({ url });
        }
        return;
      }
      notifyNotReady();
      return;
    }

    const result = await client.showBatchDialog({ urls, referrer });

    if (!result.success) {
      browser.notifications.create({
        type: 'basic',
        iconUrl: 'icon/128.png',
        title: t('notify.failed'),
        message: describeError(result.error, t('error.dialog')),
      });
    }
  }

  // ============================================================================
  // Badge Management
  // ============================================================================

  function updateBadge() {
    if (!actionApi) return; // Safety: no badge API available

    if (!currentSettings?.enabled) {
      actionApi.setBadgeText({ text: t('badge.off') });
      actionApi.setBadgeBackgroundColor({ color: '#6b7280' });
      return;
    }

    switch (connectionStatus) {
      case 'connected':
        actionApi.setBadgeText({ text: '' });
        break;
      case 'connecting':
        actionApi.setBadgeText({ text: '...' });
        actionApi.setBadgeBackgroundColor({ color: '#f59e0b' });
        break;
      case 'disconnected':
        actionApi.setBadgeText({ text: '!' });
        actionApi.setBadgeBackgroundColor({ color: '#ef4444' });
        break;
      case 'unpaired':
        actionApi.setBadgeText({ text: t('badge.pair') });
        actionApi.setBadgeBackgroundColor({ color: '#f59e0b' });
        break;
    }
  }

  // ============================================================================
  // Message Handling (from popup, content scripts)
  // ============================================================================

  interface Message {
    type: string;
    url?: string;
    referrer?: string;
    links?: string[];
    media?: DetectedMedia;
    request?: MediaDownloadRequest;
    format_id?: string;
    prefetch?: boolean;
  }

  browser.runtime.onMessage.addListener((message: unknown, sender, sendResponse) => {
    const msg = message as Message;

    switch (msg.type) {
      case 'get-status':
        (async () => {
          await ready;
          const client = getFDownlyClient({
            port: currentSettings?.port || 7899,
          });
          const access = await client.checkAccess();
          lastReadiness = access;

          // Sync connection status based on actual reachability and pairing
          if (access === 'ready' && connectionStatus !== 'connected') {
            connectionStatus = 'connected';
            updateBadge();
          } else if (access === 'unpaired') {
            markUnpaired();
          } else if (access === 'not-running' && connectionStatus !== 'disconnected') {
            connectionStatus = 'disconnected';
            updateBadge();
          }

          sendResponse({
            enabled: currentSettings?.enabled,
            connected: access === 'ready',
            connectionStatus: access === 'ready' ? 'connected' : connectionStatus,
          });
        })();
        return true;

      case 'add-download':
        (async () => {
          await ready;
          try {
            const client = getFDownlyClient();
            const isAvailable = await isFDownlyReady();

            if (!isAvailable) {
              sendResponse({
                success: false,
                error: t(lastReadiness === 'unpaired' ? 'error.pairFirst' : 'error.notRunning'),
              });
              return;
            }

            // Open dialog in the desktop app (never auto-start)
            const result = await client.showDialog({
              url: msg.url || '',
              referrer: msg.referrer,
            });

            sendResponse({
              success: result.success,
              error: result.error,
            });
          } catch (error) {
            sendResponse({ success: false, error: (error as Error).message });
          }
        })();
        return true;

      // A magnet link clicked on a page. If FDownly cannot take it, the page
      // hands the link to the browser as usual.
      case 'open-magnet':
        (async () => {
          await ready;
          try {
            if (!currentSettings?.enabled || !(await isFDownlyReady())) {
              sendResponse({ success: false });
              return;
            }
            const result = await getFDownlyClient().openTorrent(msg.url || '');
            sendResponse({ success: result.success });
          } catch {
            sendResponse({ success: false });
          }
        })();
        return true;

      case 'connect':
        (async () => {
          await ready;
          await connectToFDownly();
          sendResponse({ connected: connectionStatus === 'connected', connectionStatus });
        })();
        return true;

      case 'all-links':
        // Handle links from content script — open batch dialog
        if (msg.links && Array.isArray(msg.links) && msg.links.length > 0) {
          const links = msg.links;
          ready.then(() => handleBatchDownload(links, sender.tab?.url)).then(() => {
            if (sender.tab?.id) {
              browser.tabs.sendMessage(sender.tab.id, { type: 'show-toast', count: msg.links!.length }).catch(() => {});
            }
          });
        }
        return true;

      // ==================================================================
      // Media detection & download (from content script video detector)
      // ==================================================================

      case 'content-script-ready':
        // Content script just loaded — flush any buffered stream URLs for this tab
        if (sender.tab?.id != null) {
          const tabId = sender.tab.id;
          const pending = pendingStreamUrls.get(tabId);
          if (pending && pending.length > 0) {
            console.log('[FDownly] Flushing', pending.length, 'buffered streams for tab', tabId);
            for (const item of pending) {
              notifyContentScript(tabId, item.url, item.protocol);
            }
            pendingStreamUrls.delete(tabId);
          }
          sendResponse({ ok: true });
        } else {
          sendResponse({ ok: true });
        }
        return true;


      case 'social-resolve':
      case 'social-download':
      case 'social-open':
        // The video button (lib/social-overlay.ts) → FDownly desktop resolves + downloads.
        // Only the page link is sent; never the user's cookies.
        (async () => {
          try {
            await ready;
            if (!currentSettings?.enabled || !msg.url || matchesExclusion(msg.url, currentSettings.disabledSites)) {
              sendResponse({ success: false, error: t('error.pageOff') });
              return;
            }
            const client = getFDownlyClient({ port: currentSettings?.port || 7899 });
            sendResponse(await client.social(
              msg.type === 'social-resolve' ? 'resolve' : msg.type === 'social-open' ? 'open' : 'download',
              { url: msg.url || '', format_id: msg.format_id, prefetch: msg.prefetch },
            ));
          } catch (error) {
            const timeout = (error as Error).name === 'TimeoutError';
            sendResponse({ success: false, error: t((error as Error).name === 'UnauthorizedError' ? 'error.pairFirst' : timeout ? 'error.timeout' : 'error.notRunning') });
          }
        })();
        return true;

      case 'media-detected':
        // Content script detected media on a page — log it
        if (msg.media) {
          console.log(
            '[FDownly] Media detected:',
            msg.media.protocol,
            msg.media.master_url,
            msg.media.variants?.length ?? 0,
            'variants',
          );
        }
        sendResponse({ success: true });
        return true;

      case 'media-download':
        // Content script requests downloading detected media
        (async () => {
          await ready;
          if (!msg.request) {
            sendResponse({ success: false, error: 'No download request provided' });
            return;
          }
          try {
            const client = getFDownlyClient();
            const isAvailable = await isFDownlyReady();
            if (!isAvailable) {
              // Fallback: for direct media, try opening as a regular download dialog
              if (msg.request.media.protocol === 'direct') {
                await handleDownload(
                  msg.request.media.master_url,
                  msg.request.media.referrer,
                  msg.request.media.filename || undefined,
                );
                sendResponse({ success: true });
              } else {
                sendResponse({
                  success: false,
                  error: t(lastReadiness === 'unpaired' ? 'error.pairFirst' : 'error.notRunning'),
                });
              }
              return;
            }

            // Send media download request to desktop app
            const result = await client.downloadMedia(msg.request);
            sendResponse({
              success: result.success,
              error: result.error,
            });
          } catch (error) {
            sendResponse({ success: false, error: (error as Error).message });
          }
        })();
        return true;

      default:
        return true;
    }
  });

  // Initialize
  init();
});
