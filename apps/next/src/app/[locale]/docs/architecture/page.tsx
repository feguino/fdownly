import { ArchitectureDocsPage, architectureDocsMetadata } from "@/components/pages/docs/architecture";
import type { Locale } from "@/i18n";

type Props = { params: Promise<{ locale: Locale }> };

export async function generateMetadata({ params }: Props) {
  return architectureDocsMetadata((await params).locale);
}

export default async function Page({ params }: Props) {
  return <ArchitectureDocsPage locale={(await params).locale} />;
}
