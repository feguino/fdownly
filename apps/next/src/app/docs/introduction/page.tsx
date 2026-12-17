import { IntroductionDocsPage, introductionDocsMetadata } from "@/components/pages/docs/introduction";

export const metadata = introductionDocsMetadata("en");

export default function Page() {
  return <IntroductionDocsPage locale="en" />;
}
