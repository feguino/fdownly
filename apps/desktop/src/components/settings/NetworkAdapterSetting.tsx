import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { Globe } from "@/components/ui/icons";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { SettingRow } from "@/components/settings/SettingRow";
import { isTauri } from "@/lib/app-actions";
import type { NetworkAdapter } from "@/types";

const ANY = "any";
// So that no adapter's name can be taken for "any".
const NAMED = "adapter:";

/** Settings ▸ Proxy: keep every download on one adapter, such as a VPN's. */
export function NetworkAdapterSetting({ value, onChange }: { value: string | null; onChange: (name: string | null) => void }) {
  const { t, i18n } = useTranslation();
  const [adapters, setAdapters] = useState<NetworkAdapter[]>([]);
  const refresh = () => {
    if (isTauri()) invoke<NetworkAdapter[]>("network_adapters").then(setAdapters).catch(console.error);
  };
  useEffect(refresh, []);
  const gone = value !== null && !adapters.some((a) => a.name === value);

  return (
    <div className="space-y-4">
      <h3 className="flex items-center gap-2 text-sm font-medium">
        <Globe className="h-4 w-4" />
        {t("networkAdapter.title")}
      </h3>
      <SettingRow label={t("networkAdapter.label")} labelId="network-adapter-label" hint={t("networkAdapter.hint")}>
        <Select
          dir={i18n.dir()}
          value={value === null ? ANY : NAMED + value}
          onValueChange={(v) => onChange(v === ANY ? null : v.slice(NAMED.length))}
          onOpenChange={(open) => open && refresh()}
        >
          <SelectTrigger className="w-60" aria-labelledby="network-adapter-label">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={ANY}>{t("networkAdapter.any")}</SelectItem>
            {gone && <SelectItem value={NAMED + value}>{t("networkAdapter.gone", { name: value })}</SelectItem>}
            {adapters.map((a) => (
              <SelectItem key={a.name} value={NAMED + a.name}>
                {a.name} <span dir="ltr" className="text-muted-foreground">{a.address}</span>
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </SettingRow>
      {value !== null && <p className="text-xs text-muted-foreground">{t("networkAdapter.limits")}</p>}
    </div>
  );
}
