import { useTranslation } from "react-i18next";
import { useId } from "react";
import { toast } from "sonner";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { AlertTriangle, FolderOpen } from "@/components/ui/icons";
import { Switch } from "@/components/ui/switch";
import { Button } from "@/components/ui/button";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { useExtractionStore, extractionError } from "@/stores/extraction";
import type { ConflictPolicy, ExtractDestinationMode, ExtractionPolicy } from "@/types";

const MODES: ExtractDestinationMode[] = ["subfolder", "alongside", "package_folder", "custom"];
const CONFLICTS: ConflictPolicy[] = ["rename", "skip", "overwrite", "ask"];

const isTauri = () =>
  typeof window !== "undefined" &&
  (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

/**
 * Global extraction policy (design.md §11.3). Each change is saved at once;
 * on failure the previous value stays and an error is shown.
 */
type ExtractionPolicyFormProps = {
  compact?: boolean;
  draft?: { policy: ExtractionPolicy; onChange: (policy: ExtractionPolicy) => void };
};

export function ExtractionPolicyForm({ compact = false, draft }: ExtractionPolicyFormProps) {
  const { t } = useTranslation();
  const autoExtractId = useId();
  const savedPolicy = useExtractionStore((s) => s.policy);
  const policy = draft?.policy ?? savedPolicy;

  const save = async (patch: Partial<ExtractionPolicy>) => {
    const nextPolicy = { ...policy, ...patch };
    if (draft) {
      draft.onChange(nextPolicy);
      return;
    }
    try {
      await useExtractionStore.getState().setPolicy(nextPolicy);
    } catch (err) {
      toast.error(extractionError(err));
    }
  };

  const chooseCustom = async () => {
    if (!isTauri()) {
      toast.info(t("toasts.openFolderDesktopOnly"));
      return;
    }
    const selected = await openDialog({ directory: true, multiple: false, title: t("extraction.policy.customFolder") });
    if (typeof selected === "string") void save({ destination_mode: "custom", custom_destination: selected });
  };

  const changeMode = (mode: ExtractDestinationMode) => {
    if (mode === "custom" && !policy.custom_destination) void chooseCustom();
    else void save({ destination_mode: mode });
  };

  const labelClass = "text-muted-foreground";
  return (
    <dl className={compact ? "grid grid-cols-[8rem_1fr] items-center gap-x-3 gap-y-2" : "grid grid-cols-[10rem_1fr] items-center gap-x-4 gap-y-3"}>
      <dt className={labelClass}>
        <label htmlFor={autoExtractId}>{t("extraction.policy.autoExtract")}</label>
      </dt>
      <dd className="flex items-center gap-2">
        <Switch id={autoExtractId} checked={policy.auto_extract} onCheckedChange={(v) => void save({ auto_extract: v })} />
        <span className="text-muted-foreground">{t("extraction.policy.autoExtractHint")}</span>
      </dd>

      <dt className={labelClass}>{t("extraction.policy.destination")}</dt>
      <dd className="flex min-w-0 items-center gap-2">
        <Select value={policy.destination_mode} onValueChange={(v) => changeMode(v as ExtractDestinationMode)}>
          <SelectTrigger className="h-7 w-60 text-xs" aria-label={t("extraction.policy.destination")}>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {MODES.map((m) => (
              <SelectItem key={m} value={m} className="text-xs">
                {t(`extraction.policy.modes.${m}`)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        {policy.destination_mode === "custom" && (
          <>
            <span className="min-w-0 truncate text-muted-foreground" title={policy.custom_destination ?? ""}>
              {policy.custom_destination}
            </span>
            <Button size="sm" variant="outline" className="h-7 shrink-0" onClick={() => void chooseCustom()}>
              <FolderOpen className="me-1.5 h-3.5 w-3.5" />
              {t("common.browse")}
            </Button>
          </>
        )}
      </dd>

      <dt className={labelClass}>{t("extraction.policy.conflicts")}</dt>
      <dd className="flex items-center gap-2">
        <Select value={policy.conflict_policy} onValueChange={(v) => void save({ conflict_policy: v as ConflictPolicy })}>
          <SelectTrigger className="h-7 w-60 text-xs" aria-label={t("extraction.policy.conflicts")}>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {CONFLICTS.map((c) => (
              <SelectItem key={c} value={c} className="text-xs">
                {t(`extraction.policy.conflictModes.${c}`)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        {policy.conflict_policy === "overwrite" && (
          <span className="inline-flex items-center gap-1 text-warning">
            <AlertTriangle className="h-3.5 w-3.5" aria-hidden />
            {t("extraction.policy.overwriteWarning")}
          </span>
        )}
      </dd>

      <dt className={labelClass}>{t("extraction.policy.cleanup")}</dt>
      <dd className="text-muted-foreground">{t("extraction.policy.cleanupKeep")}</dd>
    </dl>
  );
}
