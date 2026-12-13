import { ArrowUp } from "@/components/ui/icons";
import { useTranslation } from "react-i18next";
import { cn, formatSpeed } from "@/lib/utils";
import { useSettingsStore } from "@/stores/settings";
import { torrentRatio, type Download } from "@/types";

/** "Seeding · 0.42 · 1.2 MB/s" for a finished torrent still uploading;
 *  `compact` leaves the speed out (narrow table cells). */
export function TorrentBadge({ download, className, compact }: { download: Download; className?: string; compact?: boolean }) {
  const { t } = useTranslation();
  const target = useSettingsStore((s) => s.settings.torrent?.seed_ratio ?? 1);
  const torrent = download.torrent;
  if (!torrent || !torrent.seeding) return null;
  const ratio = torrentRatio(torrent).toFixed(2);
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] font-medium bg-primary/10 text-primary",
        className
      )}
      title={t("torrent.seedingTitle", { ratio, target: target.toFixed(2), peers: torrent.peers })}
    >
      <ArrowUp className="h-3 w-3 shrink-0" aria-hidden />
      <span className="truncate">
        {t("torrent.seedingBadge", { ratio })}
        {!compact && torrent.upload_speed > 0 && ` · ${formatSpeed(torrent.upload_speed)}`}
      </span>
    </span>
  );
}
