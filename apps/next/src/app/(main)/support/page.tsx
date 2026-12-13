import { SupportPage, supportMetadata } from "@/components/pages/support";

export const metadata = supportMetadata("en");

export default function Page() {
  return <SupportPage locale="en" />;
}
