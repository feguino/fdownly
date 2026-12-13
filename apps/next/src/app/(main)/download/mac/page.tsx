import { OsDownloadPage, osDownloadMetadata } from "@/components/pages/download";

export const metadata = osDownloadMetadata("mac", "en");

export default function Page() {
  return <OsDownloadPage os="mac" locale="en" />;
}
