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
}

/** A trailing slash, as the static export writes every page. */
export function pageUrl(locale: Locale, path: string): string {
  const href = localeHref(locale, path || "/");
  return `${siteConfig.url}${href.endsWith("/") ? href : `${href}/`}`;
}

export function createMetadata({
  locale = "en",
  title,
  description,
  path = "",
  ogImage = "/og.png",
}: SeoOptions = {}): Metadata {
  const t = getMessages(locale);
  const fullTitle = title ? `${title} — ${siteConfig.name}` : t.meta.homeTitle;
  const desc = description || t.meta.description;
  const url = pageUrl(locale, path);

  const alternates: Metadata["alternates"] = {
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
      images: [{ url: ogImage, width: 1200, height: 630, alt: fullTitle }],
      type: "website",
    },
    twitter: {
      card: "summary_large_image",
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
