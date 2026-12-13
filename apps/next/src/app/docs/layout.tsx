import type { ReactNode } from "react";
import { DocsShell } from "@/components/layout/docs-shell";
import { I18nProvider } from "@/i18n/provider";

export default function DocsLayout({ children }: { children: ReactNode }) {
  return (
    <I18nProvider locale="en">
      <DocsShell>{children}</DocsShell>
    </I18nProvider>
  );
}
