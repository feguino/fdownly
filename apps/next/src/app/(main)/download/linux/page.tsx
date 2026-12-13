import { OsDownloadPage, osDownloadMetadata } from "@/components/pages/download";

export const metadata = osDownloadMetadata("linux", "en");

export default function Page() {
  return <OsDownloadPage os="linux" locale="en" />;
}
