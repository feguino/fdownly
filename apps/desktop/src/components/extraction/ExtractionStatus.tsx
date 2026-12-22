import { useTranslation } from "react-i18next";
import { Ban, CheckCircle2, Clock, Copy, Hourglass, KeyRound, Loader2, PackageOpen, XCircle, CircleSlash } from "@/components/ui/icons";
import { cn } from "@/lib/utils";
import type { ArchiveSetState, ExtractionStatus as TaskStatus } from "@/types";

/** Union of set states (before a task exists) and task statuses (design.md §11.2). */
export type UnpackState = ArchiveSetState | TaskStatus;

const STYLE: Record<UnpackState, { className: string; Icon: typeof Clock; spin?: boolean }> = {
  waiting_for_parts: { className: "text-muted-foreground bg-muted", Icon: Hourglass },
  ready: { className: "text-primary bg-primary/10", Icon: PackageOpen },
  unsupported: { className: "text-muted-foreground bg-muted", Icon: CircleSlash },
  queued: { className: "text-muted-foreground bg-muted", Icon: Clock },
  extracting: { className: "text-primary bg-primary/10", Icon: Loader2, spin: true },
  needs_decision: { className: "text-warning bg-warning/10", Icon: Copy },
  needs_password: { className: "text-warning bg-warning/10", Icon: KeyRound },
  extracted: { className: "text-success bg-success/10", Icon: CheckCircle2 },
  failed: { className: "text-destructive bg-destructive/10", Icon: XCircle },
  cancelled: { className: "text-muted-foreground bg-muted", Icon: Ban },
};

export function UnpackStatePill({ state }: { state: UnpackState }) {
  const { t } = useTranslation();
  const { className, Icon, spin } = STYLE[state];
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[11px] font-medium max-w-full",
        className
      )}
    >
      <Icon className={cn("h-3 w-3 shrink-0", spin && "animate-spin")} aria-hidden />
      <span className="truncate">{t(`extraction.state.${state}`)}</span>
    </span>
  );
}
