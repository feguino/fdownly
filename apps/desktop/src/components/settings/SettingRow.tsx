import type { ReactNode } from "react";
import { Label } from "@/components/ui/label";
import { cn } from "@/lib/utils";

/**
 * One setting: its name (and an optional line under it) on the start side,
 * its control on the end side. `htmlFor` ties the name to a switch; pass
 * `labelId` instead when the control is a select labelled with
 * `aria-labelledby`. `nested` indents a setting that depends on the one above.
 */
export function SettingRow({
  label,
  hint,
  htmlFor,
  labelId,
  nested = false,
  disabled = false,
  children,
}: {
  label: ReactNode;
  hint?: ReactNode;
  htmlFor?: string;
  labelId?: string;
  nested?: boolean;
  disabled?: boolean;
  children: ReactNode;
}) {
  return (
    <div className={cn("flex items-center justify-between gap-4", nested && "ps-5", disabled && "opacity-60")}>
      <div className="min-w-0 space-y-0.5">
        <Label id={labelId} htmlFor={htmlFor} className={htmlFor ? "cursor-pointer" : undefined}>
          {label}
        </Label>
        {hint && <p className="text-xs text-muted-foreground">{hint}</p>}
      </div>
      <div className="shrink-0">{children}</div>
    </div>
  );
}
