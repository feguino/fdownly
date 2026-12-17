import { HeroSection } from "@/components/sections/hero";
import { FeaturesSection } from "@/components/sections/features";
import { ViewsSection } from "@/components/sections/views";
import { CliSection } from "@/components/sections/cli";
import { ExtensionSection } from "@/components/sections/extension";
import { GetFDownlySection } from "@/components/sections/get-fdownly";
import { DocsPreviewSection } from "@/components/sections/docs-preview";
import { SupportCta } from "@/components/sections/support-cta";
import { createMetadata, pageUrl } from "@/data/seo";
import { siteConfig } from "@/data/site";
import { getMessages, type Locale } from "@/i18n";

export const homeMetadata = (locale: Locale) => createMetadata({ locale });

export function HomePage({ locale }: { locale: Locale }) {
  const software = {
    "@context": "https://schema.org",
    "@type": "SoftwareApplication",
    name: siteConfig.name,
    description: getMessages(locale).meta.description,
    url: pageUrl(locale, "/"),
    downloadUrl: pageUrl(locale, "/download"),
    applicationCategory: "UtilitiesApplication",
    operatingSystem: ["Windows", "macOS", "Linux"],
    offers: { "@type": "Offer", price: 0, priceCurrency: "USD" },
  };

  return (
    <>
      <script
        type="application/ld+json"
        dangerouslySetInnerHTML={{ __html: JSON.stringify(software).replace(/</g, "\\u003c") }}
      />
      <HeroSection locale={locale} />
      <FeaturesSection locale={locale} />
      <ViewsSection locale={locale} />
      <CliSection locale={locale} />
      <ExtensionSection locale={locale} />
      <GetFDownlySection locale={locale} />
      <DocsPreviewSection locale={locale} />
      <SupportCta locale={locale} />
    </>
  );
}
