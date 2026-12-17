import { GettingStartedDocsPage, gettingStartedDocsMetadata } from "@/components/pages/docs/getting-started";

export const metadata = gettingStartedDocsMetadata("en");

export default function Page() {
  return <GettingStartedDocsPage locale="en" />;
}
