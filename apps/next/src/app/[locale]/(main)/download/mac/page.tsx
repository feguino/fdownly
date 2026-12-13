import { OsDownloadPage, osDownloadMetadata } from "@/components/pages/download";
import type { Locale } from "@/i18n";

type Props = { params: Promise<{ locale: Locale }> };

export async function generateMetadata({ params }: Props) {
  return osDownloadMetadata("mac", (await params).locale);
}

export default async function Page({ params }: Props) {
  return <OsDownloadPage os="mac" locale={(await params).locale} />;
}
