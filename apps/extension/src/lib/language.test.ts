import { beforeEach, expect, it, vi } from 'vitest';

/** Extension storage shared by "pages": a write reaches every watcher, as in a browser. */
const stored = new Map<string, unknown>();
const watchers = new Set<(value: unknown) => void>();
vi.mock('wxt/storage', () => ({
  storage: {
    getItem: async (key: string) => stored.get(key) ?? null,
    setItem: async (key: string, value: unknown) => {
      stored.set(key, value);
      if (key === 'local:language') watchers.forEach((watcher) => watcher(value));
    },
    watch: (key: string, watcher: (value: unknown) => void) => {
      if (key === 'local:language') watchers.add(watcher);
      return () => watchers.delete(watcher);
    },
  },
}));

/** One page or script of the extension, with its own copy of the modules. */
async function openPage(browserLanguage: string) {
  vi.resetModules();
  vi.stubGlobal('navigator', { language: browserLanguage });
  const language = await import('./language');
  const { t } = await import('./ui-text');
  const page = await import('./page-text');
  const { FDownlyClient } = await import('./api-client');
  await language.startLanguage();
  return { ...language, t, page, client: new FDownlyClient({ port: 7899 }) };
}

function appAnswers(body: string) {
  vi.stubGlobal('fetch', async () => new Response(body));
}

beforeEach(() => {
  stored.clear();
  watchers.clear();
});

it('uses the browser language only until the app has said its own', async () => {
  const page = await openPage('fr-CA');
  expect(page.t('popup.settings')).toBe('Paramètres de l’extension');

  appAnswers('{"language":"es"}');
  expect(await page.client.ping()).toBe(true);
  expect(page.t('popup.settings')).toBe('Configuración de la extensión');

  // Kept for the next page, also when the app is closed.
  const later = await openPage('fr-CA');
  expect(later.language()).toBe('es');
});

it('every open page follows a change made in the app', async () => {
  appAnswers('{"language":"en"}');
  const popup = await openPage('en-US');
  const redraw = vi.fn();
  popup.onLanguageChange(redraw);
  const other = await openPage('en-US');

  appAnswers('{"language":"fa"}');
  await other.client.ping();
  expect(popup.language()).toBe('fa');
  expect(redraw).toHaveBeenCalledOnce();
});

it('keeps the language when an older app does not say it', async () => {
  const page = await openPage('ru');
  appAnswers('pong');
  expect(await page.client.ping()).toBe(true);
  expect(page.language()).toBe('ru');
  expect(stored.size).toBe(0);
});

it.each([
  ['zh-CN', 'zh-CN'], ['zh', 'zh-CN'], ['fa-IR', 'fa'], ['es-419', 'es'], ['de-AT', 'de'], ['nl', 'en'],
  ['pt', 'pt-BR'], ['pt-br', 'pt-BR'], ['ar-EG', 'ar'], ['hi-IN', 'hi'], ['id-ID', 'id'], ['toString', 'en'],
])('reads %s as %s', async (code, expected) => {
  const { supportedLanguage } = await openPage('en');
  expect(supportedLanguage(code)).toBe(expected);
});

it('fills in values and picks the plural form of the language', async () => {
  const { page, setAppLanguage } = await openPage('en');
  expect(page.t('menu.qualities', { count: 1 })).toBe('1 quality');
  expect(page.t('menu.qualities', { count: 5 })).toBe('5 qualities');
  await setAppLanguage('ru');
  expect([1, 3, 5].map((count) => page.t('menu.qualities', { count }))).toEqual(['1 вариант', '3 варианта', '5 вариантов']);
  await setAppLanguage('zh-CN');
  expect(page.t('menu.qualities', { count: 1 })).toBe('1 种画质');
});

it('keeps sizes in one piece in right-to-left text', async () => {
  const { t, setAppLanguage } = await openPage('en');
  const values = { done: '3.17 GB', total: '5.49 GB' };
  expect(t('popup.sizeOf', values)).toBe('3.17 GB of 5.49 GB');
  await setAppLanguage('fa');
  expect(t('popup.sizeOf', values)).toBe('\u20683.17 GB\u2069 از \u20685.49 GB\u2069');
});

it('switches between the new languages and isolates Arabic values', async () => {
  const { t, setAppLanguage } = await openPage('pt-PT');
  expect(t('popup.settings')).toBe('Configurações da extensão');
  for (const [code, label] of [
    ['de', 'Erweiterungseinstellungen'],
    ['hi', 'एक्सटेंशन की सेटिंग्स'],
    ['id', 'Pengaturan ekstensi'],
    ['ar', 'إعدادات الإضافة'],
  ]) {
    await setAppLanguage(code);
    expect(t('popup.settings')).toBe(label);
  }
  expect(t('popup.sizeOf', { done: '1 GB', total: '2 GB' })).toBe('\u20681 GB\u2069 من \u20682 GB\u2069');
});

it('translates what the app words in English, and leaves technical text alone', async () => {
  const { page } = await openPage('es');
  expect(page.formatLabel('360p · single file')).toBe('360p · un solo archivo');
  expect(page.formatLabel('1080p · H.264')).toBe('1080p · H.264');
  expect(page.errorText("Unknown error: YouTube: this live stream has not started yet")).toBe(
    'Esta transmisión en directo aún no ha empezado.',
  );
  expect(page.errorText('HTTP 403')).toBe('HTTP 403');
});
