import { useState } from "react";
import { useTranslation } from "react-i18next";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { Folder, FolderOpen, Info, Trash2, CheckCircle2, AlertCircle, Loader2 } from "@/components/ui/icons";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { usePackageStore, resolvePackageFolder } from "@/stores/packages";
import { useQueuesArray, translateQueueName } from "@/stores/queues";
import { useSettingsStore } from "@/stores/settings";
import { useDownloadStore } from "@/stores/downloads";
import { aggregatePackage } from "@/lib/package-aggregate";
import { confirmDeletePackage } from "@/components/downloads/detailed/package-commands";
import { useAutosaveField, type SaveState } from "./useAutosaveField";
import type { Package, PackageOptions } from "@/types";

const isTauri = () =>
  typeof window !== "undefined" &&
  (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

const DEFAULT_QUEUE = "__default__";

function SaveIndicator({ state }: { state: SaveState }) {
  const { t } = useTranslation();
  if (state.kind === "idle") return <span className="text-muted-foreground">{t("inspector.autosaveHint")}</span>;
  if (state.kind === "saving")
    return (
      <span className="flex items-center gap-1.5 text-muted-foreground">
        <Loader2 className="h-3.5 w-3.5 animate-spin" /> {t("inspector.saving")}
      </span>
    );
  if (state.kind === "saved")
    return (
      <span className="flex items-center gap-1.5 text-success">
        <CheckCircle2 className="h-3.5 w-3.5" /> {t("inspector.saved")}
      </span>
    );
  return (
    <span className="flex items-center gap-1.5 text-destructive" role="alert">
      <AlertCircle className="h-3.5 w-3.5" /> {state.message}
    </span>
  );
}

export function PackageTab({ pkg }: { pkg: Package }) {
  const { t } = useTranslation();
  const [saveState, setSaveState] = useState<SaveState>({ kind: "idle" });
  const queues = useQueuesArray();
  const defaultPath = useSettingsStore((s) => s.settings.default_download_path);
  const downloads = useDownloadStore((s) => s.downloads);
  const members = pkg.member_ids.map((id) => downloads.get(id)).filter((d) => d !== undefined);
  const agg = aggregatePackage(members);

  const save = (options: PackageOptions) => usePackageStore.getState().updatePackage(pkg.id, options).then(() => {});
  const saveNow = async (options: PackageOptions) => {
    setSaveState({ kind: "saving" });
    try {
      await save(options);
      setSaveState({ kind: "saved" });
    } catch (err) {
      setSaveState({ kind: "error", message: String(err).replace(/^Error:\s*/, "") });
    }
  };

  const name = useAutosaveField(pkg.name, (v) => save({ name: v }), setSaveState);
  const parent = useAutosaveField(pkg.parent_path ?? "", (v) => save({ parent_path: v.trim() || null }), setSaveState);
  const folder = useAutosaveField(pkg.folder_name, (v) => save({ folder_name: v }), setSaveState);

  const browse = async () => {
    if (!isTauri()) return;
    const selected = await openDialog({ directory: true, multiple: false, title: t("packages.fields.downloadPath") });
    if (typeof selected === "string") void saveNow({ parent_path: selected });
  };

  const summary = [
    t("packages.summary.items", { count: agg.count }),
    agg.counts.completed ? t("packages.summary.completed", { n: agg.counts.completed }) : null,
    agg.counts.downloading ? t("packages.summary.downloading", { n: agg.counts.downloading }) : null,
    agg.counts.failed ? t("packages.summary.failed", { n: agg.counts.failed }) : null,
  ]
    .filter(Boolean)
    .join(" · ");

  return (
    <div className="flex h-full flex-col">
      <div className="flex items-center gap-3 border-b px-4 py-3">
        <Folder className="h-9 w-9 shrink-0 fill-amber-300/70 text-warning" aria-hidden />
        <div className="min-w-0 flex-1">
          <h2 className="truncate text-sm font-semibold">{pkg.name}</h2>
          <p className="truncate text-xs text-muted-foreground">
            {t("packages.packageLabel")} · {summary}
          </p>
        </div>
        <Button variant="ghost" size="sm" className="text-destructive hover:text-destructive" onClick={() => confirmDeletePackage(pkg)}>
          <Trash2 className="me-1.5 h-3.5 w-3.5" />
          {t("packages.removePackage")}
        </Button>
      </div>

      <div className="grid flex-1 gap-x-8 gap-y-3 overflow-auto px-4 py-3 text-xs">
        <div className="grid grid-cols-[6.5rem_minmax(0,1fr)] items-center gap-x-3 gap-y-3">
          <Label htmlFor="pkg-name" className="text-xs">{t("packages.fields.name")}</Label>
          <Input id="pkg-name" className="h-8 text-xs" {...name} />

          <Label htmlFor="pkg-parent" className="text-xs">{t("packages.fields.downloadPath")}</Label>
          <div className="flex gap-2">
            <Input id="pkg-parent" className="h-8 text-xs" placeholder={defaultPath} {...parent} />
            <Button variant="outline" size="sm" className="h-8 shrink-0" onClick={browse} disabled={!isTauri()}>
              <FolderOpen className="me-1.5 h-3.5 w-3.5" />
              {t("packages.browse")}
            </Button>
          </div>

          <Label htmlFor="pkg-queue" className="text-xs">{t("packages.fields.defaultQueue")}</Label>
          <Select
            value={pkg.default_queue_id ?? DEFAULT_QUEUE}
            onValueChange={(v) => void saveNow({ default_queue_id: v === DEFAULT_QUEUE ? null : v })}
          >
            <SelectTrigger id="pkg-queue" className="h-8 text-xs">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value={DEFAULT_QUEUE} className="text-xs">{t("packages.defaultQueue")}</SelectItem>
              {queues.map((q) => (
                <SelectItem key={q.id} value={q.id} className="text-xs">{translateQueueName(q.name)}</SelectItem>
              ))}
            </SelectContent>
          </Select>
        </div>

        <div className="grid grid-cols-[6.5rem_minmax(0,1fr)] items-center gap-x-3 gap-y-3">
          <div className="col-span-2 flex items-center gap-2">
            <Checkbox
              id="pkg-subfolder"
              checked={pkg.create_subfolder}
              onCheckedChange={(c) => void saveNow({ create_subfolder: c === true })}
            />
            <Label htmlFor="pkg-subfolder" className="text-xs">{t("packages.fields.createSubfolder")}</Label>
          </div>

          <Label htmlFor="pkg-folder" className="text-xs">{t("packages.fields.folderName")}</Label>
          <Input id="pkg-folder" className="h-8 text-xs" disabled={!pkg.create_subfolder} {...folder} />

          <span className="text-muted-foreground">{t("packages.fields.effectiveFolder")}</span>
          <code className="truncate rounded bg-muted px-2 py-1 font-mono text-[11px]" title={resolvePackageFolder(pkg, defaultPath)}>
            {resolvePackageFolder(pkg, defaultPath)}
          </code>

          <p className="col-span-2 flex items-start gap-1.5 text-muted-foreground">
            <Info className="mt-0.5 h-3.5 w-3.5 shrink-0" />
            {t("packages.pathScopeNote")}
          </p>
        </div>
      </div>

      <div className="border-t px-4 py-2 text-xs" aria-live="polite">
        <SaveIndicator state={saveState} />
      </div>
    </div>
  );
}
