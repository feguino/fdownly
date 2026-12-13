import { AboutPage, aboutMetadata } from "@/components/pages/about";
import type { Locale } from "@/i18n";

type Props = { params: Promise<{ locale: Locale }> };

export async function generateMetadata({ params }: Props) {
  return aboutMetadata((await params).locale);
}

export default async function Page({ params }: Props) {
  return <AboutPage locale={(await params).locale} />;
}
