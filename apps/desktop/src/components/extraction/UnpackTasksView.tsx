import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import {
  Archive,
  Ban,
  Copy,
  Eraser,
  FolderOpen,
  KeyRound,
  MoreHorizontal,
  PackageOpen,
  RefreshCw,
  RotateCcw,
  Trash2,
} from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import { WorkspaceHeader } from "@/components/layout/WorkspaceHeader";
import { WorkspaceEmptyState } from "@/components/layout/WorkspaceEmptyState";
import { HEADER_BUTTON, HEADER_SWITCH, WORKSPACE_CARD } from "@/components/layout/workspace-styles";
import { Switch } from "@/components/ui/switch";
import { toast } from "sonner";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useExtractionStore, extractionError } from "@/stores/extraction";
import { usePackageStore } from "@/stores/packages";
import { formatBytes, formatDuration, cn } from "@/lib/utils";
import type { ArchiveSet, ExtractionTask } from "@/types";
import { UnpackStatePill, type UnpackState } from "./ExtractionStatus";
import { openExtractionConflictDialog } from "@/components/dialogs/ExtractionConflictDialog";
import { cancelTask, changePassword, clearTasks, extractSet, openFolder, retryTask } from "./extraction-commands";
import {
  elapsedSeconds,
  extractBlocker,
  isActiveTask,
  taskProgress,
  unpackStateOf,
  useNow,
} from "./unpack-model";

interface UnpackRow {
  id: string;
  name: string;
  set: ArchiveSet | undefined;
  task: ExtractionTask | undefined;
  state: UnpackState;
  packageId: string | null;
}

/** Active first, then items needing attention, ready, waiting, and finished (newest first). */
const ORDER: Record<UnpackState, number> = {
  extracting: 0,
  queued: 1,
  needs_decision: 2,
  needs_password: 3,
  failed: 4,
  ready: 5,
  waiting_for_parts: 6,
  unsupported: 7,
  cancelled: 8,
  extracted: 9,
};

const FINISHED: UnpackState[] = ["extracted", "cancelled", "failed"];

function useUnpackRows(): UnpackRow[] {
  const sets = useExtractionStore((s) => s.sets);
  const tasks = useExtractionStore((s) => s.tasks);
  const membership = usePackageStore((s) => s.membership);

  return useMemo(() => {
    const byKey = new Map(sets.map((s) => [s.key, s]));
    const rows: UnpackRow[] = [];
    const withTask = new Set<string>();
    for (const task of tasks.values()) {
      withTask.add(task.archive_key);
      const set = byKey.get(task.archive_key);
      rows.push({ id: task.id, name: task.name, set, task, state: task.status, packageId: task.package_id });
    }
    for (const set of sets) {
      if (withTask.has(set.key)) continue;
      const member = set.parts.find((p) => p.download_id && membership.has(p.download_id));
      rows.push({
        id: set.key,
        name: set.name,
        set,
        task: undefined,
        state: unpackStateOf(set, undefined),
        packageId: member?.download_id ? membership.get(member.download_id) ?? null : null,
      });
    }
    return rows.sort((a, b) => {
      const d = ORDER[a.state] - ORDER[b.state];
      if (d) return d;
      const at = a.task?.finished_at ?? a.task?.created_at ?? "";
      const bt = b.task?.finished_at ?? b.task?.created_at ?? "";
      return bt.localeCompare(at) || a.name.localeCompare(b.name);
    });
  }, [sets, tasks, membership]);
}

function ProgressCell({ task }: { task: ExtractionTask | undefined }) {
  const pct = taskProgress(task);
  return (
    <div className="flex w-full items-center gap-2">
      <div
        className="relative h-1.5 flex-1 overflow-hidden rounded-full bg-secondary"
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={pct === null ? undefined : Math.round(pct)}
      >
        {pct === null
          ? task?.status === "extracting" && <div className="absolute inset-y-0 w-1/3 animate-pulse rounded-full bg-primary/60" />
          : (
            <div
              className={cn(
                "h-full rounded-full",
                task?.status === "extracted" ? "bg-success" : task?.status === "failed" ? "bg-destructive" : "bg-primary"
              )}
              style={{ width: `${pct}%` }}
            />
          )}
      </div>
      <span className="w-9 shrink-0 text-right tabular-nums text-muted-foreground">{pct === null ? "—" : `${Math.floor(pct)}%`}</span>
    </div>
  );
}

function RowActions({ row }: { row: UnpackRow }) {
  const { t } = useTranslation();
  const { set, task } = row;
  const blocker = extractBlocker(set, task, t);

  let primary: React.ReactNode = null;
  if (task?.status === "needs_decision") {
    primary = (
      <Button size="sm" className="h-7" onClick={() => openExtractionConflictDialog(task.id)}>
        <Copy className="me-1 h-3.5 w-3.5" />
        {t("extraction.actions.resolveConflicts")}
      </Button>
    );
  } else if (isActiveTask(task)) {
    primary = (
      <Button size="sm" variant="outline" className="h-7" onClick={() => task && void cancelTask(task)}>
        <Ban className="me-1 h-3.5 w-3.5" />
        {t("extraction.actions.cancel")}
      </Button>
    );
  } else if (task?.status === "needs_password" && set) {
    primary = (
      <Button size="sm" className="h-7" onClick={() => changePassword(set.key, set.name)}>
        <KeyRound className="me-1 h-3.5 w-3.5" />
        {t("extraction.actions.enterPassword")}
      </Button>
    );
  } else if (task && (task.status === "failed" || task.status === "cancelled")) {
    primary = (
      <Button size="sm" variant="outline" className="h-7" aria-disabled={blocker !== null} title={blocker ?? undefined}
        onClick={() => blocker === null && void retryTask(task)}>
        <RotateCcw className="me-1 h-3.5 w-3.5" />
        {t("extraction.actions.retry")}
      </Button>
    );
  } else if (task?.status === "extracted") {
    primary = (
      <Button size="sm" variant="outline" className="h-7" onClick={() => void openFolder(task.destination)}>
        <FolderOpen className="me-1 h-3.5 w-3.5" />
        {t("extraction.actions.open")}
      </Button>
    );
  } else if (set) {
    primary = (
      <Button
        size="sm"
        className="h-7"
        variant={blocker === null ? "default" : "secondary"}
        aria-disabled={blocker !== null}
        title={blocker ?? undefined}
        onClick={() => blocker === null && extractSet(set)}
      >
        <PackageOpen className="me-1 h-3.5 w-3.5" />
        {t("extraction.actions.extract")}
      </Button>
    );
  }

  return (
    <div className="flex items-center justify-end gap-1">
      {primary}
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button size="icon" variant="ghost" className="h-7 w-7" aria-label={t("extraction.actions.more", { name: row.name })}>
            <MoreHorizontal className="h-4 w-4" />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          {set && !set.unsupported && (
            <DropdownMenuItem onClick={() => changePassword(set.key, set.name)}>
              <KeyRound className="me-2 h-4 w-4" />
              {set.has_password ? t("extraction.actions.changePassword") : t("extraction.actions.setPassword")}
            </DropdownMenuItem>
          )}
          {task?.status === "extracted" && set && (
            <DropdownMenuItem onClick={() => extractSet(set)} disabled={extractBlocker(set, task, t) !== null}>
              <PackageOpen className="me-2 h-4 w-4" />
              {t("extraction.actions.extractAgain")}
            </DropdownMenuItem>
          )}
          <DropdownMenuItem onClick={() => void openFolder(task?.destination ?? set?.directory ?? "")}>
            <FolderOpen className="me-2 h-4 w-4" />
            {task ? t("extraction.actions.openDestination") : t("extraction.actions.openArchiveFolder")}
          </DropdownMenuItem>
          {task && !isActiveTask(task) && (
            <DropdownMenuItem onClick={() => void clearTasks([task.id])}>
              <Trash2 className="me-2 h-4 w-4" />
              {t("extraction.actions.clearRecord")}
            </DropdownMenuItem>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
    </div>
  );
}

function Details({ row }: { row: UnpackRow }) {
  const { t } = useTranslation();
  const { set, task } = row;
  if (task?.error) {
    return (
      <span className={task.status === "failed" ? "text-destructive" : "text-muted-foreground"} title={task.error}>
        {task.error}
      </span>
    );
  }
  if (!task && set?.missing_parts.length) {
    const list = set.missing_parts.join(", ");
    return <span className="text-destructive" title={list}>{t("extraction.fields.missingList", { list })}</span>;
  }
  if (!task && set?.unsupported) return <span className="text-muted-foreground">{t("extraction.unsupported.generic")}</span>;
  if (task?.skipped_entries) {
    return <span className="text-muted-foreground" title={t("extraction.fields.skippedHint")}>{t("extraction.fields.skippedCount", { count: task.skipped_entries })}</span>;
  }
  if (task?.total_bytes) {
    return <span className="text-muted-foreground">{formatBytes(task.extracted_bytes)} / {formatBytes(task.total_bytes)}</span>;
  }
  return <span className="text-muted-foreground">—</span>;
}

function Row({ row, now }: { row: UnpackRow; now: number }) {
  const { t } = useTranslation();
  const pkg = usePackageStore((s) => (row.packageId ? s.packages.get(row.packageId) : undefined));
  const destination = row.task?.destination;
  const elapsed = elapsedSeconds(row.task, now);
  return (
    <tr className="h-11 border-b last:border-b-0 hover:bg-accent/40">
      <td className="max-w-0 px-3 py-2">
        <div className="flex min-w-0 items-center gap-2">
          <Archive className="h-4 w-4 shrink-0 text-muted-foreground" aria-hidden />
          <span className="truncate font-medium" title={row.name}>{row.name}</span>
          {row.set?.multipart && (
            <span className="shrink-0 text-muted-foreground">{t("extraction.fields.parts", { count: row.set.parts.length })}</span>
          )}
        </div>
      </td>
      <td className="max-w-0 truncate px-3 py-2" title={pkg?.name}>{pkg?.name ?? "—"}</td>
      <td className="px-3 py-2"><UnpackStatePill state={row.state} /></td>
      <td className="max-w-0 truncate px-3 py-2 text-muted-foreground" title={destination}>{destination ?? "—"}</td>
      <td className="px-3 py-2"><ProgressCell task={row.task} /></td>
      <td className="px-3 py-2 tabular-nums text-muted-foreground">{elapsed === null ? "—" : formatDuration(elapsed)}</td>
      <td className="max-w-0 truncate px-3 py-2"><Details row={row} /></td>
      <td className="px-3 py-2"><RowActions row={row} /></td>
    </tr>
  );
}

/** Unpack Tasks workspace (design.md §11.5). Download and extraction progress stay independent. */
export function UnpackTasksView() {
  const { t } = useTranslation();
  const rows = useUnpackRows();
  const scanning = useExtractionStore((s) => s.scanning);
  const autoExtract = useExtractionStore((s) => s.policy.auto_extract);
  const now = useNow(rows.some((r) => r.state === "extracting"));
  const finishedIds = rows.filter((r) => r.task && FINISHED.includes(r.state)).map((r) => r.task!.id);
  const active = rows.filter((r) => r.state === "extracting" || r.state === "queued").length;
  const rescan = () => void useExtractionStore.getState().refreshSets();
  const setAutoExtract = async (auto_extract: boolean) => {
    const store = useExtractionStore.getState();
    try {
      await store.setPolicy({ ...store.policy, auto_extract });
    } catch (err) {
      toast.error(extractionError(err));
    }
  };

  return (
    <div className="flex h-full min-w-0 flex-col bg-ground">
      <WorkspaceHeader
        title={t("extraction.title")}
        summary={rows.length > 0 ? t("extraction.summary", { count: rows.length, active }) : undefined}
      >
        <Button size="sm" variant="outline" className={HEADER_BUTTON} onClick={rescan} disabled={scanning}>
          <RefreshCw className={cn("me-1.5 h-4 w-4", scanning && "animate-spin")} />
          {t("extraction.actions.rescan")}
        </Button>
        {rows.length > 0 && (
          <Button size="sm" variant="outline" className={HEADER_BUTTON} disabled={finishedIds.length === 0} onClick={() => void clearTasks(finishedIds)}>
            <Eraser className="me-1.5 h-4 w-4" />
            {t("extraction.actions.clearFinished")}
          </Button>
        )}
        {/* Only the on/off switch here; destination and the rest live in Settings > Extraction */}
        <label className={HEADER_SWITCH} title={t("extraction.policy.autoExtractHint")}>
          <Switch checked={autoExtract} onCheckedChange={(v) => void setAutoExtract(v)} />
          {t("extraction.policy.autoExtract")}
        </label>
      </WorkspaceHeader>

      {rows.length === 0 ? (
        <WorkspaceEmptyState
          icon={PackageOpen}
          badgeIcon={Archive}
          title={t("extraction.empty.title")}
          description={t("extraction.empty.description")}
          actions={
            <Button variant="outline" size="lg" className="gap-2 w-full sm:w-auto" onClick={rescan} disabled={scanning}>
              <RefreshCw className={cn("h-4 w-4", scanning && "animate-spin")} />
              {t("extraction.actions.rescan")}
            </Button>
          }
          tip={t("extraction.policy.autoExtractHint")}
        />
      ) : (
        <div className={WORKSPACE_CARD}>
          <div className="flex-1 overflow-auto">
            <table className="w-full min-w-[56rem] table-fixed text-xs">
              <colgroup>
                <col className="w-[16%]" />
                <col className="w-[8%]" />
                <col className="w-[9.75rem]" />
                <col className="w-[14%]" />
                <col className="w-[8rem]" />
                <col className="w-[4.5rem]" />
                <col />
                <col className="w-[10.5rem]" />
              </colgroup>
              <thead className="sticky top-0 z-10 bg-card text-muted-foreground">
                <tr className="h-9 border-b text-start">
                  {["archive", "package", "status", "destination", "progress", "elapsed", "details"].map((c) => (
                    <th key={c} scope="col" className="px-3 py-2 text-start font-medium">{t(`extraction.columns.${c}`)}</th>
                  ))}
                  <th scope="col" className="px-3 py-2"><span className="sr-only">{t("extraction.columns.actions")}</span></th>
                </tr>
              </thead>
              <tbody>
                {rows.map((row) => (
                  <Row key={row.id} row={row} now={now} />
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </div>
  );
}
