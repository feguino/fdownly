import { appColor } from "@/lib/app-colors";
import { QUEUE_ICONS, queueIconId } from "@/lib/queue-appearance";
import { cn } from "@/lib/utils";

/** A queue's icon in its own colour. */
export function QueueIcon({ icon, color, className }: { icon?: string | null; color?: string | null; className?: string }) {
  const id = queueIconId(icon);
  const Icon = QUEUE_ICONS.find((o) => o.id === id)!.icon;
  return <Icon className={cn("h-4 w-4 shrink-0", className)} style={{ color: appColor(color) }} aria-hidden />;
}
