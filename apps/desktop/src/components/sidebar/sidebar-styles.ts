import { cn } from "@/lib/utils";

/**
 * One look for the sidebar. Main items (section headers and the two workspaces)
 * share a size and an 18 px icon; sub-items sit indented under their section.
 */
export const MAIN_ICON = "h-[18px] w-[18px] shrink-0";
export const SUB_ICON = "h-4 w-4 shrink-0";

const selected = "bg-accent text-accent-foreground";
const idle = "hover:bg-accent/60 hover:text-foreground";

export const mainItemClass = (active = false) =>
  cn(
    "flex h-9 w-full items-center gap-2.5 rounded-lg px-2 text-start text-sm font-semibold transition-colors",
    active ? selected : cn("text-foreground", idle)
  );

/** Indented so the sub-item's icon lines up under the section's label. */
export const subItemClass = (active = false) =>
  cn(
    "group flex h-8 w-full cursor-pointer items-center gap-2 rounded-lg pe-2 ps-9 text-start text-sm transition-colors",
    active ? cn(selected, "font-medium") : cn("text-foreground/80", idle)
  );

/** "Add queue" and similar: a quieter sub-item. */
export const addItemClass =
  "flex h-7 w-full items-center gap-2 rounded-lg pe-2 ps-9 text-start text-xs text-muted-foreground transition-colors hover:bg-accent/60 hover:text-foreground";

export const COUNT = "ms-auto ps-2 text-xs font-normal tabular-nums text-muted-foreground";

/** On rows with a "…" menu, the menu takes the count's place while in use, so the name keeps the room. */
export const ROW_COUNT = `${COUNT} pointer-events-none group-hover:opacity-0 group-has-[button:focus-visible]:opacity-0 group-has-[[data-state=open]]:opacity-0`;
export const ROW_MENU =
  // z-10: the faded count would otherwise lie on top of the button and take its clicks.
  "relative z-10 -me-0.5 -ms-8 h-6 w-6 shrink-0 opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100 data-[state=open]:opacity-100";
