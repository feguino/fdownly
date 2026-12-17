import { CliDocsPage, cliDocsMetadata } from "@/components/pages/docs/cli";
import type { Locale } from "@/i18n";

type Props = { params: Promise<{ locale: Locale }> };

export async function generateMetadata({ params }: Props) {
  return cliDocsMetadata((await params).locale);
}

export default async function Page({ params }: Props) {
  return <CliDocsPage locale={(await params).locale} />;
}
