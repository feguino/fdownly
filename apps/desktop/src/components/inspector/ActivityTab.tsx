import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { AlertTriangle, CheckCircle2, Copy, Info, XCircle } from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import {
  useActivityStore,
  describeActivity,
  formatActivity,
  ACTIVITY_MAX_ENTRIES,
  ACTIVITY_RETENTION_DAYS,
  type Severity,
} from "@/stores/activity";
import { cn } from "@/lib/utils";

const ICON: Record<Severity, { Icon: typeof Info; className: string }> = {
  info: { Icon: Info, className: "text-muted-foreground" },
  success: { Icon: CheckCircle2, className: "text-success" },
  warning: { Icon: AlertTriangle, className: "text-warning" },
  error: { Icon: XCircle, className: "text-destructive" },
};

/** Inspector Activity tab (design.md §10.4): newest first, secrets already redacted. */
export function ActivityTab({ downloadIds, archiveKeys }: { downloadIds: string[]; archiveKeys: string[] }) {
  const { t } = useTranslation();
  const all = useActivityStore((s) => s.entries);
  const entries = useMemo(() => {
    const ids = new Set(downloadIds);
    const keys = new Set(archiveKeys);
    return all
      .filter((e) => (e.downloadId && ids.has(e.downloadId)) || (e.archiveKey && keys.has(e.archiveKey)))
      .reverse();
  }, [all, downloadIds, archiveKeys]);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(formatActivity([...entries].reverse()));
      toast.success(t("activity.copied"));
    } catch {
      toast.error(t("activity.copyFailed"));
    }
  };

  return (
    <div className="flex h-full flex-col text-xs">
      <div className="flex items-center gap-2 border-b px-4 py-2">
        <span className="text-muted-foreground">
          {t("activity.retention", { days: ACTIVITY_RETENTION_DAYS, max: ACTIVITY_MAX_ENTRIES })}
        </span>
        <Button size="sm" variant="outline" className="ms-auto h-7" onClick={() => void copy()} disabled={entries.length === 0}>
          <Copy className="me-1.5 h-3.5 w-3.5" />
          {t("activity.copy")}
        </Button>
      </div>
      {entries.length === 0 ? (
        <p className="px-4 py-4 text-muted-foreground">{t("activity.empty")}</p>
      ) : (
        <ol className="flex-1 divide-y divide-border/50 overflow-auto" aria-label={t("activity.label")}>
          {entries.map((e) => {
            const { Icon, className } = ICON[e.severity];
            return (
              <li key={e.id} className="flex items-start gap-2 px-4 py-1.5">
                <Icon className={cn("mt-0.5 h-3.5 w-3.5 shrink-0", className)} aria-label={t(`activity.severity.${e.severity}`)} />
                <time className="w-32 shrink-0 tabular-nums text-muted-foreground" dateTime={e.at}>
                  {new Date(e.at).toLocaleString(undefined, { dateStyle: "short", timeStyle: "medium" })}
                </time>
                <span className="min-w-0 flex-1">
                  <span className="break-words">{describeActivity(e)}</span>
                  {e.detail && <span className="block break-words text-muted-foreground">{e.detail}</span>}
                </span>
              </li>
            );
          })}
        </ol>
      )}
    </div>
  );
}
