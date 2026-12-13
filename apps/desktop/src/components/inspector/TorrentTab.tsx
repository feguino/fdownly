import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import { Copy, Square } from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import { Progress } from "@/components/ui/progress";
import { formatBytes, formatSpeed } from "@/lib/utils";
import { isTauri } from "@/lib/app-actions";
import { isSeeding, stopSeeding } from "@/lib/download-actions";
import { useSettingsStore } from "@/stores/settings";
import { torrentRatio, type Download } from "@/types";

interface TorrentPeer {
  address: string;
  client: string | null;
  downloaded: number;
  uploaded: number;
  connection: string | null;
}

interface TorrentDetails {
  trackers: string[];
  peers: TorrentPeer[];
  running: boolean;
}

const POLL_MS = 3000;

async function copy(text: string, done: string) {
  try {
    await navigator.clipboard.writeText(text);
    toast.success(done);
  } catch {
    toast.error(text);
  }
}

/** Inspector ▸ Torrent: sharing, files, peers and trackers of one torrent. */
export function TorrentTab({ download: d }: { download: Download }) {
  const { t } = useTranslation();
  const target = useSettingsStore((s) => s.settings.torrent?.seed_ratio ?? 1);
  const [details, setDetails] = useState<TorrentDetails | null>(null);
  const torrent = d.torrent!;
  const active = d.status === "downloading" || isSeeding(d);

  // Peers change constantly; refresh while the torrent runs.
  useEffect(() => {
    if (!isTauri()) return;
    let stop = false;
    const load = () =>
      invoke<TorrentDetails>("torrent_details", { id: d.id })
        .then((r) => !stop && setDetails(r))
        .catch((err) => console.error("torrent_details failed:", err));
    void load();
    const timer = active ? window.setInterval(load, POLL_MS) : undefined;
    return () => {
      stop = true;
      if (timer) window.clearInterval(timer);
    };
  }, [d.id, active]);

  const ratio = torrentRatio(torrent);
  const selected = torrent.files.filter((f) => f.selected);
  const skipped = torrent.files.length - selected.length;

  return (
    <div className="flex h-full flex-col">
      <div className="flex items-center gap-3 border-b px-4 py-3">
        <div className="min-w-0 flex-1">
          <h2 className="truncate text-sm font-semibold" title={torrent.name}>{torrent.name}</h2>
          <p className="truncate font-mono text-[11px] text-muted-foreground" title={torrent.info_hash}>
            {torrent.info_hash}
          </p>
        </div>
        {isSeeding(d) && (
          <Button variant="outline" size="sm" className="h-8" onClick={() => void stopSeeding(d)}>
            <Square className="me-1.5 h-3.5 w-3.5" />
            {t("torrent.stopSeeding")}
          </Button>
        )}
        <Button variant="outline" size="sm" className="h-8" onClick={() => void copy(d.url, t("torrent.magnetCopied"))}>
          <Copy className="me-1.5 h-3.5 w-3.5" />
          {t("torrent.copyMagnet")}
        </Button>
      </div>

      <div className="grid flex-1 content-start gap-x-8 gap-y-4 overflow-auto px-4 py-3 text-xs lg:grid-cols-2">
        <section className="space-y-3">
          <dl className="grid grid-cols-[8rem_1fr] items-center gap-x-3 gap-y-2">
            <dt className="text-muted-foreground">{t("torrent.inspector.sharing")}</dt>
            <dd>
              {isSeeding(d)
                ? t("torrent.inspector.seeding", { target: target.toFixed(2) })
                : d.status === "completed"
                  ? t("torrent.inspector.stopped")
                  : t(`status.${d.status}`)}
            </dd>
            <dt className="text-muted-foreground">{t("torrent.inspector.ratio")}</dt>
            <dd className="tabular-nums">
              {ratio.toFixed(2)} <span className="text-muted-foreground">/ {target.toFixed(2)}</span>
            </dd>
            <dt className="text-muted-foreground">{t("torrent.inspector.uploaded")}</dt>
            <dd className="tabular-nums">{formatBytes(torrent.uploaded)}</dd>
            <dt className="text-muted-foreground">{t("torrent.inspector.uploadSpeed")}</dt>
            <dd className="tabular-nums">{active ? formatSpeed(torrent.upload_speed) : "—"}</dd>
            <dt className="text-muted-foreground">{t("torrent.inspector.peers")}</dt>
            <dd className="tabular-nums">{active ? torrent.peers : "—"}</dd>
          </dl>

          <div>
            <h3 className="mb-1.5 font-medium">
              {t("torrent.files", { count: torrent.files.length })}
              {skipped > 0 && <span className="ms-1 font-normal text-muted-foreground">· {t("torrent.inspector.skipped", { count: skipped })}</span>}
            </h3>
            <ul className="divide-y rounded-md border">
              {torrent.files.map((f) => {
                const pct = f.size > 0 ? Math.min(100, (f.downloaded / f.size) * 100) : 100;
                return (
                  <li key={f.index} className={f.selected ? "px-2 py-1.5" : "px-2 py-1.5 opacity-50"}>
                    <div className="flex items-center gap-2">
                      <span className="min-w-0 flex-1 truncate" title={f.path}>{f.path}</span>
                      <span className="shrink-0 tabular-nums text-muted-foreground">
                        {f.selected ? `${Math.floor(pct)}% · ${formatBytes(f.size)}` : t("torrent.inspector.notDownloaded")}
                      </span>
                    </div>
                    {f.selected && <Progress value={pct} className="mt-1 h-1" />}
                  </li>
                );
              })}
            </ul>
          </div>
        </section>

        <section className="space-y-3">
          <div>
            <h3 className="mb-1.5 font-medium">{t("torrent.inspector.connectedPeers")}</h3>
            {!details?.running ? (
              <p className="text-muted-foreground">{t("torrent.inspector.notRunning")}</p>
            ) : details.peers.length === 0 ? (
              <p className="text-muted-foreground">{t("torrent.inspector.noPeers")}</p>
            ) : (
              <table className="w-full table-fixed">
                <thead className="text-muted-foreground">
                  <tr>
                    <th className="w-[40%] py-1 text-start font-normal">{t("torrent.inspector.address")}</th>
                    <th className="py-1 text-start font-normal">{t("torrent.inspector.client")}</th>
                    <th className="w-[18%] py-1 text-end font-normal">↓</th>
                    <th className="w-[18%] py-1 text-end font-normal">↑</th>
                  </tr>
                </thead>
                <tbody>
                  {details.peers.slice(0, 50).map((p) => (
                    <tr key={p.address} className="border-t">
                      <td className="truncate py-1 font-mono text-[11px]" title={p.address}>{p.address}</td>
                      <td className="truncate py-1" title={p.client ?? undefined}>
                        {p.client ?? "—"}
                        {p.connection && <span className="ms-1 text-muted-foreground">({p.connection})</span>}
                      </td>
                      <td className="py-1 text-end tabular-nums">{formatBytes(p.downloaded)}</td>
                      <td className="py-1 text-end tabular-nums">{formatBytes(p.uploaded)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>

          <div>
            <h3 className="mb-1.5 font-medium">{t("torrent.inspector.trackers")}</h3>
            {details && details.trackers.length > 0 ? (
              <ul className="space-y-1">
                {details.trackers.map((tr) => (
                  <li key={tr} className="truncate font-mono text-[11px]" title={tr}>{tr}</li>
                ))}
              </ul>
            ) : (
              <p className="text-muted-foreground">{t("torrent.inspector.noTrackers")}</p>
            )}
          </div>
        </section>
      </div>
    </div>
  );
}
