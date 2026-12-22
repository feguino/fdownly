import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import { DEFAULT_LOCALE } from "./config";
import { applyLocale, bootLanguage, bootFont } from "./apply";
import ptBR from "./locales/pt-BR/translation.json";
import de from "./locales/de/translation.json";
import hi from "./locales/hi/translation.json";
import id from "./locales/id/translation.json";
import ar from "./locales/ar/translation.json";
import en from "./locales/en/translation.json";
import es from "./locales/es/translation.json";
import fa from "./locales/fa/translation.json";
import fr from "./locales/fr/translation.json";
import ru from "./locales/ru/translation.json";
import zhCN from "./locales/zh-CN/translation.json";

/**
 * Bundled translation catalogs. To add a language, drop a
 * `locales/<code>/translation.json` next to these and register it here, then
 * add the locale to `config.ts`. See `docs/TRANSLATING.md`.
 */
export const resources = {
  en: { translation: en },
  "pt-BR": { translation: ptBR },
  "de": { translation: de },
  "hi": { translation: hi },
  "id": { translation: id },
  "ar": { translation: ar },
  es: { translation: es },
  fa: { translation: fa },
  fr: { translation: fr },
  ru: { translation: ru },
  "zh-CN": { translation: zhCN },
} as const;

const bootLng = bootLanguage();

i18n.use(initReactI18next).init({
  resources,
  lng: bootLng,
  fallbackLng: DEFAULT_LOCALE,
  interpolation: { escapeValue: false },
  returnNull: false,
  react: { useSuspense: false },
});

// Paint the right direction + font before React renders.
applyLocale(bootLng, bootFont());

export { applyLocale };
export default i18n;
