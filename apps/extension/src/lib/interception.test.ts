/**
 * Runs the real background script against a fake browser and a fake desktop
 * app. The rule under test: the browser's download is cancelled only after
 * FDownly has accepted it.
 */
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';

interface Item {
  id: number;
  url: string;
  mime?: string;
  filename?: string;
  byExtensionId?: string;
  referrer?: string;
}

const calls: string[] = [];
const app = { running: true, dialogStatus: 200, canFetch: true, canFetchStatus: 200 };
/** State of the browser's download by the time FDownly has answered. */
let browserState = 'in_progress';
/** Its state once the file has been offered. */
let stateAfterOffer: string | undefined;
let onCreated: ((item: Item) => Promise<void>) | undefined;

const event = { addListener: () => {} };

vi.mock('wxt/sandbox', () => ({ defineBackground: (main: () => void) => main }));
vi.mock('wxt/storage', () => ({
  storage: {
    getItem: async (key: string) => (key === 'local:pairingToken' ? 'token' : null),
    watch: () => () => {},
  },
}));

beforeAll(async () => {
  vi.spyOn(console, 'log').mockImplementation(() => {});
  vi.spyOn(console, 'error').mockImplementation(() => {});
  vi.stubGlobal('browser', {
    action: { setBadgeText: () => {}, setBadgeBackgroundColor: () => {} },
    alarms: { create: () => {}, onAlarm: event },
    contextMenus: { create: () => {}, removeAll: async () => {}, onClicked: event },
    cookies: { getAll: async () => [] },
    downloads: {
      onCreated: { addListener: (f: typeof onCreated) => (onCreated = f) },
      search: async ({ id }: { id: number }) => [{ id, state: browserState }],
      cancel: async () => calls.push('cancel'),
      erase: async () => calls.push('erase'),
      download: async () => calls.push('second browser download'),
    },
    notifications: { create: () => calls.push('notify') },
    runtime: { getManifest: () => ({ version: '0' }), onInstalled: event, onStartup: event, onMessage: event, sendMessage: async () => {} },
    tabs: { onRemoved: event, onUpdated: event, query: async () => [], sendMessage: async () => {} },
    webRequest: { onBeforeRequest: event, onHeadersReceived: event },
  });
  vi.stubGlobal(
    'WebSocket',
    class {
      onerror?: () => void;
      constructor() {
        setTimeout(() => this.onerror?.());
      }
    },
  );
  vi.stubGlobal('fetch', async (url: string) => {
    if (!app.running) throw new Error('connection refused');
    if (url.endsWith('/api/can-fetch')) {
      return new Response(JSON.stringify({ can_fetch: app.canFetch }), { status: app.canFetchStatus });
    }
    if (!url.endsWith('/api/show-dialog')) return new Response('{}');
    calls.push('offer');
    browserState = stateAfterOffer ?? browserState;
    return new Response(JSON.stringify({ success: true }), { status: app.dialogStatus });
  });

  const background = (await import('@/entrypoints/background')).default as unknown as () => void;
  background();
  // Not later: the browser drops the event that started the script otherwise.
  expect(onCreated).toBeDefined();
});

beforeEach(() => {
  calls.length = 0;
  app.running = true;
  app.dialogStatus = 200;
  app.canFetch = true;
  app.canFetchStatus = 200;
  browserState = 'in_progress';
  stateAfterOffer = undefined;
});

const zip: Item = { id: 1, url: 'https://example.com/a.zip', mime: 'application/zip' };

describe('download interception', () => {
  it.each([
    { url: 'https://example.com/reporte/ingresos/imprimir', mime: 'application/pdf' },
    { url: 'https://example.com/export?name=report.pdf', filename: 'report.pdf', mime: 'application/octet-stream' },
    { url: 'https://example.com/report.pdf', mime: 'application/pdf', byExtensionId: 'pdf-viewer' },
    { url: 'https://example.com/report.pdf', mime: 'application/pdf', referrer: 'moz-extension://viewer/page' },
  ])('keeps the original PDF save for $url', async (item) => {
    await onCreated!({ id: 3, ...item });
    expect(calls).toEqual([]);
  });

  it('still hands direct PDF links with query parameters to FDownly', async () => {
    await onCreated!({ id: 4, url: 'https://example.com/report.PDF?v=2', mime: 'application/pdf' });
    expect(calls).toEqual(['offer', 'cancel', 'erase']);
  });

  it('cancels the browser download after FDownly accepts it', async () => {
    await onCreated!(zip);
    expect(calls).toEqual(['offer', 'cancel', 'erase']);
  });

  it.each([401, 400, 500])('keeps the browser download when FDownly answers %i', async (status) => {
    app.dialogStatus = status;
    await onCreated!(zip);
    expect(calls).toEqual(['offer', 'notify']);
  });

  it('keeps the browser download when FDownly is not running', async () => {
    app.running = false;
    await onCreated!(zip);
    expect(calls).toEqual([]);
  });

  it.each(['blob:https://example.com/1b2c', 'data:application/pdf;base64,AAAA'])(
    'leaves %s to the browser',
    async (url) => {
      await onCreated!({ id: 2, url, mime: 'application/pdf' });
      expect(calls).toEqual([]);
    },
  );

  it('leaves a file to the browser when the app would get a web page', async () => {
    app.canFetch = false;
    await onCreated!({
      id: 5,
      url: 'https://example-my.sharepoint.com/personal/a/_layouts/15/download.aspx?UniqueId=1',
      mime: 'application/octet-stream',
    });
    expect(calls).toEqual([]);
  });

  it('works with an app that has no such check', async () => {
    app.canFetchStatus = 404;
    await onCreated!(zip);
    expect(calls).toEqual(['offer', 'cancel', 'erase']);
  });

  it('does not offer a file the browser already saved', async () => {
    browserState = 'complete';
    await onCreated!(zip);
    expect(calls).toEqual([]);
  });

  it('keeps a file the browser finished in the meantime', async () => {
    stateAfterOffer = 'complete';
    await onCreated!(zip);
    expect(calls).toEqual(['offer']);
  });
});
