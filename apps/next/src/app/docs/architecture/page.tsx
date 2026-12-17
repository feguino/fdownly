import { ArchitectureDocsPage, architectureDocsMetadata } from "@/components/pages/docs/architecture";

export const metadata = architectureDocsMetadata("en");

export default function Page() {
  return <ArchitectureDocsPage locale="en" />;
}
