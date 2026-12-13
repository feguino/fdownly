import type { ReactNode } from "react";
import { MainShell } from "@/components/layout/main-shell";
import { I18nProvider } from "@/i18n/provider";

export default function MainLayout({ children }: { children: ReactNode }) {
  return (
    <I18nProvider locale="en">
      <MainShell>{children}</MainShell>
    </I18nProvider>
  );
}
