import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { SettingRow } from "./SettingRow";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { isTauri } from "@/lib/app-actions";
import type { AfterDownloadsAction } from "@/types";

const ALL: Exclude<AfterDownloadsAction, "none">[] = ["shutdown", "sleep", "hibernate"];

/** Settings ▸ General ▸ Sleep ▸ When all downloads finish (one row). */
export function AfterDownloadsSetting({
  value,
  onChange,
}: {
  value: AfterDownloadsAction;
  onChange: (value: AfterDownloadsAction) => void;
}) {
  const { t } = useTranslation();
  // Only the actions this system can carry out (no hibernate on macOS).
  const [supported, setSupported] = useState<string[]>(ALL);

  useEffect(() => {
    if (!isTauri()) return;
    invoke<string[]>("supported_power_actions")
      .then(setSupported)
      .catch((err) => console.error("Failed to list power actions:", err));
  }, []);

  return (
    <SettingRow label={t("afterDownloads.setting")} hint={t("afterDownloads.hint")} labelId="afterDownloadsActionLabel">
        <Select value={value} onValueChange={(v) => onChange(v as AfterDownloadsAction)}>
          <SelectTrigger id="afterDownloadsAction" className="w-52" aria-labelledby="afterDownloadsActionLabel">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="none">{t("afterDownloads.option.none")}</SelectItem>
            {ALL.filter((a) => supported.includes(a) || a === value).map((a) => (
              <SelectItem key={a} value={a}>
                {t(`afterDownloads.option.${a}`)}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
    </SettingRow>
  );
}
