import { IntroductionDocsPage, introductionDocsMetadata } from "@/components/pages/docs/introduction";
import type { Locale } from "@/i18n";

type Props = { params: Promise<{ locale: Locale }> };

export async function generateMetadata({ params }: Props) {
  return introductionDocsMetadata((await params).locale);
}

export default async function Page({ params }: Props) {
  return <IntroductionDocsPage locale={(await params).locale} />;
}
