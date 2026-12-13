import { IntroducingFDownlyPage, introducingFDownlyMetadata } from "@/components/pages/blog";
import type { Locale } from "@/i18n";

type Props = { params: Promise<{ locale: Locale }> };

export async function generateMetadata({ params }: Props) {
  return introducingFDownlyMetadata((await params).locale);
}

export default async function Page({ params }: Props) {
  return <IntroducingFDownlyPage locale={(await params).locale} />;
}
