import { useState } from "react";
import { useTranslation } from "react-i18next";
import { ChevronDown } from "@/components/ui/icons";
import { toast } from "sonner";
import { ArrowUp, ArrowDown, ChevronsUp, ChevronsDown, Minus } from "@/components/ui/icons";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { useSchedulingStore, priorityOf } from "@/stores/scheduling";
import { cn } from "@/lib/utils";
import { PRIORITIES, type Priority } from "@/types";

export const PRIORITY_ICON: Record<Priority, { Icon: typeof ArrowUp; className: string }> = {
  highest: { Icon: ChevronsUp, className: "text-destructive" },
  high: { Icon: ArrowUp, className: "text-warning" },
  normal: { Icon: Minus, className: "text-muted-foreground" },
  low: { Icon: ArrowDown, className: "text-primary" },
  lowest: { Icon: ChevronsDown, className: "text-primary" },
};

/** Change priority; never starts or stops transfers by itself (design.md §9.2). */
export async function applyPriority(ids: string[], priority: Priority) {
  try {
    await useSchedulingStore.getState().setPriority(ids, priority);
  } catch (err) {
    toast.error(String(err));
  }
}

export function PriorityLabel({ priority }: { priority: Priority }) {
  const { t } = useTranslation();
  const { Icon, className } = PRIORITY_ICON[priority];
  return (
    <span className="inline-flex items-center gap-1.5">
      <Icon className={cn("h-3.5 w-3.5 shrink-0", className)} aria-hidden />
      {t(`priority.${priority}`)}
    </span>
  );
}

interface PrioritySelectProps {
  downloadId: string;
  className?: string;
}

export function PrioritySelect({
  downloadId,
  className,
  defaultOpen,
  onClose,
}: PrioritySelectProps & { defaultOpen?: boolean; onClose?: () => void }) {
  const { t } = useTranslation();
  const priority = useSchedulingStore((s) => priorityOf(s.meta, downloadId));
  return (
    <Select
      value={priority}
      defaultOpen={defaultOpen}
      onOpenChange={(open) => !open && onClose?.()}
      onValueChange={(v) => void applyPriority([downloadId], v as Priority)}
    >
      <SelectTrigger
        className={cn("h-6 text-xs px-2 gap-1", className)}
        aria-label={t("detailedView.columns.priority")}
        // Changing priority must not change the row selection.
        onClick={(e) => e.stopPropagation()}
        onPointerDown={(e) => e.stopPropagation()}
      >
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {PRIORITIES.map((p) => (
          <SelectItem key={p} value={p} className="text-xs">
            <PriorityLabel priority={p} />
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

/**
 * Table cell variant. A Radix Select in every virtualized row made fast
 * scrolling through 10,000 rows block the main thread (~880 ms vs ~100 ms
 * without the column), so rows render a plain button and mount the real
 * Select only while it is being used.
 */
export function PriorityCell({ downloadId }: { downloadId: string }) {
  const { t } = useTranslation();
  const priority = useSchedulingStore((s) => priorityOf(s.meta, downloadId));
  const [active, setActive] = useState(false);
  if (active) {
    return <PrioritySelect downloadId={downloadId} className="w-full" defaultOpen onClose={() => setActive(false)} />;
  }
  return (
    <button
      type="button"
      className="flex h-6 w-full items-center justify-between gap-1 rounded-md border border-input bg-background px-2 text-xs hover:bg-accent"
      aria-label={`${t("detailedView.columns.priority")}: ${t(`priority.${priority}`)}`}
      aria-haspopup="listbox"
      // Changing priority must not change the row selection.
      onClick={(e) => {
        e.stopPropagation();
        setActive(true);
      }}
      onPointerDown={(e) => e.stopPropagation()}
    >
      <PriorityLabel priority={priority} />
      <ChevronDown className="h-3.5 w-3.5 shrink-0 opacity-50" aria-hidden />
    </button>
  );
}
