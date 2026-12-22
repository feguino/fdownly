/**
 * Locale registry — the single source of truth for which languages the app
 * supports. Adding a language is a two-step change:
 *   1. Add an entry here (code, names, text direction, default font key).
 *   2. Add `locales/<code>/translation.json` and register it in `index.ts`.
 *
 * See `docs/TRANSLATING.md` for the contributor workflow.
 */

export type TextDirection = "ltr" | "rtl";

export interface LocaleMeta {
  /** BCP-47 code, e.g. "en", "fa", "zh-CN". */
  code: string;
  /** English name, for documentation and search. */
  name: string;
  /** Endonym — the language's own name, shown in the language picker. */
  nativeName: string;
  flag: string;
  /** Layout direction. */
  dir: TextDirection;
  /** Default font key (see `fonts.ts`). Used unless the user overrides it. */
  font: string;
}

export const LOCALES: LocaleMeta[] = [
  { code: "en", name: "English", nativeName: "English", flag: "us", dir: "ltr", font: "geist" },
  { code: "es", name: "Spanish", nativeName: "Español", flag: "es", dir: "ltr", font: "geist" },
  { code: "fr", name: "French", nativeName: "Français", flag: "fr", dir: "ltr", font: "geist" },
  { code: "ru", name: "Russian", nativeName: "Русский", flag: "ru", dir: "ltr", font: "geist" },
  { code: "fa", name: "Persian", nativeName: "فارسی", flag: "ir", dir: "rtl", font: "vazirmatn" },
  { code: "zh-CN", name: "Chinese (Simplified)", nativeName: "简体中文", flag: "cn", dir: "ltr", font: "cjk" },
  { code: "pt-BR", name: "Portuguese (Brazil)", nativeName: "Português (Brasil)", flag: "br", dir: "ltr", font: "geist" },
  { code: "de", name: "German", nativeName: "Deutsch", flag: "de", dir: "ltr", font: "geist" },
  { code: "hi", name: "Hindi", nativeName: "हिन्दी", flag: "in", dir: "ltr", font: "system" },
  { code: "id", name: "Indonesian", nativeName: "Bahasa Indonesia", flag: "id", dir: "ltr", font: "geist" },
  { code: "ar", name: "Arabic", nativeName: "العربية", flag: "sa", dir: "rtl", font: "vazirmatn" },
];

export const DEFAULT_LOCALE = "en";

const LOCALE_MAP = new Map(LOCALES.map((locale) => [locale.code, locale]));

/** Resolve a locale by code, falling back to the default. Accepts region
 *  variants by trimming to the base language (e.g. "fa-IR" → "fa"). */
export function getLocale(code: string | null | undefined): LocaleMeta {
  const base = (code || DEFAULT_LOCALE).split(/[-_]/)[0].toLowerCase();
  const resolved = base === "pt" ? "pt-BR" : base === "zh" ? "zh-CN" : base;
  return LOCALE_MAP.get(resolved) ?? LOCALE_MAP.get(DEFAULT_LOCALE)!;
}
