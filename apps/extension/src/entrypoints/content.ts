import { defineContentScript } from 'wxt/sandbox';
import { VideoDetector } from '@/lib/video-detector';
import { VideoOverlayManager } from '@/lib/video-overlay';
import { resolveHlsVariants } from '@/lib/hls-parser';
import { SocialOverlay } from '@/lib/social-overlay';
import { isSocialPage } from '@/lib/social-links';
import { showPageToast } from '@/lib/page-toast';
import { matchesExclusion } from '@/lib/site-rules';
import { onLanguageChange, startLanguage } from '@/lib/language';
import { t } from '@/lib/page-text';
import { settingsStorage } from '@/lib/storage';
import type { DetectedMedia, MediaDownloadRequest } from '@/lib/media-types';

/**
 * Content script for detecting downloadable links on web pages
 * and showing modern toast notifications when downloads are sent to FDownly.
 */
export default defineContentScript({
  matches: ['<all_urls>'],
  runAt: 'document_idle',
  
  main() {
    console.log('[FDownly] Content script loaded');

    // Patterns for common downloadable file types
    const DOWNLOAD_PATTERNS = [
      // Archives
      /\.(zip|rar|7z|tar|gz|bz2|xz)$/i,
      // Executables
      /\.(exe|msi|dmg|pkg|deb|rpm|appimage)$/i,
      // Videos
      /\.(mp4|mkv|avi|mov|webm|m4v|flv|wmv)$/i,
      // Audio
      /\.(mp3|flac|wav|m4a|aac|ogg|wma)$/i,
      // Documents
      /\.(pdf|doc|docx|xls|xlsx|ppt|pptx)$/i,
      // Images (large)
      /\.(iso|img|bin)$/i,
      // Torrents
      /\.(torrent)$/i,
    ];

    /**
     * Check if a URL is potentially downloadable
     */
    function isDownloadableUrl(url: string): boolean {
      try {
        const urlObj = new URL(url);
        const pathname = urlObj.pathname.toLowerCase();
        return DOWNLOAD_PATTERNS.some(pattern => pattern.test(pathname));
      } catch {
        return false;
      }
    }

    /**
     * Extract file info from a URL
     */
    function extractFileInfo(url: string): { filename: string; extension: string } | null {
      try {
        const urlObj = new URL(url);
        const pathname = urlObj.pathname;
        const filename = decodeURIComponent(pathname.split('/').pop() || '');
        const extension = filename.split('.').pop()?.toLowerCase() || '';
        return { filename, extension };
      } catch {
        return null;
      }
    }

    /**
     * Get all downloadable links on the page
     */
    function getAllDownloadableLinks(): Array<{
      url: string;
      filename: string;
      text: string;
    }> {
      const links: Array<{ url: string; filename: string; text: string }> = [];
      const seenUrls = new Set<string>();

      document.querySelectorAll('a[href]').forEach((element) => {
        const anchor = element as HTMLAnchorElement;
        const href = anchor.href;

        if (!href || seenUrls.has(href)) return;

        if (isDownloadableUrl(href)) {
          seenUrls.add(href);
          const fileInfo = extractFileInfo(href);
          links.push({
            url: href,
            filename: fileInfo?.filename || href,
            text: anchor.textContent?.trim() || fileInfo?.filename || 'Download',
          });
        }
      });

      return links;
    }

    /**
     * Get all <a href> links within the current text selection.
     * Returns unique, absolute URLs from any anchor elements that
     * are fully or partially inside the selection range.
     */
    function getSelectedLinks(): string[] {
      const selection = window.getSelection();
      if (!selection || selection.isCollapsed || selection.rangeCount === 0) {
        return [];
      }

      const urls = new Set<string>();

      for (let i = 0; i < selection.rangeCount; i++) {
        const range = selection.getRangeAt(i);
        const container = range.commonAncestorContainer;

        // If the container itself is an element, search within it
        const root = container.nodeType === Node.ELEMENT_NODE
          ? container as Element
          : container.parentElement;

        if (!root) continue;

        // Find all anchors inside the common ancestor
        const anchors = root.querySelectorAll('a[href]');
        anchors.forEach((el) => {
          const anchor = el as HTMLAnchorElement;
          // Check if the anchor intersects with the selection range
          if (selection.containsNode(anchor, true) && anchor.href) {
            try {
              // Validate it's a proper http(s) URL
              const url = new URL(anchor.href);
              if (url.protocol === 'http:' || url.protocol === 'https:') {
                urls.add(anchor.href);
              }
            } catch {
              // Invalid URL, skip
            }
          }
        });

        // Also check: if the selection contains raw text that looks like URLs
        const selectedText = selection.toString();
        const urlRegex = /https?:\/\/[^\s<>"')\]]+/gi;
        let match;
        while ((match = urlRegex.exec(selectedText)) !== null) {
          try {
            const url = new URL(match[0]);
            if (url.protocol === 'http:' || url.protocol === 'https:') {
              urls.add(match[0]);
            }
          } catch {
            // Invalid URL fragment, skip
          }
        }
      }

      return Array.from(urls);
    }

    // ========================================================================
    // In-page Toast Notification
    // ========================================================================

    /** Toast for links handed to the app, which opens a dialog to confirm them. */
    function showFDownlyToast(count: number, overFullscreen = false) {
      if (count === 1) showPageToast('sent', t('toast.sent'), t('toast.sentHint'), overFullscreen);
      else showPageToast('sent', t('toast.links', { count }), t('toast.linksHint'));
    }

    // ========================================================================
    // Link click handler & message handling
    // ========================================================================

    /**
     * Handle right-click on links to prepare context for context menu
     */
    function setupLinkClickHandler() {
      document.addEventListener('contextmenu', (event) => {
        const target = event.target as HTMLElement;
        const anchor = target.closest('a[href]') as HTMLAnchorElement | null;
        
        if (anchor?.href) {
          // Store the link info for potential context menu action
          browser.storage.local.set({
            lastRightClickLink: {
              url: anchor.href,
              text: anchor.textContent?.trim() || '',
              referrer: window.location.href,
            },
          });
        }
      });
    }

    /**
     * Send clicked magnet links to FDownly's Add Torrent dialog. If FDownly is
     * not running or not paired, open the link as the browser would have.
     */
    function setupMagnetClickHandler() {
      document.addEventListener(
        'click',
        (event) => {
          if (event.defaultPrevented || event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
          if (!extensionEnabled || matchesExclusion(window.location.href, rules)) return;
          const anchor = (event.target as Element | null)?.closest?.('a[href]') as HTMLAnchorElement | null;
          const href = anchor?.href ?? '';
          if (!/^magnet:\?/i.test(href)) return;
          event.preventDefault();
          event.stopPropagation();
          browser.runtime
            .sendMessage({ type: 'open-magnet', url: href })
            .then((r) => {
              if (!(r as { success?: boolean } | undefined)?.success) window.location.href = href;
            })
            .catch(() => {
              window.location.href = href;
            });
        },
        true,
      );
    }

    /**
     * Listen for messages from background script
     */
    interface Message {
      type: string;
    }

    browser.runtime.onMessage.addListener((message: unknown, _sender, sendResponse) => {
      const renewal = message as { type?: string; key?: string };
      if (renewal?.type === 'renew-link' && renewal.key && window === window.top) {
        void matchingLink(renewal.key).then(sendResponse, () => sendResponse(null));
        return true;
      }
      const msg = message as Message;
      
      switch (msg.type) {
        case 'get-all-links': {
          const links = getAllDownloadableLinks();
          // Send links to background for batch download
          browser.runtime.sendMessage({
            type: 'all-links',
            links: links.map(l => l.url),
          });
          sendResponse({ count: links.length });
          return true;
        }

        case 'get-selected-links': {
          const selectedLinks = getSelectedLinks();
          sendResponse({ links: selectedLinks });
          return true;
        }

        case 'get-page-info':
          sendResponse({
            title: document.title,
            url: window.location.href,
            hostname: window.location.hostname,
          });
          return true;

        case 'ping':
          sendResponse({ pong: true });
          return true;

        case 'show-toast': {
          const toastMsg = message as Message & { count?: number };
          showFDownlyToast(toastMsg.count || 1);
          sendResponse({ ok: true });
          return true;
        }
          
        default:
          return true;
      }
    });

    // Initialize
    setupLinkClickHandler();
    setupMagnetClickHandler();

    // Notify background we're ready — triggers delivery of any
    // stream URLs caught by webRequest before we loaded.
    browser.runtime.sendMessage({ type: 'content-script-ready' }).catch(() => {});

    // ========================================================================
    // Video Detection & Overlay
    // ========================================================================

    // Detection runs only while this page is not excluded (lib/site-rules.ts)
    // and the extension is enabled. Rules are re-checked when settings change
    // and when a single-page app changes the URL; turning off removes every
    // overlay and drops all detected media, so nothing reaches FDownly.
    let showButtonInFullscreen = false;
    let overlayManager: VideoOverlayManager | null = null;
    let detector: VideoDetector | null = null;

    const createOverlayManager = () => new VideoOverlayManager((request: MediaDownloadRequest) => {
      browser.runtime.sendMessage({
        type: 'media-download',
        request,
      }).catch((err) => {
        console.error('[FDownly] Failed to send media download request:', err);
      });
      showFDownlyToast(1, showButtonInFullscreen);
    }, () => showButtonInFullscreen);

    const createDetector = (overlays: VideoOverlayManager) => new VideoDetector({
      onDetected: async (media: DetectedMedia) => {
        if (detector === null) return; // stopped while variants were resolving
        console.log('[FDownly] Media detected:', media.protocol, media.master_url);

        let variants = media.variants;
        if (media.protocol === 'hls' && variants.length === 0) {
          try {
            variants = await resolveHlsVariants(
              media.master_url,
              media.cookies,
              media.referrer,
            );
            media.variants = variants;
          } catch (err) {
            console.warn('[FDownly] Failed to resolve HLS variants:', err);
          }
        }

        if (detector === null) return;
        overlays.addOverlay(media, variants);

        browser.runtime.sendMessage({
          type: 'media-detected',
          media,
        }).catch(() => {});
      },
      minDuration: 8,
      observeDOM: true,
    });

    let social: SocialOverlay | null = null;
    function startMedia() {
      const wanted = window === window.top && isSocialPage(location.href);
      // Moving within a site can lead to a page of the other kind.
      if (wanted ? detector : social) stopMedia();
      if (detector || social) return;
      if (wanted) {
        social = new SocialOverlay(showPageToast, () => showButtonInFullscreen);
        return;
      }
      overlayManager = createOverlayManager();
      detector = createDetector(overlayManager);
      detector.start();
    }

    function stopMedia() {
      social?.destroy();
      social = null;
      detector?.destroy();
      overlayManager?.destroy();
      detector = null;
      overlayManager = null;
    }

    let rules: string[] = [];
    let extensionEnabled = true;
    function applyRules() {
      const excluded = !extensionEnabled || matchesExclusion(window.location.href, rules);
      if (excluded) stopMedia();
      else startMedia();
    }

    onLanguageChange(() => {
      social?.relabel();
      overlayManager?.relabel();
    });
    Promise.all([settingsStorage.get(), startLanguage()]).then(([settings]) => {
      rules = settings.disabledSites;
      extensionEnabled = settings.enabled;
      showButtonInFullscreen = settings.showButtonInFullscreen ?? false;
      applyRules();
    });
    settingsStorage.watch((settings) => {
      if (!settings) return;
      rules = settings.disabledSites;
      extensionEnabled = settings.enabled;
      showButtonInFullscreen = settings.showButtonInFullscreen ?? false;
      applyRules();
      social?.refresh();
      overlayManager?.refresh();
    });

    // Single-page apps change the URL without reloading this script.
    let lastHref = window.location.href;
    const hrefTimer = window.setInterval(() => {
      if (window.location.href !== lastHref) {
        lastHref = window.location.href;
        applyRules();
        social?.refresh();
      }
    }, 1000);

    // ========================================================================
    // MAIN-world media hook listener
    //
    // The early content script (content-early.ts) injects media-hook.js into
    // the MAIN world at document_start. That script hooks fetch(), XHR,
    // URL.createObjectURL(MediaSource), and SourceBuffer — and communicates
    // back to us here via window.postMessage().
    // ========================================================================

    window.addEventListener('message', (event) => {
      if (event.source !== window) return;
      if (!event.data || event.data.source !== 'fdownly-media-hook') return;

      const { type: msgType, url, protocol } = event.data;

      if (msgType === 'media-url-detected' && url) {
        // The MAIN-world hook detected a media URL via fetch/XHR interception
        detector?.injectStreamUrl(url, protocol);
      }

      if (msgType === 'mse-blob-created') {
        // A MediaSource was created — the page uses MSE for video.
        // The manifest URL will come from fetch/XHR hooks or webRequest.
        console.log('[FDownly] MSE blob detected — streams will be caught by network hooks');
      }
    });

    // ========================================================================
    // Messages from background: stream detection + context menu video lookup
    // ========================================================================

    browser.runtime.onMessage.addListener((message: unknown, _sender, sendResponse) => {
      const msg = message as { type: string; url?: string; protocol?: string; x?: number; y?: number };

      if (msg.type === 'stream-detected' && msg.url) {
        // Background's webRequest detected a stream URL — inject it into the detector
        // Pass protocol hint if background already classified it
        detector?.injectStreamUrl(msg.url, msg.protocol as any);
        sendResponse({ ok: true });
        return true;
      }

      if (msg.type === 'get-video-at-point') {
        // Context menu "Download Video" — find detected media near click point
        const x = msg.x ?? 0;
        const y = msg.y ?? 0;
        let media = detector?.getMediaNearPoint(x, y) ?? null;
        if (!media) {
          media = detector?.getAnyDetectedMedia() ?? null;
        }
        if (media) {
          const request: MediaDownloadRequest = {
            media,
            variant_index: undefined,
          };
          sendResponse({ request });
        } else {
          sendResponse({ request: null });
        }
        return true;
      }

      // Not handled here — let other listeners handle (the types only know `true`)
      return false as unknown as true;
    });

    // Store last right-click position for context menu video lookup
    document.addEventListener('contextmenu', (e) => {
      // Save last right-click coordinates in extension storage for the background
      browser.storage.local.set({
        lastRightClick: { x: e.clientX, y: e.clientY },
      });
    });

    // Clean up on page unload
    window.addEventListener('beforeunload', () => {
      window.clearInterval(hrefTimer);
      stopMedia();
    });
  },
});


// Inspect only this page. No link list or page contents leave the tab.
async function matchingLink(key: string): Promise<string | null> {
  const urls = new Set<string>();
  for (const anchor of document.links) {
    if (anchor.origin === location.origin && anchor.protocol === 'https:' && anchor.search
        && !anchor.username && !anchor.password) urls.add(anchor.href.split('#')[0]);
    if (urls.size > 1000) return null;
  }
  const matches = await Promise.all([...urls].map(async (url) => {
    const path = url.split('?')[0];
    const digest = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(path));
    const hex = Array.from(new Uint8Array(digest), b => b.toString(16).padStart(2, '0')).join('');
    return hex === key ? url : null;
  }));
  const found = matches.filter(Boolean);
  return found.length === 1 ? found[0] : null;
}
