import React from "react";
import { cn } from "@/lib/utils";

export type MenuVariant = "default" | "primary" | "destructive" | "success" | "warning" | "info";

interface MenuButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  icon: React.ElementType;
  label: string;
  variant?: MenuVariant;
}

/** The variant colours the icon only; labels stay in the text colour. */
const ICON_COLORS: Record<MenuVariant, string> = {
  default: "text-foreground/80",
  primary: "text-primary",
  destructive: "text-destructive",
  success: "text-success",
  warning: "text-warning",
  info: "text-success",
};

/** Main toolbar button: an icon over a short label. */
export const MenuButton = React.forwardRef<HTMLButtonElement, MenuButtonProps>(
  ({ icon: Icon, label, variant = "default", className, ...props }, ref) => (
    <button
      ref={ref}
      type="button"
      className={cn(
        "flex h-[54px] min-w-[60px] flex-col items-center justify-center gap-1 rounded-lg px-2.5 text-foreground transition-colors",
        "hover:bg-accent hover:text-accent-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
        "data-[state=open]:bg-accent",
        "disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent",
        "aria-disabled:cursor-not-allowed aria-disabled:opacity-40",
        className
      )}
      {...props}
    >
      <Icon className={cn("h-[22px] w-[22px]", ICON_COLORS[variant])} strokeWidth={1.6} />
      <span className="whitespace-nowrap text-xs font-medium leading-none">{label}</span>
    </button>
  )
);
MenuButton.displayName = "MenuButton";
