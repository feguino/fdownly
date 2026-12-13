import { useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { Copy, ExternalLink, FolderOpen, RefreshCw } from "@/components/ui/icons";
import { Input } from "@/components/ui/input";
import { Button } from "@/components/ui/button";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { useQueueStore } from "@/stores/queues";
import { useCategoryStore } from "@/stores/categories";
import { usePackageStore, usePackagesArray } from "@/stores/packages";
import { formatBytes, formatSpeed, formatDuration, cn } from "@/lib/utils";
import { progressTone } from "@/lib/progress-tone";
import { copyDownloadUrl, openDownloadFolder, openDownloadedFile } from "@/lib/download-actions";
import { assignToPackage, removeFromPackage } from "@/components/downloads/detailed/package-commands";
import { StatusPill, type DetailedDownload } from "@/components/downloads/detailed/DetailedCells";
import { PrioritySelect } from "@/components/downloads/PrioritySelect";
import { ALGORITHM_LABEL } from "@/lib/checksum";
import { useAutosaveField, type SaveState } from "./useAutosaveField";
import type { Checksum, Download } from "@/types";

const NO_PACKAGE = "__none__";

function hostOf(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return "—";
  }
}

/** Hide query strings, which often carry tokens, unless the user hovers for the full URL. */
function shortUrl(url: string): string {
  try {
    const u = new URL(url);
    return `${u.origin}${u.pathname}${u.search ? "?…" : ""}`;
  } catch {
    return url;
  }
}

/**
 * One block per connection, as wide as its share of the file and filled as far
 * as it got: the detailed view of progress that the list keeps to one bar.
 */
function SegmentBar({ download: d }: { download: Download }) {
  const { t } = useTranslation();
  if (!d.size || d.segments.length < 2 || d.torrent) return null;
  const size = d.size;
  return (
    <div className="border-b px-4 py-2.5">
      <div className="mb-1.5 flex items-center justify-between text-xs text-muted-foreground">
        <span>{t("inspector.segments")}</span>
        <span className="tabular-nums">{d.segments.length}</span>
      </div>
      <div className="flex h-3 gap-0.5" role="img" aria-label={t("inspector.segments")}>
        {d.segments.map((s) => {
          const len = Math.max(1, s.end - s.start + 1);
          const pct = s.complete ? 100 : Math.min(100, (s.downloaded / len) * 100);
          return (
            <div
              key={s.index}
              className="relative overflow-hidden rounded-sm bg-track"
              style={{ flexGrow: len / size, flexBasis: 0 }}
              title={`#${s.index + 1}: ${Math.floor(pct)}%`}
            >
              <div
                className={cn("h-full", progressTone(d.status))}
                style={{ width: `${pct}%` }}
              />
            </div>
          );
        })}
      </div>
    </div>
  );
}

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <>
      <dt className="text-muted-foreground">{label}</dt>
      <dd className="min-w-0 truncate">{children}</dd>
    </>
  );
}

const STATUS_TONE: Record<Checksum["status"], string> = {
  pending: "text-muted-foreground",
  verifying: "text-muted-foreground",
  verified: "text-success",
  mismatch: "text-destructive",
  error: "text-destructive",
};

/** Expected hash, editable; its check result; "check again" (DL-004). */
function ChecksumField({ download: d }: { download: DetailedDownload }) {
  const { t } = useTranslation();
  const [state, setState] = useState<SaveState>({ kind: "idle" });
  const c = d.checksum ?? null;
  const field = useAutosaveField(
    c ? `${c.algorithm}:${c.expected}` : "",
    async (next) => {
      await invoke("set_download_checksum", { id: d.id, checksum: next.trim() || null });
    },
    setState
  );
  const status = c ? t(`checksum.status.${c.status}`) : t("checksum.status.notChecked");
  const detail =
    c?.status === "mismatch" && c.actual
      ? t("checksum.actualWas", { actual: c.actual })
      : c?.status === "error"
        ? c.error ?? ""
        : "";

  return (
    <>
      <dt className="text-muted-foreground">{t("checksum.label")}</dt>
      <dd className="min-w-0 space-y-1">
        <Input
          {...field}
          className="h-7 font-mono text-xs"
          placeholder={t("checksum.placeholder")}
          spellCheck={false}
          autoComplete="off"
          aria-label={t("checksum.label")}
          aria-invalid={state.kind === "error"}
        />
        <div className="flex items-center gap-2">
          <span className={c ? STATUS_TONE[c.status] : "text-muted-foreground"} role="status">
            {c ? `${ALGORITHM_LABEL[c.algorithm]} · ${status}` : status}
          </span>
          {c && d.status === "completed" && c.status !== "verifying" && (
            <Button
              variant="ghost"
              size="sm"
              className="h-6 px-2 text-xs"
              onClick={() => void invoke("verify_download_checksum", { id: d.id }).catch(() => undefined)}
            >
              <RefreshCw className="me-1 h-3 w-3" />
              {t("checksum.checkAgain")}
            </Button>
          )}
        </div>
        {state.kind === "error" && <p className="text-destructive">{state.message}</p>}
        {detail && (
          <p className="truncate font-mono text-destructive" title={detail}>
            {detail}
          </p>
        )}
      </dd>
    </>
  );
}

export function DownloadTab({ download: d }: { download: DetailedDownload }) {
  const { t } = useTranslation();
  const queue = useQueueStore((s) => s.queues.get(d.queue_id));
  const category = useCategoryStore((s) => (d.category_id ? s.categories.get(d.category_id) : undefined));
  const packages = usePackagesArray();
  const packageId = usePackageStore((s) => s.membership.get(d.id) ?? null);
  const active = d.status === "downloading";
  const dateFmt = (iso: string | null) =>
    iso ? new Date(iso).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" }) : "—";

  const changePackage = (value: string) => {
    if (value === NO_PACKAGE) void removeFromPackage([d.id]);
    else {
      const pkg = packages.find((p) => p.id === value);
      if (pkg) void assignToPackage([d.id], pkg);
    }
  };

  return (
    <div className="flex h-full flex-col">
      <div className="flex items-center gap-3 border-b px-4 py-3">
        <div className="min-w-0 flex-1">
          <h2 className="truncate text-sm font-semibold" title={d.filename}>{d.filename}</h2>
          <p className="truncate text-xs text-muted-foreground" title={d.url}>{shortUrl(d.url)}</p>
        </div>
        <StatusPill status={d.status} />
        {d.status === "completed" && (
          <Button variant="outline" size="sm" className="h-8" onClick={() => openDownloadedFile(d)}>
            <ExternalLink className="me-1.5 h-3.5 w-3.5" />
            {t("downloadItem.openFile")}
          </Button>
        )}
        <Button variant="outline" size="sm" className="h-8" onClick={() => copyDownloadUrl(d)}>
          <Copy className="me-1.5 h-3.5 w-3.5" />
          {t("downloadItem.copyUrl")}
        </Button>
        <Button variant="outline" size="sm" className="h-8" onClick={() => openDownloadFolder(d)}>
          <FolderOpen className="me-1.5 h-3.5 w-3.5" />
          {t("categories.openFolder")}
        </Button>
      </div>

      <SegmentBar download={d} />

      <div className="grid flex-1 content-start gap-x-8 overflow-auto px-4 py-3 text-xs lg:grid-cols-2">
        <dl className="grid grid-cols-[8rem_1fr] items-center gap-x-3 gap-y-2">
          <dt className="text-muted-foreground">{t("packages.packageLabel")}</dt>
          <dd>
            <Select value={packageId ?? NO_PACKAGE} onValueChange={changePackage}>
              <SelectTrigger className="h-7 text-xs" aria-label={t("packages.packageLabel")}>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value={NO_PACKAGE} className="text-xs">{t("packages.noPackage")}</SelectItem>
                {packages.map((p) => (
                  <SelectItem key={p.id} value={p.id} className="text-xs">{p.name}</SelectItem>
                ))}
              </SelectContent>
            </Select>
          </dd>
          <Field label={t("inspector.host")}>{hostOf(d.final_url ?? d.url)}</Field>
          <Field label={t("inspector.destination")}>
            <span title={d.destination}>{d.destination}</span>
          </Field>
          <Field label={t("detailedView.columns.queue")}>{queue?.name ?? "—"}</Field>
          <dt className="text-muted-foreground">{t("detailedView.columns.priority")}</dt>
          <dd>
            <PrioritySelect downloadId={d.id} className="h-7 w-40" />
          </dd>
          <Field label={t("detailedView.columns.category")}>{category?.name ?? "—"}</Field>
          <ChecksumField download={d} />
        </dl>

        <dl className="grid grid-cols-[8rem_1fr] items-center gap-x-3 gap-y-2">
          <Field label={t("detailedView.columns.size")}>{d.size != null ? formatBytes(d.size) : t("inspector.unknown")}</Field>
          <Field label={t("inspector.downloaded")}>{formatBytes(d.downloaded)}</Field>
          <Field label={t("detailedView.columns.speed")}>{active && d.speed ? formatSpeed(d.speed) : "—"}</Field>
          <Field label={t("detailedView.columns.eta")}>{active && d.eta ? formatDuration(d.eta) : "—"}</Field>
          <Field label={t("inspector.segments")}>{d.segments.length || "—"}</Field>
          <Field label={t("inspector.retries")}>{d.retry_count ?? 0}</Field>
          <Field label={t("detailedView.columns.added")}>{dateFmt(d.created_at)}</Field>
          <Field label={t("inspector.completed")}>{dateFmt(d.completed_at)}</Field>
          {d.error && (
            <Field label={t("inspector.lastError")}>
              <span className="text-destructive" title={d.error}>{d.error}</span>
            </Field>
          )}
        </dl>
      </div>
    </div>
  );
}
