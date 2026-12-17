import { GettingStartedDocsPage, gettingStartedDocsMetadata } from "@/components/pages/docs/getting-started";
import type { Locale } from "@/i18n";

type Props = { params: Promise<{ locale: Locale }> };

export async function generateMetadata({ params }: Props) {
  return gettingStartedDocsMetadata((await params).locale);
}

export default async function Page({ params }: Props) {
  return <GettingStartedDocsPage locale={(await params).locale} />;
}
