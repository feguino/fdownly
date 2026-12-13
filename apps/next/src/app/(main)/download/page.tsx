import { DownloadPage, downloadMetadata } from "@/components/pages/download";

export const metadata = downloadMetadata("en");

export default function Page() {
  return <DownloadPage locale="en" />;
}
