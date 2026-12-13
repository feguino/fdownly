import type { ReactNode } from "react";
import { MainShell } from "@/components/layout/main-shell";

export default function LocaleMainLayout({ children }: { children: ReactNode }) {
  return <MainShell>{children}</MainShell>;
}
