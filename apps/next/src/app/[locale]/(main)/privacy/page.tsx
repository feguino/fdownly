import { PrivacyPage, privacyMetadata } from "@/components/pages/privacy";
import type { Locale } from "@/i18n";

type Props = { params: Promise<{ locale: Locale }> };

export async function generateMetadata({ params }: Props) {
  return privacyMetadata((await params).locale);
}

export default async function Page({ params }: Props) {
  return <PrivacyPage locale={(await params).locale} />;
}
