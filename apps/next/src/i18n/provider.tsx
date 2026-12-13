"use client";

import { createContext, useContext, type ReactNode } from "react";
import { getMessages, localeHref, type Locale, type Messages } from "./index";

interface I18n {
  locale: Locale;
  t: Messages;
  /** A site path in the current language. */
  href: (path: string) => string;
}

const I18nContext = createContext<I18n | null>(null);

/** Gives client components the page's language and its text. */
export function I18nProvider({ locale, children }: { locale: Locale; children: ReactNode }) {
  const value: I18n = {
    locale,
    t: getMessages(locale),
    href: (path) => localeHref(locale, path),
  };
  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n(): I18n {
  const value = useContext(I18nContext);
  if (!value) throw new Error("useI18n must be used inside an I18nProvider");
  return value;
}
