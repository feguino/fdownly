import { HeroSection } from "@/components/sections/hero";
import { FeaturesSection } from "@/components/sections/features";
import { ViewsSection } from "@/components/sections/views";
import { CliSection } from "@/components/sections/cli";
import { ExtensionSection } from "@/components/sections/extension";
import { GetFDownlySection } from "@/components/sections/get-fdownly";
import { DocsPreviewSection } from "@/components/sections/docs-preview";
import { SupportCta } from "@/components/sections/support-cta";
import { createMetadata } from "@/data/seo";
import type { Locale } from "@/i18n";

export const homeMetadata = (locale: Locale) => createMetadata({ locale });

export function HomePage({ locale }: { locale: Locale }) {
  return (
    <>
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
