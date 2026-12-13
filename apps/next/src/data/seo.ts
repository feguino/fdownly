/**
 * SEO utilities — reusable metadata generators.
 */

import type { Metadata } from "next";
import { siteConfig } from "./site";
import { getMessages, localeHref, locales, localeTags, type Locale } from "@/i18n";

interface SeoOptions {
  locale?: Locale;
  /** Page title, without the site name. Leave out for the home page. */
  title?: string;
  description?: string;
  /** The page's path without a language prefix, e.g. "/download". */
  path?: string;
  ogImage?: string;
  /**
   * The page's text is in English whatever the URL's language (the docs,
   * the default for any /docs path):
   * point search engines at the English page instead of listing translations.
   */
  englishContent?: boolean;
}

/** A trailing slash, as the static export writes every page. */
function pageUrl(locale: Locale, path: string): string {
  const href = localeHref(locale, path || "/");
  return `${siteConfig.url}${href.endsWith("/") ? href : `${href}/`}`;
}

export function createMetadata({
  locale = "en",
  title,
  description,
  path = "",
  ogImage = "/icon.png",
  englishContent = path.startsWith("/docs"),
}: SeoOptions = {}): Metadata {
  const t = getMessages(locale);
  const fullTitle = title ? `${title} — ${siteConfig.name}` : t.meta.homeTitle;
  const desc = description || t.meta.description;
  const url = pageUrl(locale, path);

  const alternates: Metadata["alternates"] = englishContent
    ? { canonical: pageUrl("en", path) }
    : {
        canonical: url,
        languages: {
          ...Object.fromEntries(locales.map((l) => [localeTags[l], pageUrl(l, path)])),
          "x-default": pageUrl("en", path),
        },
      };

  return {
    // Absolute: the root layout's title template must not add the name again.
    title: { absolute: fullTitle },
    description: desc,
    metadataBase: new URL(siteConfig.url),
    alternates,
    openGraph: {
      title: fullTitle,
      description: desc,
      url,
      siteName: siteConfig.name,
      locale: localeTags[locale].replace("-", "_"),
      images: [{ url: ogImage, width: 256, height: 256 }],
      type: "website",
    },
    twitter: {
      card: "summary",
      title: fullTitle,
      description: desc,
      images: [ogImage],
    },
    keywords: [...t.meta.keywords, "FDownly"],
    robots: { index: true, follow: true },
  };
}

const osNames = { mac: "macOS", windows: "Windows", linux: "Linux" } as const;

/** OS-specific SEO metadata */
export function createOsMetadata(os: "mac" | "windows" | "linux", locale: Locale = "en"): Metadata {
  const t = getMessages(locale);
  const osName = osNames[os];
  return createMetadata({
    locale,
    title: t.osPages.metaTitle(osName),
    description: t.osPages.metaDescription(osName),
    path: `/download/${os}`,
  });
}
