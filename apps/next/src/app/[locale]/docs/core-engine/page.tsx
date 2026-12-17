import { CoreEngineDocsPage, coreEngineDocsMetadata } from "@/components/pages/docs/core-engine";
import type { Locale } from "@/i18n";

type Props = { params: Promise<{ locale: Locale }> };

export async function generateMetadata({ params }: Props) {
  return coreEngineDocsMetadata((await params).locale);
}

export default async function Page({ params }: Props) {
  return <CoreEngineDocsPage locale={(await params).locale} />;
}
