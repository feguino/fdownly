import { ExtensionDocsPage, extensionDocsMetadata } from "@/components/pages/docs/extension";
import type { Locale } from "@/i18n";

type Props = { params: Promise<{ locale: Locale }> };

export async function generateMetadata({ params }: Props) {
  return extensionDocsMetadata((await params).locale);
}

export default async function Page({ params }: Props) {
  return <ExtensionDocsPage locale={(await params).locale} />;
}
