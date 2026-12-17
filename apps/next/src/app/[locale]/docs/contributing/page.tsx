import { ContributingDocsPage, contributingDocsMetadata } from "@/components/pages/docs/contributing";
import type { Locale } from "@/i18n";

type Props = { params: Promise<{ locale: Locale }> };

export async function generateMetadata({ params }: Props) {
  return contributingDocsMetadata((await params).locale);
}

export default async function Page({ params }: Props) {
  return <ContributingDocsPage locale={(await params).locale} />;
}
