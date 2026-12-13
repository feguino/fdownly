import { OsDownloadPage, osDownloadMetadata } from "@/components/pages/download";

export const metadata = osDownloadMetadata("windows", "en");

export default function Page() {
  return <OsDownloadPage os="windows" locale="en" />;
}
