import { ExtensionDocsPage, extensionDocsMetadata } from "@/components/pages/docs/extension";

export const metadata = extensionDocsMetadata("en");

export default function Page() {
  return <ExtensionDocsPage locale="en" />;
}
