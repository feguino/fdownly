import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  Archive,
  Ban,
  CheckCircle2,
  Circle,
  FolderOpen,
  KeyRound,
  Loader2,
  PackageOpen,
  RefreshCw,
  RotateCcw,
  XCircle,
} from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import { useExtractionStore, tasksForSet } from "@/stores/extraction";
import { formatBytes, formatDuration, cn } from "@/lib/utils";
import { UnpackStatePill } from "@/components/extraction/ExtractionStatus";
import { ExtractionPolicyForm } from "@/components/extraction/ExtractionPolicyForm";
import {
  cancelTask,
  changePassword,
  extractSet,
  forgetPassword,
  openFolder,
  retryTask,
} from "@/components/extraction/extraction-commands";
import {
  elapsedSeconds,
  extractBlocker,
  isActiveTask,
  taskProgress,
  unpackStateOf,
  useNow,
} from "@/components/extraction/unpack-model";
import type { ArchiveFormat, ArchivePart } from "@/types";

const FORMAT_LABEL: Record<ArchiveFormat, string> = {
  zip: "ZIP",
  "7z": "7z",
  rar: "RAR",
  tar: "TAR",
  "tar.gz": "TAR + gzip",
  "tar.bz2": "TAR + bzip2",
  "tar.xz": "TAR + xz",
  "tar.zst": "TAR + Zstandard",
  gz: "gzip",
  bz2: "bzip2",
  xz: "xz",
  zst: "Zstandard",
};

function PartRow({ part }: { part: ArchivePart }) {
  const { t } = useTranslation();
  const Icon = part.ready ? CheckCircle2 : part.download_status === "downloading" ? Loader2 : Circle;
  const label = part.ready
    ? t("extraction.parts.ready")
    : part.download_status
      ? t(`status.${part.download_status}`)
      : t("extraction.parts.notReady");
  return (
    <li className="flex min-w-0 items-center gap-1.5">
      <Icon
        className={cn(
          "h-3 w-3 shrink-0",
          part.ready ? "text-success" : "text-muted-foreground",
          part.download_status === "downloading" && !part.ready && "animate-spin"
        )}
        aria-hidden
      />
      <span className="truncate" title={part.path}>{part.filename}</span>
      <span className="shrink-0 text-muted-foreground">· {label}</span>
      {!part.download_id && <span className="shrink-0 text-muted-foreground">· {t("extraction.parts.onDisk")}</span>}
    </li>
  );
}

/** Inspector Archive tab (design.md §10.3) for the selected download's archive set. */
export function ArchiveTab({ downloadId }: { downloadId: string }) {
  const { t } = useTranslation();
  const key = useExtractionStore((s) => s.setByDownload.get(downloadId));
  const set = useExtractionStore((s) => s.sets.find((x) => x.key === key));
  const tasks = useExtractionStore((s) => s.tasks);
  const scanning = useExtractionStore((s) => s.scanning);
  const policy = useExtractionStore((s) => s.policy);
  const latest = useMemo(() => (key ? tasksForSet(tasks, key)[0] : undefined), [tasks, key]);
  const now = useNow(latest?.status === "extracting");

  // Effective destination shown before extracting (§11.3).
  const [preview, setPreview] = useState<string | null>(null);
  useEffect(() => {
    if (!key || latest) return;
    let live = true;
    useExtractionStore
      .getState()
      .previewDestination(key)
      .then((p) => live && setPreview(p))
      .catch(() => live && setPreview(null));
    return () => {
      live = false;
    };
  }, [key, latest, policy]);

  if (!set) {
    return <p className="px-4 py-4 text-xs text-muted-foreground">{t("extraction.notArchive")}</p>;
  }

  const state = unpackStateOf(set, latest);
  const blocker = extractBlocker(set, latest, t);
  const progress = taskProgress(latest);
  const elapsed = elapsedSeconds(latest, now);
  const destination = latest?.destination ?? preview;
  const canRetry = latest && (latest.status === "failed" || latest.status === "cancelled");

  return (
    <div className="flex h-full flex-col">
      <div className="flex flex-wrap items-center gap-2 border-b px-4 py-3">
        <Archive className="h-4 w-4 shrink-0 text-muted-foreground" aria-hidden />
        <h2 className="min-w-0 flex-1 truncate text-sm font-semibold" title={set.name}>{set.name}</h2>
        <UnpackStatePill state={state} />
        {isActiveTask(latest) ? (
          <Button variant="outline" size="sm" className="h-8" onClick={() => latest && void cancelTask(latest)}>
            <Ban className="me-1.5 h-3.5 w-3.5" />
            {t("extraction.actions.cancel")}
          </Button>
        ) : latest?.status === "needs_password" ? (
          <Button size="sm" className="h-8" onClick={() => changePassword(set.key, set.name)}>
            <KeyRound className="me-1.5 h-3.5 w-3.5" />
            {t("extraction.actions.enterPassword")}
          </Button>
        ) : canRetry ? (
          <Button size="sm" className="h-8" onClick={() => void retryTask(latest)} disabled={blocker !== null} title={blocker ?? undefined}>
            <RotateCcw className="me-1.5 h-3.5 w-3.5" />
            {t("extraction.actions.retry")}
          </Button>
        ) : (
          <Button
            size="sm"
            className="h-8"
            aria-disabled={blocker !== null}
            title={blocker ?? undefined}
            onClick={() => blocker === null && extractSet(set)}
            variant={blocker === null ? "default" : "secondary"}
          >
            <PackageOpen className="me-1.5 h-3.5 w-3.5" />
            {latest?.status === "extracted" ? t("extraction.actions.extractAgain") : t("extraction.actions.extract")}
          </Button>
        )}
        <Button variant="outline" size="sm" className="h-8" onClick={() => changePassword(set.key, set.name)} disabled={!!set.unsupported}>
          <KeyRound className="me-1.5 h-3.5 w-3.5" />
          {set.has_password ? t("extraction.actions.changePassword") : t("extraction.actions.setPassword")}
        </Button>
        <Button
          variant="outline"
          size="sm"
          className="h-8"
          disabled={latest?.status !== "extracted"}
          title={latest?.status !== "extracted" ? t("extraction.blocked.notExtracted") : undefined}
          onClick={() => latest && void openFolder(latest.destination)}
        >
          <FolderOpen className="me-1.5 h-3.5 w-3.5" />
          {t("extraction.actions.openExtracted")}
        </Button>
      </div>

      <div className="grid flex-1 content-start gap-x-8 gap-y-4 overflow-auto px-4 py-3 text-xs">
        <dl className="grid grid-cols-[6.5rem_minmax(0,1fr)] items-start gap-x-3 gap-y-2">
          <dt className="text-muted-foreground">{t("extraction.fields.format")}</dt>
          <dd>
            {FORMAT_LABEL[set.format]}
            {set.multipart && ` · ${t("extraction.fields.parts", { count: set.parts.length })}`}
            {set.unsupported && (
              <p className="mt-0.5 text-muted-foreground">{t("extraction.unsupported.generic")}</p>
            )}
          </dd>

          <dt className="text-muted-foreground">{t("extraction.fields.archiveSet")}</dt>
          <dd className="min-w-0">
            <ul className="space-y-0.5">
              {set.parts.map((p) => (
                <PartRow key={p.path} part={p} />
              ))}
            </ul>
            <Button
              variant="link"
              size="sm"
              className="h-6 px-0 text-xs"
              onClick={() => void useExtractionStore.getState().refreshSets()}
              disabled={scanning}
            >
              <RefreshCw className={cn("me-1 h-3 w-3", scanning && "animate-spin")} />
              {t("extraction.actions.rescan")}
            </Button>
          </dd>

          {set.missing_parts.length > 0 && (
            <>
              <dt className="text-destructive">{t("extraction.fields.missing")}</dt>
              <dd className="min-w-0 text-destructive">
                <ul>
                  {set.missing_parts.map((m) => (
                    <li key={m} className="flex items-center gap-1.5 truncate">
                      <XCircle className="h-3 w-3 shrink-0" aria-hidden />
                      {m}
                    </li>
                  ))}
                </ul>
              </dd>
            </>
          )}

          <dt className="text-muted-foreground">{t("extraction.fields.destination")}</dt>
          <dd className="min-w-0 truncate" title={destination ?? undefined}>{destination ?? "—"}</dd>

          <dt className="text-muted-foreground">{t("extraction.fields.password")}</dt>
          <dd className="flex items-center gap-2">
            {set.has_password ? t("extraction.password.provided") : t("extraction.password.none")}
            {set.has_password && (
              <Button variant="link" size="sm" className="h-auto px-0 text-xs" onClick={() => void forgetPassword(set.key)}>
                {t("extraction.password.forget")}
              </Button>
            )}
          </dd>
        </dl>

        <div className="space-y-4">
          <dl className="grid grid-cols-[6.5rem_minmax(0,1fr)] items-center gap-x-3 gap-y-2">
            <dt className="text-muted-foreground">{t("extraction.fields.progress")}</dt>
            <dd className="flex items-center gap-2">
              <div
                className="relative h-1.5 flex-1 overflow-hidden rounded-full bg-secondary"
                role="progressbar"
                aria-label={t("extraction.fields.progress")}
                aria-valuemin={0}
                aria-valuemax={100}
                aria-valuenow={progress === null ? undefined : Math.round(progress)}
              >
                {progress === null ? (
                  latest?.status === "extracting" && <div className="absolute inset-y-0 w-1/3 animate-pulse rounded-full bg-primary/60" />
                ) : (
                  <div
                    className={cn("h-full rounded-full", latest?.status === "extracted" ? "bg-success" : "bg-primary")}
                    style={{ width: `${progress}%` }}
                  />
                )}
              </div>
              <span className="w-9 shrink-0 text-right tabular-nums text-muted-foreground">
                {progress === null ? "—" : `${Math.floor(progress)}%`}
              </span>
            </dd>
            {latest && (
              <>
                <dt className="text-muted-foreground">{t("extraction.fields.extracted")}</dt>
                <dd>
                  {formatBytes(latest.extracted_bytes)}
                  {latest.total_bytes ? ` / ${formatBytes(latest.total_bytes)}` : ""}
                  {latest.total_entries != null &&
                    ` · ${t("extraction.fields.entries", { done: latest.extracted_entries, total: latest.total_entries })}`}
                </dd>
                <dt className="text-muted-foreground">{t("extraction.fields.elapsed")}</dt>
                <dd>{elapsed === null ? "—" : formatDuration(elapsed)}</dd>
                {latest.skipped_entries > 0 && (
                  <>
                    <dt className="text-muted-foreground">{t("extraction.fields.skipped")}</dt>
                    <dd title={t("extraction.fields.skippedHint")}>{latest.skipped_entries}</dd>
                  </>
                )}
                {latest.error && (
                  <>
                    <dt className="text-muted-foreground">{t("inspector.lastError")}</dt>
                    <dd className={latest.status === "failed" ? "text-destructive" : "text-muted-foreground"}>{latest.error}</dd>
                  </>
                )}
              </>
            )}
          </dl>

          <section aria-labelledby="extraction-policy-heading" className="space-y-2 border-t pt-3">
            <h3 id="extraction-policy-heading" className="font-medium">
              {t("extraction.policy.title")}
              <span className="ms-2 font-normal text-muted-foreground">{t("extraction.policy.global")}</span>
            </h3>
            <ExtractionPolicyForm compact />
          </section>
        </div>
      </div>
    </div>
  );
}
