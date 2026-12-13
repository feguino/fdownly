import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import {
  AlertTriangle,
  CheckCircle2,
  ClipboardPaste,
  Download as DownloadIcon,
  FileDown,
  FileUp,
  Globe,
  Inbox,
  Link2,
  Loader2,
  RefreshCw,
  Trash2,
  X,
  XCircle,
} from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import { WorkspaceHeader } from "@/components/layout/WorkspaceHeader";
import { WorkspaceEmptyState } from "@/components/layout/WorkspaceEmptyState";
import { HEADER_BUTTON, HEADER_SWITCH, WORKSPACE_CARD } from "@/components/layout/workspace-styles";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Switch } from "@/components/ui/switch";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { useLinkCollector, isHtmlLink, type CollectedLink } from "@/stores/link-collector";
import { useDownloadStore } from "@/stores/downloads";
import { useQueueStore, translateQueueName } from "@/stores/queues";
import { useUIStore } from "@/stores/ui";
import {
  addLinksAsDownloads,
  collectUrls,
  existingDownloadFor,
  existingDownloadIndex,
  exportLinksToFile,
  importLinksFromFile,
  parseLinkFile,
  probeLinks,
} from "@/lib/link-collector";
import { formatBytes, cn } from "@/lib/utils";
import { showDownloadsWorkspace } from "@/stores/extraction";

const DEFAULT_QUEUE_ID = "00000000-0000-0000-0000-000000000000";

type RowState = "pending" | "checking" | "ready" | "page" | "duplicate" | "error";

function hostOf(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return "";
  }
}

/**
 * Link Collector workspace (DL-009, issues doc §10.6): review staged links
 * (name, size, reachable, already downloaded, web page), edit names, pick
 * which to add, then add them to a queue. Each file goes to its category's
 * folder, as in the New Download dialog.
 */
export function LinkCollectorView() {
  const { t } = useTranslation();
  const links = useLinkCollector((s) => s.links);
  const watchClipboard = useLinkCollector((s) => s.watchClipboard);
  const downloads = useDownloadStore((s) => s.downloads);
  const queues = useQueueStore((s) => s.queues);
  const selectedQueueId = useQueueStore((s) => s.selectedQueueId);
  const [queueId, setQueueId] = useState<string>(selectedQueueId ?? DEFAULT_QUEUE_ID);
  const [start, setStart] = useState(true);
  const [adding, setAdding] = useState(false);
  const [editing, setEditing] = useState<string | null>(null);

  const index = useMemo(() => existingDownloadIndex(downloads.values()), [downloads]);

  const rows = useMemo(
    () =>
      links.map((link) => {
        const existing = existingDownloadFor(link, index);
        let state: RowState;
        if (link.probe === "checking") state = "checking";
        else if (link.probe === "error") state = "error";
        else if (existing) state = "duplicate";
        else if (link.probe === "pending") state = "pending";
        else if (isHtmlLink(link)) state = "page";
        else state = "ready";
        return { link, existing, state };
      }),
    [links, index]
  );

  const checked = rows.filter((r) => r.link.checked);
  const addable = checked.filter((r) => r.state !== "error" && r.state !== "checking");
  const allChecked = rows.length > 0 && checked.length === rows.length;
  const pendingIds = rows.filter((r) => r.state === "pending" || r.state === "error").map((r) => r.link.id);
  const store = useLinkCollector.getState;

  const pasteFromClipboard = async () => {
    try {
      const text = await navigator.clipboard.readText();
      collectUrls(parseLinkFile(text, "clipboard.txt"), "paste");
    } catch {
      toast.error(t("collector.pasteFailed"));
    }
  };

  const add = async () => {
    const toAdd = addable.map((r) => r.link);
    if (toAdd.length === 0) {
      toast.error(t("toasts.nothingSelected"));
      return;
    }
    setAdding(true);
    try {
      const n = await addLinksAsDownloads(toAdd, { queueId, start });
      if (n > 0) {
        toast.success(start ? t("toasts.addedAndStarted", { n }) : t("toasts.addedToQueue", { n }));
      }
      if (n < toAdd.length) toast.warning(t("collector.someNotAdded", { count: toAdd.length - n }));
    } catch (err) {
      toast.error(t("collector.addFailed"), { description: String(err) });
    } finally {
      setAdding(false);
    }
  };

  const exportRows = (which: CollectedLink[]) =>
    exportLinksToFile(
      which.map((l) => ({ url: l.url, filename: l.filename, size: l.size })),
      "fdownly-links.txt"
    );

  const toggleWatch = (on: boolean) => {
    useLinkCollector.getState().setWatchClipboard(on);
    void syncClipboardWatch(on);
    toast.info(on ? t("collector.watchOn") : t("collector.watchOff"));
  };

  return (
    <div className="flex h-full min-w-0 flex-col bg-ground">
      <WorkspaceHeader title={t("collector.title")} summary={links.length > 0 ? links.length : undefined}>
        <Button variant="outline" size="sm" className={HEADER_BUTTON} onClick={() => void pasteFromClipboard()}>
          <ClipboardPaste className="h-4 w-4 me-1.5" />
          {t("collector.paste")}
        </Button>
        <Button variant="outline" size="sm" className={HEADER_BUTTON} onClick={() => void importLinksFromFile()}>
          <FileUp className="h-4 w-4 me-1.5" />
          {t("collector.import")}
        </Button>
        {links.length > 0 && (
          <>
            <Button variant="outline" size="sm" className={HEADER_BUTTON} disabled={pendingIds.length === 0} onClick={() => void probeLinks(pendingIds)}>
              <RefreshCw className="h-4 w-4 me-1.5" />
              {t("collector.check")}
            </Button>
            <Button
              variant="outline"
              size="sm"
              className={HEADER_BUTTON}
              onClick={() => void exportRows(checked.length > 0 ? checked.map((r) => r.link) : links)}
            >
              <FileDown className="h-4 w-4 me-1.5" />
              {t("collector.export")}
            </Button>
            <Button
              variant="outline"
              size="sm"
              className={HEADER_BUTTON}
              disabled={checked.length === 0}
              onClick={() => store().remove(checked.map((r) => r.link.id))}
            >
              <Trash2 className="h-4 w-4 me-1.5" />
              {t("collector.removeSelected")}
            </Button>
            <Button
              variant="outline"
              size="sm"
              className={HEADER_BUTTON}
              onClick={() =>
                useUIStore.getState().openConfirmDialog({
                  title: t("collector.clearTitle"),
                  description: t("collector.clearDesc", { count: links.length }),
                  confirmLabel: t("collector.clear"),
                  variant: "destructive",
                  onConfirm: () => store().clear(),
                })
              }
            >
              <X className="h-4 w-4 me-1.5" />
              {t("collector.clear")}
            </Button>
          </>
        )}
        {/* Clipboard watching (DL-011) */}
        <label className={HEADER_SWITCH} title={t("collector.watchHint")}>
          <Switch checked={watchClipboard} onCheckedChange={toggleWatch} />
          {t("collector.watchClipboard")}
        </label>
      </WorkspaceHeader>

      {links.length === 0 ? (
        <WorkspaceEmptyState
          icon={Inbox}
          badgeIcon={Link2}
          title={t("collector.emptyTitle")}
          description={t("collector.emptyHint")}
          actions={
            <>
              <Button size="lg" className="gap-2 w-full sm:w-auto" onClick={() => void pasteFromClipboard()}>
                <ClipboardPaste className="h-4 w-4" />
                {t("collector.paste")}
              </Button>
              <Button variant="outline" size="lg" className="gap-2 w-full sm:w-auto" onClick={() => void importLinksFromFile()}>
                <FileUp className="h-4 w-4" />
                {t("collector.import")}
              </Button>
            </>
          }
          tip={t("collector.watchHint")}
        />
      ) : (
        <div className={WORKSPACE_CARD}>
          <div className="flex-1 overflow-auto">
            <table className="w-full text-sm">
              <thead className="sticky top-0 z-10 bg-card text-xs text-muted-foreground">
                <tr className="h-9 border-b">
                  <th className="w-8 px-3 py-2 text-start">
                    <Checkbox
                      checked={allChecked ? true : checked.length > 0 ? "indeterminate" : false}
                      onCheckedChange={(v) => store().setChecked(links.map((l) => l.id), v === true)}
                      aria-label={t("collector.selectAll")}
                    />
                  </th>
                  <th className="px-2 py-2 text-start font-medium">{t("collector.name")}</th>
                  <th className="px-2 py-2 text-start font-medium">{t("collector.site")}</th>
                  <th className="px-2 py-2 text-end font-medium">{t("collector.size")}</th>
                  <th className="px-2 py-2 text-start font-medium">{t("collector.status")}</th>
                  <th className="px-2 py-2 text-start font-medium">{t("collector.source")}</th>
                  <th className="w-8" />
                </tr>
              </thead>
              <tbody>
                {rows.map(({ link, existing, state }) => (
                  <tr key={link.id} className={cn("h-11 border-b last:border-b-0 hover:bg-accent/40", !link.checked && "text-muted-foreground")}>
                    <td className="px-3 py-1.5">
                      <Checkbox
                        checked={link.checked}
                        onCheckedChange={(v) => store().setChecked([link.id], v === true)}
                        aria-label={link.filename}
                      />
                    </td>
                    <td className="max-w-[22rem] px-2 py-1.5">
                      {editing === link.id ? (
                        <Input
                          autoFocus
                          defaultValue={link.filename}
                          className="h-7 text-sm"
                          onBlur={(e) => {
                            store().rename(link.id, e.target.value.trim() || link.filename);
                            setEditing(null);
                          }}
                          onKeyDown={(e) => {
                            if (e.key === "Enter") (e.target as HTMLInputElement).blur();
                            if (e.key === "Escape") setEditing(null);
                          }}
                        />
                      ) : (
                        <button
                          type="button"
                          className="block max-w-full truncate text-start hover:underline"
                          title={`${link.filename}\n${t("collector.renameHint")}`}
                          onDoubleClick={() => setEditing(link.id)}
                          onKeyDown={(e) => e.key === "F2" && setEditing(link.id)}
                        >
                          {link.filename}
                        </button>
                      )}
                    </td>
                    <td className="max-w-[12rem] truncate px-2 py-1.5 text-xs text-muted-foreground" title={hostOf(link.url)}>
                      {hostOf(link.url)}
                    </td>
                    <td className="px-2 py-1.5 text-end text-xs tabular-nums">
                      {link.size != null ? formatBytes(link.size) : "—"}
                    </td>
                    <td className="px-2 py-1.5 text-xs">
                      <StatusCell state={state} error={link.error} existingName={existing?.filename} />
                    </td>
                    <td className="px-2 py-1.5 text-xs text-muted-foreground">{t(`collector.sources.${link.source}`)}</td>
                    <td className="px-1 py-1.5">
                      <Button
                        variant="ghost"
                        size="icon"
                        className="h-7 w-7"
                        onClick={() => store().remove([link.id])}
                        aria-label={t("collector.remove")}
                        title={t("collector.remove")}
                      >
                        <X className="h-3.5 w-3.5" />
                      </Button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          {/* Footer: where the checked links go */}
          <div className="flex flex-wrap items-center gap-3 border-t px-4 py-2.5">
            <span className="text-xs text-muted-foreground">{t("collector.destinationHint")}</span>
            <div className="ms-auto flex items-center gap-2">
              <Label className="text-xs text-muted-foreground">{t("collector.queue")}</Label>
              <Select value={queueId} onValueChange={setQueueId}>
                <SelectTrigger className="h-8 w-44 text-sm">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {Array.from(queues.values()).map((q) => (
                    <SelectItem key={q.id} value={q.id}>
                      {translateQueueName(q.name)}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              <Switch id="collector-start" checked={start} onCheckedChange={setStart} />
              <Label htmlFor="collector-start" className="cursor-pointer text-xs font-normal">
                {t("collector.startNow")}
              </Label>
              <Button
                size="sm"
                disabled={adding || addable.length === 0}
                onClick={async () => {
                  await add();
                  if (useLinkCollector.getState().links.length === 0) showDownloadsWorkspace();
                }}
              >
                {adding ? <Loader2 className="h-4 w-4 me-1.5 animate-spin" /> : <DownloadIcon className="h-4 w-4 me-1.5" />}
                {t("collector.addSelected", { count: addable.length })}
              </Button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

function StatusCell({ state, error, existingName }: { state: RowState; error: string | null; existingName?: string }) {
  const { t } = useTranslation();
  switch (state) {
    case "checking":
      return (
        <span className="flex items-center gap-1 text-muted-foreground">
          <Loader2 className="h-3.5 w-3.5 animate-spin" />
          {t("collector.state.checking")}
        </span>
      );
    case "pending":
      return <span className="text-muted-foreground">{t("collector.state.pending")}</span>;
    case "ready":
      return (
        <span className="flex items-center gap-1 text-success">
          <CheckCircle2 className="h-3.5 w-3.5" />
          {t("collector.state.ready")}
        </span>
      );
    case "page":
      return (
        <span className="flex items-center gap-1 text-warning" title={t("collector.state.pageHint")}>
          <Globe className="h-3.5 w-3.5" />
          {t("collector.state.page")}
        </span>
      );
    case "duplicate":
      return (
        <span className="flex items-center gap-1 text-warning" title={existingName}>
          <AlertTriangle className="h-3.5 w-3.5" />
          {t("collector.state.duplicate")}
        </span>
      );
    case "error":
      return (
        <span className="flex items-center gap-1 text-destructive" title={error ?? undefined}>
          <XCircle className="h-3.5 w-3.5" />
          {t("collector.state.error")}
        </span>
      );
  }
}

/** Tell the backend whether to watch the clipboard (DL-011). */
export async function syncClipboardWatch(enabled: boolean): Promise<void> {
  const isTauri = (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;
  if (!isTauri) return;
  const { invoke } = await import("@tauri-apps/api/core");
  await invoke("set_clipboard_watch", { enabled }).catch((err) => console.error("[Collector] clipboard watch:", err));
}
