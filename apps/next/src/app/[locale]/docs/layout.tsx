import type { ReactNode } from "react";
import { DocsShell } from "@/components/layout/docs-shell";

export default function LocaleDocsLayout({ children }: { children: ReactNode }) {
  return <DocsShell>{children}</DocsShell>;
}
