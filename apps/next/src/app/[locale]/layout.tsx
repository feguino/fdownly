import type { ReactNode } from "react";
import { notFound } from "next/navigation";
import { I18nProvider } from "@/i18n/provider";
import { isLocale, localeDirection, prefixedLocales } from "@/i18n";

export const dynamicParams = false;

export function generateStaticParams() {
  return prefixedLocales.map((locale) => ({ locale }));
}

/**
 * Localized pages under their language prefixes. The root layout writes
 * <html lang="en">; the script corrects it before the page is shown.
 */
export default async function LocaleLayout({
  children,
  params,
}: {
  children: ReactNode;
  params: Promise<{ locale: string }>;
}) {
  const { locale } = await params;
  if (!isLocale(locale)) notFound();
  const dir = localeDirection(locale);
  return (
    <>
      <script dangerouslySetInnerHTML={{ __html: `document.documentElement.lang=${JSON.stringify(locale)};document.documentElement.dir=${JSON.stringify(dir)}` }} />
      <I18nProvider locale={locale}>
        <div lang={locale} dir={dir}>{children}</div>
      </I18nProvider>
    </>
  );
}
