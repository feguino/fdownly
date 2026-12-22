import { useEffect, useMemo, useState } from "react";
import { create } from "zustand";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Copy, FileIcon, Folder } from "@/components/ui/icons";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { useExtractionStore, extractionError } from "@/stores/extraction";
import { formatBytes, cn } from "@/lib/utils";
import type { ConflictPolicy, ExtractionConflict } from "@/types";

type Choice = Exclude<ConflictPolicy, "ask">;
const CHOICES: Choice[] = ["rename", "skip", "overwrite"];
/** Rows with their own selector; the rest follow the "apply to all" choice. */
const MAX_ROWS = 200;

/** The task being decided, plus tasks that paused while it was open. */
const useConflictDialog = create<{ taskId: string | null; waiting: string[] }>(() => ({ taskId: null, waiting: [] }));

export function openExtractionConflictDialog(taskId: string) {
  const { taskId: current, waiting } = useConflictDialog.getState();
  if (current === null || current === taskId) useConflictDialog.setState({ taskId });
  else if (!waiting.includes(taskId)) useConflictDialog.setState({ waiting: [...waiting, taskId] });
}

function showNext() {
  const { tasks } = useExtractionStore.getState();
  const waiting = useConflictDialog.getState().waiting.filter((id) => tasks.get(id)?.status === "needs_decision");
  useConflictDialog.setState({ taskId: waiting[0] ?? null, waiting: waiting.slice(1) });
}

const isDir = (c: ExtractionConflict) => c.existing_is_dir || c.incoming_is_dir;

function formatDate(iso: string | null): string {
  return iso ? new Date(iso).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" }) : "—";
}

/** Compare two optional timestamps: 1 if a is newer, -1 if older, 0 if equal or unknown. */
function compareDates(a: string | null, b: string | null): number {
  if (!a || !b) return 0;
  // Archive formats often keep 2-second precision.
  const d = new Date(a).getTime() - new Date(b).getTime();
  return Math.abs(d) < 2000 ? 0 : Math.sign(d);
}

function Side({
  size,
  modified,
  dir,
  newer,
  larger,
}: {
  size: number;
  modified: string | null;
  dir: boolean;
  newer: boolean;
  larger: boolean;
}) {
  const { t } = useTranslation();
  return (
    <div className="min-w-0 text-xs leading-tight">
      <div className={cn("tabular-nums", larger && "font-medium text-foreground")}>
        {dir ? t("extraction.conflict.folder") : formatBytes(size)}
        {larger && <span className="ms-1 text-[10px] uppercase text-primary">{t("extraction.conflict.larger")}</span>}
      </div>
      <div className={cn("tabular-nums text-muted-foreground", newer && "font-medium text-foreground")}>
        {formatDate(modified)}
        {newer && <span className="ms-1 text-[10px] uppercase text-primary">{t("extraction.conflict.newer")}</span>}
      </div>
    </div>
  );
}

function ChoiceSelect({ value, onChange, allowOverwrite, label }: { value: Choice; onChange: (c: Choice) => void; allowOverwrite: boolean; label: string }) {
  const { t } = useTranslation();
  return (
    <Select value={value} onValueChange={(v) => onChange(v as Choice)}>
      <SelectTrigger className="h-7 w-36 text-xs" aria-label={label}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {CHOICES.filter((c) => allowOverwrite || c !== "overwrite").map((c) => (
          <SelectItem key={c} value={c} className="text-xs">
            {t(`extraction.conflict.choices.${c}`)}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

/**
 * Opens when an extraction with the "Ask me" conflict setting finds files
 * that already exist. Output is staged, so nothing is written until the user
 * continues; cancelling discards it. Closing keeps the task waiting in Unpack
 * tasks, where "Resolve conflicts" opens this again.
 */
export function ExtractionConflictDialog() {
  const { t } = useTranslation();
  const taskId = useConflictDialog((s) => s.taskId);
  const task = useExtractionStore((s) => (taskId ? s.tasks.get(taskId) : undefined));
  const [conflicts, setConflicts] = useState<ExtractionConflict[] | null>(null);
  const [all, setAll] = useState<Choice>("rename");
  const [overrides, setOverrides] = useState<Map<number, Choice>>(new Map());
  const [busy, setBusy] = useState(false);

  // Prompt for tasks that pause now, and for any already paused when the app (re)loads.
  useEffect(() => {
    for (const t of useExtractionStore.getState().tasks.values()) {
      if (t.status === "needs_decision") openExtractionConflictDialog(t.id);
    }
    return useExtractionStore.subscribe((state, prev) => {
      if (state.tasks === prev.tasks) return;
      for (const t of state.tasks.values()) {
        if (t.status === "needs_decision" && prev.tasks.get(t.id)?.status !== "needs_decision") {
          openExtractionConflictDialog(t.id);
        }
      }
    });
  }, []);

  // Load the list for the task shown.
  useEffect(() => {
    setConflicts(null);
    setAll("rename");
    setOverrides(new Map());
    if (!taskId) return;
    let stale = false;
    useExtractionStore
      .getState()
      .getConflicts(taskId)
      .then((list) => !stale && setConflicts(list))
      .catch(() => !stale && showNext());
    return () => {
      stale = true;
    };
  }, [taskId]);

  // Cancelled elsewhere, or answered from another window.
  useEffect(() => {
    if (taskId && task && task.status !== "needs_decision") showNext();
  }, [taskId, task]);

  const decisions = useMemo<Choice[]>(
    () =>
      (conflicts ?? []).map((c, i) => {
        const choice = overrides.get(i) ?? all;
        return choice === "overwrite" && isDir(c) ? "rename" : choice;
      }),
    [conflicts, overrides, all]
  );

  const applyAll = (choice: Choice) => {
    setAll(choice);
    setOverrides(new Map());
  };

  const submit = async () => {
    if (!taskId || !conflicts) return;
    setBusy(true);
    try {
      await useExtractionStore.getState().resolveConflicts(taskId, decisions);
      showNext();
    } catch (err) {
      toast.error(extractionError(err));
    } finally {
      setBusy(false);
    }
  };

  const cancelExtraction = async () => {
    if (!taskId) return;
    setBusy(true);
    try {
      await useExtractionStore.getState().cancel(taskId);
      showNext();
    } catch (err) {
      toast.error(extractionError(err));
    } finally {
      setBusy(false);
    }
  };

  const count = conflicts?.length ?? 0;
  const counts = decisions.reduce<Record<Choice, number>>(
    (acc, d) => ({ ...acc, [d]: acc[d] + 1 }),
    { rename: 0, skip: 0, overwrite: 0 }
  );

  return (
    <Dialog open={taskId !== null} onOpenChange={(o) => !o && showNext()}>
      <DialogContent className="sm:max-w-3xl max-h-[88vh] flex flex-col">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Copy className="h-5 w-5" />
            {t("extraction.conflict.title")}
          </DialogTitle>
          <DialogDescription className="break-all">
            {task ? t("extraction.conflict.description", { count, name: task.name, destination: task.destination }) : null}
          </DialogDescription>
        </DialogHeader>

        <div className="flex flex-wrap items-center gap-2 text-sm">
          <span className="text-muted-foreground">{t("extraction.conflict.applyToAll")}</span>
          {CHOICES.map((c) => (
            <Button
              key={c}
              size="sm"
              variant={all === c && overrides.size === 0 ? "default" : "outline"}
              className="h-7"
              disabled={!conflicts}
              onClick={() => applyAll(c)}
            >
              {t(`extraction.conflict.choices.${c}`)}
            </Button>
          ))}
        </div>

        <div className="min-h-0 flex-1 overflow-auto rounded-md border">
          <table className="w-full text-sm">
            <thead className="sticky top-0 z-10 bg-muted text-xs text-muted-foreground">
              <tr>
                <th className="px-3 py-1.5 text-start font-medium">{t("extraction.conflict.file")}</th>
                <th className="px-3 py-1.5 text-start font-medium">{t("extraction.conflict.existing")}</th>
                <th className="px-3 py-1.5 text-start font-medium">{t("extraction.conflict.incoming")}</th>
                <th className="px-3 py-1.5 text-start font-medium">{t("extraction.conflict.action")}</th>
              </tr>
            </thead>
            <tbody>
              {conflicts === null ? (
                <tr>
                  <td colSpan={4} className="px-3 py-6 text-center text-muted-foreground">
                    {t("extraction.conflict.loading")}
                  </td>
                </tr>
              ) : (
                conflicts.slice(0, MAX_ROWS).map((c, i) => {
                  const dir = isDir(c);
                  const byDate = compareDates(c.incoming_modified, c.existing_modified);
                  const bySize = dir ? 0 : Math.sign(c.incoming_size - c.existing_size);
                  const Icon = c.incoming_is_dir ? Folder : FileIcon;
                  return (
                    <tr key={c.path} className="border-t align-middle">
                      <td className="max-w-0 w-[40%] px-3 py-1.5">
                        <div className="flex min-w-0 items-center gap-1.5" title={c.path}>
                          <Icon className="h-3.5 w-3.5 shrink-0 text-muted-foreground" aria-hidden />
                          <span className="truncate">{c.path}</span>
                        </div>
                      </td>
                      <td className="px-3 py-1.5">
                        <Side size={c.existing_size} modified={c.existing_modified} dir={c.existing_is_dir} newer={byDate < 0} larger={bySize < 0} />
                      </td>
                      <td className="px-3 py-1.5">
                        <Side size={c.incoming_size} modified={c.incoming_modified} dir={c.incoming_is_dir} newer={byDate > 0} larger={bySize > 0} />
                      </td>
                      <td className="px-3 py-1.5">
                        <ChoiceSelect
                          value={decisions[i]}
                          allowOverwrite={!dir}
                          label={t("extraction.conflict.actionFor", { name: c.path })}
                          onChange={(choice) => setOverrides((m) => new Map(m).set(i, choice))}
                        />
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
          {count > MAX_ROWS && (
            <p className="border-t px-3 py-2 text-xs text-muted-foreground">
              {t("extraction.conflict.more", { count: count - MAX_ROWS, choice: t(`extraction.conflict.choices.${all}`) })}
            </p>
          )}
        </div>

        {conflicts && (
          <p className="text-xs text-muted-foreground">
            {t("extraction.conflict.summary", { overwrite: counts.overwrite, skip: counts.skip, rename: counts.rename })}
          </p>
        )}

        <DialogFooter className="gap-2 sm:justify-between">
          <Button variant="outline" className="text-destructive" disabled={busy} onClick={() => void cancelExtraction()}>
            {t("extraction.conflict.cancelExtraction")}
          </Button>
          <div className="flex gap-2">
            <Button variant="outline" disabled={busy} onClick={showNext}>
              {t("extraction.conflict.later")}
            </Button>
            <Button disabled={busy || !conflicts} onClick={() => void submit()}>
              {t("extraction.conflict.continue")}
            </Button>
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
