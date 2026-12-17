import { ContributingDocsPage, contributingDocsMetadata } from "@/components/pages/docs/contributing";

export const metadata = contributingDocsMetadata("en");

export default function Page() {
  return <ContributingDocsPage locale="en" />;
}
