import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { toast } from "sonner";
import { useTranslation } from "react-i18next";
import { ExternalLink, Loader2, XCircle } from "@/components/ui/icons";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { statusText } from "@/lib/download-view";
import { followVideo, type Playable } from "@/lib/playback";
import { useDownloadStore } from "@/stores/downloads";
import { useUIStore } from "@/stores/ui";

/** Plays a download while it is still downloading. Opened through useUIStore.setPlaying. */
export function PlayerDialog() {
  const id = useUIStore((s) => s.playing);
  const close = () => useUIStore.getState().setPlaying(null);
  return (
    <Dialog open={id !== null} onOpenChange={(o) => !o && close()}>
      <DialogContent
        className="flex max-h-[92vh] flex-col gap-0 overflow-hidden p-0 sm:max-w-[920px]"
        // Escape leaves the full screen first.
        onEscapeKeyDown={(e) => document.fullscreenElement && e.preventDefault()}
        onPointerDownOutside={(e) => e.preventDefault()}
      >
        {id && <Player key={id} id={id} />}
      </DialogContent>
    </Dialog>
  );
}

function Player({ id }: { id: string }) {
  const { t } = useTranslation();
  const download = useDownloadStore((s) => s.downloads.get(id));
  const finished = download?.status === "completed";
  const [opened, setOpened] = useState<Playable | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const video = useRef<HTMLVideoElement>(null);
  const audio = useRef<HTMLAudioElement>(null);
  // Where to go on when the finished file takes over.
  const resume = useRef<{ time: number; paused: boolean } | null>(null);
  const parts = opened !== null && (opened.stream || opened.sound_url !== null);

  useEffect(() => {
    let active = true;
    setError(null);
    invoke<Playable>("play_download", { id })
      .then((p) => active && setOpened(p))
      .catch((e) => active && setError(String(e)));
    return () => {
      active = false;
    };
  }, [id]);

  // The parts it was playing from are gone once they are joined into the file.
  useEffect(() => {
    if (!finished || !parts) return;
    let active = true;
    const v = video.current;
    invoke<Playable>("play_download", { id })
      .then((p) => {
        if (!active) return;
        if (v) resume.current = { time: v.currentTime, paused: v.paused };
        setError(null);
        setOpened(p);
      })
      .catch((e) => active && setError(String(e)));
    return () => {
      active = false;
    };
  }, [finished, parts, id]);

  useEffect(() => {
    const v = video.current;
    const a = audio.current;
    if (!v || !a || !opened) return;
    setLoading(true);
    let stop = () => {};
    let active = true;
    if (opened.stream) {
      void import("hls.js").then(({ default: Hls }) => {
        if (!active) return;
        if (!Hls.isSupported()) {
          v.src = opened.url;
          return;
        }
        // The page's rules leave no room for a worker made on the fly.
        const hls = new Hls({ enableWorker: false });
        hls.on(Hls.Events.ERROR, (_, data) => {
          if (data.fatal) setError(t("player.failed"));
        });
        hls.loadSource(opened.url);
        hls.attachMedia(v);
        stop = () => hls.destroy();
      });
    } else {
      v.src = opened.url;
      if (opened.sound_url) {
        a.src = opened.sound_url;
        stop = followVideo(v, a);
      }
    }
    return () => {
      active = false;
      stop();
      // Or it goes on reading what it was given.
      [v, a].forEach((m) => {
        m.removeAttribute("src");
        m.load();
      });
    };
  }, [opened, t]);

  const ready = () => {
    const v = video.current;
    const from = resume.current;
    resume.current = null;
    if (from && v) v.currentTime = from.time;
    // Not `autoPlay`: that one waits until there is enough for the whole file.
    if (!from?.paused) void v?.play().catch(() => undefined);
  };

  const elsewhere = () => {
    if (!opened) return;
    video.current?.pause();
    invoke("play_elsewhere", { url: opened.url, sound: opened.sound_url }).catch((e) => {
      console.error("Failed to open another player:", e);
      toast.error(t("player.elsewhereFailed"));
    });
  };

  return (
    <>
      <DialogHeader className="shrink-0 space-y-0.5 border-b px-6 py-3 pe-12 text-start">
        <DialogTitle className="truncate text-base">
          <bdi>{opened?.name ?? download?.filename}</bdi>
        </DialogTitle>
        <DialogDescription className="text-xs">{download && statusText(download, t, 1)}</DialogDescription>
      </DialogHeader>
      <div className="relative min-h-0 flex-1 bg-black">
        <video
          ref={video}
          controls
          playsInline
          className="mx-auto block aspect-video max-h-[70vh] w-full"
          onLoadedMetadata={ready}
          onWaiting={() => setLoading(true)}
          onCanPlay={() => setLoading(false)}
          onPlaying={() => setLoading(false)}
          onError={() => opened && !opened.stream && setError(t("player.unknownFormat"))}
        />
        <audio ref={audio} hidden />
        {error ? (
          <div className="absolute inset-0 flex items-center justify-center bg-black/80 p-6 text-sm text-white" role="alert">
            <XCircle className="me-2 h-4 w-4 shrink-0" />
            <span className="min-w-0 break-words">{error}</span>
          </div>
        ) : (
          loading && (
            <div className="pointer-events-none absolute inset-0 flex items-center justify-center text-white" role="status">
              <Loader2 className="h-8 w-8 animate-spin" aria-label={t("player.loading")} />
            </div>
          )
        )}
      </div>
      <DialogFooter className="shrink-0 flex-row items-center justify-between gap-3 border-t px-6 py-3 sm:justify-between">
        <p className="text-xs text-muted-foreground">{!finished && t("player.hint")}</p>
        <Button size="sm" variant="outline" className="shrink-0" disabled={!opened} onClick={elsewhere}>
          <ExternalLink className="me-1.5 h-3.5 w-3.5" />
          {t("player.elsewhere")}
        </Button>
      </DialogFooter>
    </>
  );
}
