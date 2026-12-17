import { CoreEngineDocsPage, coreEngineDocsMetadata } from "@/components/pages/docs/core-engine";

export const metadata = coreEngineDocsMetadata("en");

export default function Page() {
  return <CoreEngineDocsPage locale="en" />;
}
