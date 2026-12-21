import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { open as openFolder } from "@tauri-apps/plugin-dialog";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";
import { Film, Folder, Loader2, XCircle } from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select, SelectContent, SelectGroup, SelectItem, SelectLabel, SelectTrigger, SelectValue } from "@/components/ui/select";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { getDefaultBasePath } from "@/lib/download-path";
import { ingestPastedUrls } from "@/lib/url-intake";
import { formatBytes } from "@/lib/utils";
import {
  audioLabel,
  formatDuration,
  hasOwnVideo,
  invokeWithTools,
  isAudio,
  isAutomatic,
  isSubtitle,
  PLAYLIST_AUDIO,
  PLAYLIST_VIDEO,
  type Installing,
} from "@/lib/videos";
import { useDownloadStore } from "@/stores/downloads";
import { translateQueueName, useQueuesArray, useQueueStore } from "@/stores/queues";
import { useUIStore } from "@/stores/ui";
import type { VideoFormat, VideoPlaylist } from "@/types";

const DEFAULT_QUEUE_ID = "00000000-0000-0000-0000-000000000000";

interface Video {
  site: string;
  title: string;
  formats: VideoFormat[];
}

/**
 * The qualities and subtitles of a pasted video link, or the videos of a
 * playlist. Opened through useUIStore.openVideo (the New Download field and
 * the browser extension).
 */
export function VideoDialog() {
  const { t, i18n } = useTranslation();
  const request = useUIStore((s) => s.videoRequest);
  const closeVideo = useUIStore((s) => s.closeVideo);
  const queues = useQueuesArray();
  const selectedQueueId = useQueueStore((s) => s.selectedQueueId);
  const setFilter = useDownloadStore((s) => s.setFilter);

  const [whole, setWhole] = useState(false);
  const [video, setVideo] = useState<Video | null>(null);
  const [playlist, setPlaylist] = useState<VideoPlaylist | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [quality, setQuality] = useState("");
  // Positions in the playlist, or ids of subtitles.
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [destination, setDestination] = useState("");
  const [queueId, setQueueId] = useState(DEFAULT_QUEUE_ID);
  const [adding, setAdding] = useState(false);

  // The lookup or download being waited for; an older one is ignored.
  const current = useRef(0);
  const page = request?.page ?? "";
  const either = request?.playlist && hasOwnVideo(page);

  const installing = useCallback(
    ({ pending: tool, progress }: Installing) =>
      setStatus(progress === null ? t("videos.installing", { tool }) : t("videos.installingPercent", { tool, percent: progress })),
    [t]
  );

  const look = async (link: string, all: boolean) => {
    const mine = ++current.current;
    const active = () => current.current === mine;
    setWhole(all);
    setVideo(null);
    setPlaylist(null);
    setError(null);
    setSelected(new Set());
    setAdding(false);
    setStatus(t(all ? "videos.readingPlaylist" : "videos.reading"));
    try {
      const found = await invokeWithTools<{ video?: Video; playlist?: VideoPlaylist }>(
        "look_up_video",
        { page: link, playlist: all },
        installing,
        active
      );
      if (found?.playlist) {
        setPlaylist(found.playlist);
        setSelected(new Set(found.playlist.entries.map((_, i) => String(i))));
        setQuality("best");
      } else if (found?.video) {
        setVideo(found.video);
        setQuality(found.video.formats.find((f) => !isSubtitle(f))?.id ?? "");
      }
    } catch (e) {
      if (active()) setError(String(e));
    }
    if (active()) setStatus(null);
  };

  useEffect(() => {
    if (!request) {
      current.current++;
      return;
    }
    setQueueId(selectedQueueId ?? DEFAULT_QUEUE_ID);
    void getDefaultBasePath().then(setDestination);
    void look(request.page, request.playlist && (request.whole || !hasOwnVideo(request.page)));
    // Once per request, whatever changes meanwhile.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [request?.nonce]);

  const groups = useMemo(() => {
    const all = video?.formats ?? [];
    return {
      video: all.filter((f) => !isAudio(f) && !isSubtitle(f)),
      audio: all.filter(isAudio),
      subtitles: all.filter(isSubtitle),
    };
  }, [video]);

  const toggle = (id: string, on: boolean) =>
    setSelected((prev) => {
      const next = new Set(prev);
      if (on) next.add(id);
      else next.delete(id);
      return next;
    });

  const browse = async () => {
    try {
      const dir = await openFolder({ directory: true, multiple: false, defaultPath: destination || undefined });
      if (typeof dir === "string") setDestination(dir);
    } catch {
      toast.error(t("toasts.dirPickerFailed"));
    }
  };

  const ready = !!destination && !!quality && !adding && (playlist ? selected.size > 0 : !!video);

  const add = async (startLater: boolean) => {
    const mine = ++current.current;
    const active = () => current.current === mine;
    setAdding(true);
    const place = { destination, queue_id: queueId, start_later: startLater };
    try {
      const done = playlist
        ? await invokeWithTools(
            "add_playlist",
            { title: playlist.title, entries: playlist.entries.filter((_, i) => selected.has(String(i))), quality, ...place },
            installing,
            active
          )
        : await invokeWithTools("add_video", { page, picks: [quality, ...selected], ...place }, installing, active);
      if (!done) return;
      setFilter("all");
      toast.success(startLater ? t("toasts.downloadAddedToQueue") : t("toasts.downloadStarting"));
      closeVideo();
    } catch (e) {
      if (active()) toast.error(t("toasts.addDownloadFailed"), { description: String(e) });
    }
    if (active()) {
      setStatus(null);
      setAdding(false);
    }
  };

  /** Some posts have no video: take the link as any other. */
  const asFile = () => {
    useUIStore.getState().setPlainUrl(page);
    closeVideo();
    ingestPastedUrls([page]);
  };

  const label = (f: VideoFormat) =>
    f.label
      .replace(/· single file$/, `· ${t("videos.singleFile")}`)
      .replace(/(^|· )original$/i, (_, start: string) => start + t("videos.original"));
  const option = (f: VideoFormat, text: string) => (
    <SelectItem key={f.id} value={f.id}>
      {text} {f.size ? <bdi className="text-muted-foreground">{formatBytes(f.size, 1)}</bdi> : null}
    </SelectItem>
  );
  const wish = (q: string) => {
    if (q === "best") return t("videos.best");
    if (q === "m4a") return "M4A";
    return q.startsWith("mp3-") ? `MP3 ${q.slice(4)} kbps` : t("videos.upTo", { height: q });
  };
  const allSelected = playlist !== null && selected.size === playlist.entries.length;

  return (
    <Dialog open={request !== null} onOpenChange={(o) => !o && closeVideo()}>
      <DialogContent className="flex max-h-[88vh] flex-col gap-0 overflow-hidden p-0 sm:max-w-[600px]">
        <DialogHeader className="shrink-0 flex-row items-center gap-3 space-y-0 border-b px-6 py-4">
          <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-md bg-primary/10 text-primary">
            <Film className="h-4 w-4" />
          </div>
          <div className="min-w-0 pe-6 text-start">
            <DialogTitle className="text-base">{t(whole ? "videos.playlistTitle" : "videos.title")}</DialogTitle>
            <DialogDescription className="mt-0.5 truncate text-xs">
              <bdi>{video?.title ?? playlist?.title ?? page}</bdi>
            </DialogDescription>
          </div>
        </DialogHeader>

        <div className="min-h-0 flex-1 space-y-4 overflow-y-auto px-6 py-4">
          {either && (
            <ToggleGroup
              type="single"
              dir={i18n.dir()}
              size="sm"
              className="justify-start"
              value={whole ? "all" : "one"}
              disabled={adding}
              onValueChange={(v) => v && void look(page, v === "all")}
            >
              <ToggleGroupItem value="one">{t("videos.thisVideo")}</ToggleGroupItem>
              <ToggleGroupItem value="all">{t("videos.wholePlaylist")}</ToggleGroupItem>
            </ToggleGroup>
          )}

          {status && (
            <div className="flex items-center gap-2 text-sm text-muted-foreground" role="status">
              <Loader2 className="h-4 w-4 animate-spin" />
              {status}
            </div>
          )}

          {error && (
            <div className="space-y-3 rounded-md border border-destructive/40 bg-destructive/5 p-3 text-sm" role="alert">
              <div className="flex items-start gap-2">
                <XCircle className="mt-0.5 h-4 w-4 shrink-0 text-destructive" />
                <span className="min-w-0 break-words">{error}</span>
              </div>
              <div className="flex flex-wrap gap-2">
                <Button size="sm" variant="outline" onClick={() => void look(page, whole)}>{t("common.retry")}</Button>
                <Button size="sm" variant="ghost" onClick={asFile}>{t("videos.asFile")}</Button>
              </div>
            </div>
          )}

          {(video || playlist) && (
            <>
              <div className="space-y-1.5">
                <Label id="video-quality" className="text-xs font-medium text-muted-foreground">{t("videos.quality")}</Label>
                <Select dir={i18n.dir()} value={quality} onValueChange={setQuality} disabled={adding}>
                  <SelectTrigger aria-labelledby="video-quality">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {(playlist || groups.video.length > 0) && (
                      <SelectGroup>
                        <SelectLabel>{t("videos.video")}</SelectLabel>
                        {playlist
                          ? PLAYLIST_VIDEO.map((q) => <SelectItem key={q} value={q}>{wish(q)}</SelectItem>)
                          : groups.video.map((f) => option(f, label(f)))}
                      </SelectGroup>
                    )}
                    {(playlist || groups.audio.length > 0) && (
                      <SelectGroup>
                        <SelectLabel>{t("videos.audioOnly")}</SelectLabel>
                        {playlist
                          ? PLAYLIST_AUDIO.map((q) => <SelectItem key={q} value={q}>{wish(q)}</SelectItem>)
                          : groups.audio.map((f) => option(f, audioLabel(f)))}
                      </SelectGroup>
                    )}
                  </SelectContent>
                </Select>
                {playlist && <p className="text-xs text-muted-foreground">{t("videos.playlistHint")}</p>}
              </div>

              {playlist && (
                <div className="space-y-2">
                  <div className="flex items-center justify-between gap-2">
                    <Label className="text-xs font-medium text-muted-foreground">
                      {t("videos.selected", { selected: selected.size, total: playlist.entries.length })}
                    </Label>
                    <Button
                      variant="ghost"
                      size="sm"
                      className="h-7 text-xs"
                      onClick={() => setSelected(allSelected ? new Set() : new Set(playlist.entries.map((_, i) => String(i))))}
                    >
                      {allSelected ? t("torrent.selectNone") : t("torrent.selectAll")}
                    </Button>
                  </div>
                  <ul className="max-h-[34vh] divide-y overflow-y-auto rounded-md border">
                    {playlist.entries.map((e, i) => (
                      // The same video can be in a playlist twice.
                      <li key={`${i}-${e.page}`} className="flex items-center gap-3 px-3 py-1.5">
                        <Checkbox
                          id={`video-${i}`}
                          checked={selected.has(String(i))}
                          onCheckedChange={(v) => toggle(String(i), v === true)}
                        />
                        <label htmlFor={`video-${i}`} dir="auto" className="min-w-0 flex-1 truncate text-sm" title={e.title}>
                          {e.title}
                        </label>
                        {e.duration ? (
                          <span dir="ltr" className="shrink-0 text-xs tabular-nums text-muted-foreground">{formatDuration(e.duration)}</span>
                        ) : null}
                      </li>
                    ))}
                  </ul>
                </div>
              )}

              {groups.subtitles.length > 0 && (
                <fieldset>
                  <legend className="mb-1.5 text-xs font-medium text-muted-foreground">{t("videos.subtitles")}</legend>
                  <ul className="grid max-h-36 gap-x-4 gap-y-1.5 overflow-y-auto rounded-md border p-3 sm:grid-cols-2">
                    {groups.subtitles.map((f) => (
                      <li key={f.id} className="flex min-w-0 items-center gap-2">
                        <Checkbox id={f.id} checked={selected.has(f.id)} onCheckedChange={(v) => toggle(f.id, v === true)} />
                        <label htmlFor={f.id} className="min-w-0 truncate text-sm" title={f.label}>
                          <bdi>{f.label}</bdi>
                          {isAutomatic(f) && <span className="text-muted-foreground"> · {t("videos.automatic")}</span>}
                        </label>
                      </li>
                    ))}
                  </ul>
                </fieldset>
              )}

              <div className="space-y-1.5">
                <Label htmlFor="video-destination" className="flex items-center gap-2 text-xs font-medium text-muted-foreground">
                  <Folder className="h-3.5 w-3.5" />
                  {t("newDownload.saveTo")}
                </Label>
                <div className="flex gap-2">
                  <Input id="video-destination" value={destination} onChange={(e) => setDestination(e.target.value)} />
                  <Button variant="outline" onClick={() => void browse()}>{t("newDownload.browse")}</Button>
                </div>
              </div>

              <div className="space-y-1.5">
                <Label id="video-queue" className="text-xs font-medium text-muted-foreground">{t("newDownload.queue")}</Label>
                <Select dir={i18n.dir()} value={queueId} onValueChange={setQueueId}>
                  <SelectTrigger aria-labelledby="video-queue">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {queues.map((q) => (
                      <SelectItem key={q.id} value={q.id}>{translateQueueName(q.name)}</SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>
            </>
          )}
        </div>

        <DialogFooter className="shrink-0 flex-row items-center justify-end gap-2 border-t px-6 py-4">
          <Button variant="ghost" onClick={closeVideo}>{t("common.cancel")}</Button>
          <Button variant="outline" onClick={() => void add(true)} disabled={!ready}>{t("newDownload.downloadLater")}</Button>
          <Button onClick={() => void add(false)} disabled={!ready}>
            {adding && <Loader2 className="me-2 h-4 w-4 animate-spin" />}
            {t("newDownload.startDownload")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
