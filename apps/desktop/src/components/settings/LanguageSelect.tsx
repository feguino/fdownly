import { useTranslation } from "react-i18next";
import { LOCALES, getLocale } from "@/i18n/config";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";

export function LanguageSelect({ value, onChange }: { value: string; onChange: (code: string) => void }) {
  const { t } = useTranslation();
  return (
    <Select value={getLocale(value).code} onValueChange={onChange}>
      <SelectTrigger className="w-52" aria-label={t("settings.language")}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {LOCALES.map(({ code, flag, nativeName }) => (
          <SelectItem key={code} value={code} textValue={nativeName}>
            <span className="inline-flex items-center gap-2 align-middle">
              <img src={`/flags/${flag}.svg`} alt="" className="h-3.5 w-5 shrink-0 rounded-sm ring-1 ring-border" />
              <bdi lang={code}>{nativeName}</bdi>
            </span>
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}
