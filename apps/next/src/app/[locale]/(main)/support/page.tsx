import { SupportPage, supportMetadata } from "@/components/pages/support";
import type { Locale } from "@/i18n";

type Props = { params: Promise<{ locale: Locale }> };

export async function generateMetadata({ params }: Props) {
  return supportMetadata((await params).locale);
}

export default async function Page({ params }: Props) {
  return <SupportPage locale={(await params).locale} />;
}
