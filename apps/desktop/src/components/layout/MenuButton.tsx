import React from "react";
import { ChevronDown } from "@/components/ui/icons";
import { cn } from "@/lib/utils";

export type MenuVariant = "default" | "primary" | "destructive" | "success" | "warning" | "info";

interface MenuButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  icon: React.ElementType;
  label: string;
  variant?: MenuVariant;
  chevron?: boolean;
}


const ICON_COLORS: Record<MenuVariant, string> = {
  default: "text-foreground/80",
  primary: "text-primary-foreground",
  destructive: "text-destructive",
  success: "text-success",
  warning: "text-warning",
  info: "text-success",
};


export const MenuButton = React.forwardRef<HTMLButtonElement, MenuButtonProps>(
  ({ icon: Icon, label, variant = "default", chevron, className, ...props }, ref) => (
    <button
      ref={ref}
      type="button"
      className={cn(
        "inline-flex h-9 shrink-0 items-center justify-center gap-2 rounded-lg px-2.5 text-foreground transition-colors",
        "hover:bg-accent hover:text-accent-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
        "data-[state=open]:bg-accent",
        "disabled:cursor-not-allowed disabled:opacity-40 disabled:hover:bg-transparent",
        "aria-disabled:cursor-not-allowed aria-disabled:opacity-40",
        variant === "primary" && "bg-primary px-4 text-primary-foreground hover:bg-primary/90 hover:text-primary-foreground data-[state=open]:bg-primary/90",
        className
      )}
      aria-label={label}
      title={label}
      {...props}
    >
      <Icon className={cn("h-[18px] w-[18px]", ICON_COLORS[variant])} strokeWidth={1.6} />
      <span className={cn("whitespace-nowrap text-sm font-medium leading-none", variant !== "primary" && "max-[900px]:sr-only")}>{label}</span>
      {chevron && <ChevronDown className="h-3.5 w-3.5 max-[900px]:hidden" />}
    </button>
  )
);
MenuButton.displayName = "MenuButton";
