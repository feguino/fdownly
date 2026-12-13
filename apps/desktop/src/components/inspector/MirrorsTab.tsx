import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Copy, Pencil, Plus, RefreshCw, ShieldAlert, ShieldCheck, Trash2 } from "@/components/ui/icons";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { useMirrorStore, splitUrls } from "@/stores/mirrors";
import { formatSpeed, cn } from "@/lib/utils";
import type { DetailedDownload } from "@/components/downloads/detailed/DetailedCells";
import type { DownloadMirror, MirrorStrategy, MirrorValidation, SourceActivity } from "@/types";

/**
 * Mirrors of one download (issue #23, docs/multi-mirror.md §4.6): the
 * sources, their test results and live activity, and how they are used.
 */

const EMPTY: SourceActivity[] = [];

function host(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
}

/** Signed URLs carry tokens in the query: hide it unless hovered. */
function shortUrl(url: string): string {
  try {
    const u = new URL(url);
    return `${u.origin}${u.pathname}${u.search ? "?…" : ""}`;
  } catch {
    return url;
  }
}

const VALIDATION_TONE: Record<MirrorValidation, string> = {
  pending: "text-muted-foreground",
  compatible: "text-success",
  no_ranges: "text-warning",
  incompatible: "text-destructive",
  failed: "text-destructive",
  unreachable: "text-warning",
};

function errorText(err: unknown) {
  return String(err).replace(/^Error:\s*/, "");
}

function Activity({ a }: { a: SourceActivity | undefined }) {
  const { t } = useTranslation();
  if (!a) return <span className="text-muted-foreground">—</span>;
  return (
    <span className={cn(a.state === "out" && "text-destructive", a.state === "active" && "text-primary")} title={a.error ?? undefined}>
      {t(`mirrors.state.${a.state}`)}
    </span>
  );
}

function MirrorRow({
  downloadId,
  mirror: m,
  activity: a,
  inUse,
}: {
  downloadId: string;
  mirror: DownloadMirror;
  activity: SourceActivity | undefined;
  inUse: boolean;
}) {
  const { t } = useTranslation();
  const store = useMirrorStore.getState();
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(m.url);
  const [limit, setLimit] = useState(m.max_connections?.toString() ?? "");
  useEffect(() => setLimit(m.max_connections?.toString() ?? ""), [m.max_connections]);

  const act = (p: Promise<void>) => p.catch((err) => toast.error(t("mirrors.actionFailed"), { description: errorText(err) }));
  const saveUrl = () => {
    setEditing(false);
    if (draft.trim() && draft.trim() !== m.url) void act(store.update(downloadId, m.id, { url: draft.trim() }));
    else setDraft(m.url);
  };
  const saveLimit = () => {
    const n = parseInt(limit, 10);
    const next = Number.isFinite(n) && n > 0 ? Math.min(n, 64) : null;
    if (next !== m.max_connections) void act(store.update(downloadId, m.id, { max_connections: next }));
  };

  return (
    <tr className={cn("border-t", !m.enabled && "opacity-60")}>
      <td className="max-w-0 py-1.5 pe-2">
        {editing ? (
          <Input
            autoFocus
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            onBlur={saveUrl}
            onKeyDown={(e) => {
              if (e.key === "Enter") saveUrl();
              if (e.key === "Escape") {
                setDraft(m.url);
                setEditing(false);
              }
            }}
            className="h-7 font-mono text-xs"
            aria-label={t("mirrors.replaceUrl")}
          />
        ) : (
          <div className="truncate" title={shortUrl(m.url)}>
            <span className="font-medium">{host(m.url)}</span>
            {inUse && <span className="ms-2 text-primary">{t("mirrors.inUse")}</span>}
          </div>
        )}
      </td>
      <td className={cn("whitespace-nowrap pe-2", VALIDATION_TONE[m.validation])} title={m.last_error ?? undefined}>
        {t(`mirrors.validation.${m.validation}`)}
      </td>
      <td className="whitespace-nowrap pe-2">
        <Activity a={a} />
      </td>
      <td className="whitespace-nowrap pe-2 tabular-nums">{a && a.speed > 0 ? formatSpeed(a.speed) : "—"}</td>
      <td className="pe-2 tabular-nums">{a ? `${a.active_connections} · ${a.segments_completed}` : "—"}</td>
      <td className="pe-2">
        <Input
          type="number"
          min={0}
          value={m.priority}
          onChange={(e) => void act(store.update(downloadId, m.id, { priority: parseInt(e.target.value, 10) || 0 }))}
          className="h-7 w-14 text-xs"
          aria-label={t("mirrors.priority")}
        />
      </td>
      <td className="pe-2">
        <Input
          type="number"
          min={0}
          max={64}
          placeholder={t("mirrors.auto")}
          value={limit}
          onChange={(e) => setLimit(e.target.value)}
          onBlur={saveLimit}
          onKeyDown={(e) => e.key === "Enter" && saveLimit()}
          className="h-7 w-16 text-xs"
          aria-label={t("mirrors.limit")}
        />
      </td>
      <td className="pe-1">
        <Switch
          checked={m.enabled}
          onCheckedChange={(enabled) => void act(store.update(downloadId, m.id, { enabled }))}
          aria-label={t("mirrors.enabled")}
        />
      </td>
      <td className="whitespace-nowrap text-end">
        <Button variant="ghost" size="icon" className="h-7 w-7" title={t("mirrors.test")} aria-label={t("mirrors.test")} onClick={() => void act(store.test(downloadId, m.id))}>
          <RefreshCw className="h-3.5 w-3.5" />
        </Button>
        <Button variant="ghost" size="icon" className="h-7 w-7" title={t("mirrors.replaceUrl")} aria-label={t("mirrors.replaceUrl")} onClick={() => setEditing(true)}>
          <Pencil className="h-3.5 w-3.5" />
        </Button>
        <Button
          variant="ghost"
          size="icon"
          className="h-7 w-7"
          title={t("mirrors.copyUrl")}
          aria-label={t("mirrors.copyUrl")}
          onClick={() =>
            void navigator.clipboard.writeText(m.url).then(
              () => toast.success(t("mirrors.urlCopied")),
              () => toast.error(t("toasts.copyUrlFailed"))
            )
          }
        >
          <Copy className="h-3.5 w-3.5" />
        </Button>
        <Button variant="ghost" size="icon" className="h-7 w-7 text-destructive" title={t("mirrors.remove")} aria-label={t("mirrors.remove")} onClick={() => void act(store.remove(downloadId, m.id))}>
          <Trash2 className="h-3.5 w-3.5" />
        </Button>
      </td>
    </tr>
  );
}

export function MirrorsTab({ download: d }: { download: DetailedDownload }) {
  const { t } = useTranslation();
  const set = useMirrorStore((s) => s.sets.get(d.id));
  const activity = useMirrorStore((s) => s.activity.get(d.id) ?? EMPTY);
  const [newUrls, setNewUrls] = useState("");

  useEffect(() => {
    void useMirrorStore.getState().load(d.id);
  }, [d.id]);

  const running = d.status === "downloading";
  const byId = useMemo(() => new Map(activity.map((a) => [a.mirror_id ?? "primary", a])), [activity]);
  const totalSpeed = running ? activity.reduce((n, a) => n + a.speed, 0) : 0;
  const verified = !!d.checksum;
  const mirrors = set?.mirrors ?? [];
  const act = (p: Promise<void>) => p.catch((err) => toast.error(t("mirrors.actionFailed"), { description: errorText(err) }));

  const add = () => {
    const urls = splitUrls(newUrls);
    if (urls.length === 0) {
      toast.error(t("mirrors.invalidUrl"));
      return;
    }
    void act(useMirrorStore.getState().add(d.id, urls).then(() => setNewUrls("")));
  };

  return (
    <div className="flex h-full flex-col overflow-auto px-4 py-3 text-xs">
      <div className="flex flex-wrap items-center gap-3">
        <span className="font-medium">{t("mirrors.sources", { count: mirrors.length + 1 })}</span>
        <Select
          value={set?.strategy ?? "adaptive"}
          onValueChange={(v) => void act(useMirrorStore.getState().setStrategy(d.id, v as MirrorStrategy))}
        >
          <SelectTrigger className="h-7 w-48 text-xs" aria-label={t("mirrors.strategy")}>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="adaptive" className="text-xs">{t("mirrors.strategies.adaptive")}</SelectItem>
            <SelectItem value="failover" className="text-xs">{t("mirrors.strategies.failover")}</SelectItem>
          </SelectContent>
        </Select>
        {running && totalSpeed > 0 && <span className="tabular-nums text-muted-foreground">{formatSpeed(totalSpeed)}</span>}
        <Button
          variant="outline"
          size="sm"
          className="ms-auto h-7"
          disabled={mirrors.length === 0}
          onClick={() => void act(useMirrorStore.getState().test(d.id))}
        >
          <RefreshCw className="me-1.5 h-3.5 w-3.5" />
          {t("mirrors.testAll")}
        </Button>
      </div>

      <p className={cn("mt-2 flex items-start gap-2", verified ? "text-muted-foreground" : "text-warning")}>
        {verified ? <ShieldCheck className="mt-0.5 h-3.5 w-3.5 shrink-0" /> : <ShieldAlert className="mt-0.5 h-3.5 w-3.5 shrink-0" />}
        <span>{t(verified ? "mirrors.verifiedNote" : "mirrors.unverifiedNote")}</span>
      </p>

      <table className="mt-3 w-full table-fixed">
        <colgroup>
          <col />
          <col className="w-28" />
          <col className="w-20" />
          <col className="w-20" />
          <col className="w-16" />
          <col className="w-16" />
          <col className="w-20" />
          <col className="w-12" />
          <col className="w-32" />
        </colgroup>
        <thead className="text-start text-muted-foreground">
          <tr>
            <th className="pb-1 text-start font-normal">{t("mirrors.source")}</th>
            <th className="pb-1 text-start font-normal">{t("mirrors.testResult")}</th>
            <th className="pb-1 text-start font-normal">{t("mirrors.status")}</th>
            <th className="pb-1 text-start font-normal">{t("mirrors.speed")}</th>
            <th className="pb-1 text-start font-normal" title={t("mirrors.connectionsSegmentsHint")}>{t("mirrors.connectionsSegments")}</th>
            <th className="pb-1 text-start font-normal">{t("mirrors.priority")}</th>
            <th className="pb-1 text-start font-normal">{t("mirrors.limit")}</th>
            <th className="pb-1 text-start font-normal">{t("mirrors.enabled")}</th>
            <th />
          </tr>
        </thead>
        <tbody>
          <tr className="border-t">
            <td className="max-w-0 truncate py-1.5 pe-2" title={shortUrl(d.final_url ?? d.url)}>
              <span className="font-medium">{host(d.final_url ?? d.url)}</span>
              {!set?.active_source && mirrors.length > 0 && <span className="ms-2 text-muted-foreground">{t("mirrors.primary")}</span>}
            </td>
            <td className="pe-2 text-muted-foreground">{t("mirrors.primary")}</td>
            <td className="pe-2">
              <Activity a={byId.get("primary")} />
            </td>
            <td className="pe-2 tabular-nums">{byId.get("primary")?.speed ? formatSpeed(byId.get("primary")!.speed) : "—"}</td>
            <td className="pe-2 tabular-nums">
              {byId.get("primary") ? `${byId.get("primary")!.active_connections} · ${byId.get("primary")!.segments_completed}` : "—"}
            </td>
            <td colSpan={4} />
          </tr>
          {mirrors.map((m) => (
            <MirrorRow key={m.id} downloadId={d.id} mirror={m} activity={byId.get(m.id)} inUse={set?.active_source === m.id} />
          ))}
        </tbody>
      </table>

      <div className="mt-3 flex gap-2">
        <Input
          value={newUrls}
          onChange={(e) => setNewUrls(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && add()}
          placeholder={t("mirrors.addPlaceholder")}
          className="h-8 font-mono text-xs"
          aria-label={t("mirrors.add")}
        />
        <Button size="sm" className="h-8" onClick={add} disabled={!newUrls.trim()}>
          <Plus className="me-1.5 h-3.5 w-3.5" />
          {t("mirrors.add")}
        </Button>
      </div>
      <p className="mt-2 text-muted-foreground">{t(running ? "mirrors.appliesNextStart" : "mirrors.hint")}</p>
    </div>
  );
}
