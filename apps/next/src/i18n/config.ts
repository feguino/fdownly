/**
 * The website's languages. English pages keep their plain URLs (/download/);
 * the others live under their code (/es/download/, /fr/download/).
 */
export const locales = ["en", "es", "fr", "ru", "fa", "zh-CN", "pt-BR", "de", "hi", "id", "ar"] as const;
export type Locale = (typeof locales)[number];

export const defaultLocale: Locale = "en";

/** The languages that have their own URL prefix. */
export const prefixedLocales = locales.filter((l) => l !== defaultLocale) as Exclude<Locale, "en">[];

/** Each language's name, written in that language, for the language menu. */
export const localeNames: Record<Locale, string> = {
  en: "English",
  es: "Español",
  fr: "Français",
  ru: "Русский",
  fa: "فارسی",
  "zh-CN": "简体中文",
  "pt-BR": "Português (Brasil)",
  de: "Deutsch",
  hi: "हिन्दी",
  id: "Bahasa Indonesia",
  ar: "العربية",
};

/** BCP 47 tags for dates, numbers and hreflang. */
export const localeTags: Record<Locale, string> = {
  en: "en-US",
  es: "es",
  fr: "fr",
  ru: "ru",
  fa: "fa",
  "zh-CN": "zh-CN",
  "pt-BR": "pt-BR",
  de: "de",
  hi: "hi",
  id: "id",
  ar: "ar",
};

export const localeFlags: Record<Locale, string> = {
  en: "us",
  es: "es",
  fr: "fr",
  ru: "ru",
  fa: "ir",
  "zh-CN": "cn",
  "pt-BR": "br",
  de: "de",
  hi: "in",
  id: "id",
  ar: "sa",
};

export function localeDirection(locale: Locale) {
  return locale === "ar" || locale === "fa" ? "rtl" : "ltr";
}

export function isLocale(value: string): value is Locale {
  return (locales as readonly string[]).includes(value);
}

/**
 * A site path in the given language: `localeHref("es", "/download")` is
 * `/es/download`. External links are returned unchanged.
 */
export function localeHref(locale: Locale, path: string): string {
  if (!path.startsWith("/")) return path;
  if (locale === defaultLocale) return path;
  return path === "/" ? `/${locale}` : `/${locale}${path}`;
}

/** The language of a site path, and the path without its language prefix. */
const prefixPattern = new RegExp(`^/(${prefixedLocales.join("|")})(?=/|$)`);

export function splitLocale(pathname: string): { locale: Locale; path: string } {
  const match = pathname.match(prefixPattern);
  if (!match) return { locale: defaultLocale, path: pathname || "/" };
  return { locale: match[1] as Locale, path: pathname.slice(match[0].length) || "/" };
}
