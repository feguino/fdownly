import { ChevronDown, type AppIcon } from "@/components/ui/icons";
import { cn } from "@/lib/utils";
import { MAIN_ICON, mainItemClass } from "./sidebar-styles";

/** A section's header: a main item that opens and closes its sub-items. */
export function SidebarSectionHeader({
  icon: Icon,
  label,
  expanded,
  onToggle,
}: {
  icon: AppIcon;
  label: string;
  expanded: boolean;
  onToggle: () => void;
}) {
  return (
    <button type="button" onClick={onToggle} aria-expanded={expanded} className={mainItemClass()}>
      <Icon className={MAIN_ICON} aria-hidden />
      <span className="flex-1 truncate">{label}</span>
      <ChevronDown
        className={cn("h-4 w-4 shrink-0 text-muted-foreground transition-transform", !expanded && "-rotate-90 rtl:rotate-90")}
        aria-hidden
      />
    </button>
  );
}

/** The one divider used between sidebar groups. */
export function SidebarSeparator() {
  return <div role="separator" className="mx-2 my-2 h-px bg-border" />;
}
