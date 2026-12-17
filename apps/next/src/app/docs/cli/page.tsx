import { CliDocsPage, cliDocsMetadata } from "@/components/pages/docs/cli";

export const metadata = cliDocsMetadata("en");

export default function Page() {
  return <CliDocsPage locale="en" />;
}
