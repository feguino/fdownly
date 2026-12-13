import type { ReactNode } from "react";
import { SidebarToggleButton } from "./SidebarToggleButton";

/**
 * The header every workspace shares (downloads, Link Collector, Unpack tasks):
 * sidebar toggle, a 20 px title, an optional muted summary, then the actions.
 */
export function WorkspaceHeader({
  title,
  summary,
  children,
}: {
  title: string;
  summary?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2 px-4 pb-3 pt-3.5">
      <SidebarToggleButton />
      <h1 className="truncate text-xl font-semibold tracking-tight">{title}</h1>
      {summary != null && <span className="text-[13px] tabular-nums text-muted-foreground">{summary}</span>}
      {children && <div className="ms-auto flex flex-wrap items-center gap-2">{children}</div>}
    </div>
  );
}
