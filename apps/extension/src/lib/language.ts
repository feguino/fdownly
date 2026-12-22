/**
 * The extension speaks the desktop app's language, always. There is no language
 * setting here: the app tells its language each time the extension reaches it
 * (`/ping`, even before pairing) and over the WebSocket when it changes. The
 * last answer is kept, so it also holds while the app is closed. Until the
 * first contact the browser's language is used.
 */
import { storage } from 'wxt/storage';

const LANGUAGE_KEY = 'local:language';

/** The app's languages (apps/desktop/src/i18n/config.ts), with its font stacks. */
export const LANGUAGES = {
  'pt-BR': { nativeName: 'Português (Brasil)', flag: 'br', dir: 'ltr', font: null },
  de: { nativeName: 'Deutsch', flag: 'de', dir: 'ltr', font: null },
  hi: { nativeName: 'हिन्दी', flag: 'in', dir: 'ltr', font: null },
  id: { nativeName: 'Bahasa Indonesia', flag: 'id', dir: 'ltr', font: null },
  ar: { nativeName: 'العربية', flag: 'sa', dir: 'rtl', font: '"Vazirmatn Variable", system-ui, sans-serif' },
  en: { nativeName: 'English', flag: 'us', dir: 'ltr', font: null },
  es: { nativeName: 'Español', flag: 'es', dir: 'ltr', font: null },
  fr: { nativeName: 'Français', flag: 'fr', dir: 'ltr', font: null },
  ru: { nativeName: 'Русский', flag: 'ru', dir: 'ltr', font: null },
  fa: { nativeName: 'فارسی', flag: 'ir', dir: 'rtl', font: '"Vazirmatn Variable", system-ui, sans-serif' },
  'zh-CN': {
    nativeName: '简体中文',
    flag: 'cn',
    dir: 'ltr',
    font: '"Noto Sans SC", "PingFang SC", "Microsoft YaHei", "Hiragino Sans GB", "Source Han Sans", sans-serif',
  },
} as const;

export type Language = keyof typeof LANGUAGES;

const DEFAULT: Language = 'en';

/** The supported language for a BCP-47 code: "fr-CA" → "fr", "zh" → "zh-CN". */
export function supportedLanguage(code: string): Language {
  if (Object.hasOwn(LANGUAGES, code)) return code as Language;
  const base = code.split(/[-_]/)[0].toLowerCase();
  if (base === 'pt') return 'pt-BR';
  if (base === 'zh') return 'zh-CN';
  return Object.hasOwn(LANGUAGES, base) ? (base as Language) : DEFAULT;
}

let current: Language = DEFAULT;
const listeners = new Set<() => void>();

export function language(): Language {
  return current;
}

function use(next: Language) {
  if (next === current) return;
  current = next;
  for (const listener of listeners) listener();
}

export function onLanguageChange(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Load the language and follow it. Call once per page or script, before showing text. */
export async function startLanguage(): Promise<void> {
  use(supportedLanguage(navigator.language ?? DEFAULT));
  storage.watch<string>(LANGUAGE_KEY, (code) => code && use(supportedLanguage(code)));
  const known = await storage.getItem<string>(LANGUAGE_KEY).catch(() => null);
  if (known) use(supportedLanguage(known));
}

/** The app said which language it uses. Every open page and script follows. */
export async function setAppLanguage(code: unknown): Promise<void> {
  // Apps before 1.13.1 do not say.
  if (typeof code !== 'string' || !code) return;
  try {
    const next = supportedLanguage(code);
    if ((await storage.getItem<string>(LANGUAGE_KEY)) !== next) await storage.setItem(LANGUAGE_KEY, next);
    use(next);
  } catch (error) {
    console.warn('[FDownly] Could not keep the language:', error);
  }
}
