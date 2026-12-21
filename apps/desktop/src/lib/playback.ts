import type { Download } from "@/types";

/** Kept in step with `is_media` in the core (playback.rs). */
const MEDIA =
  /\.(mp4|m4v|mov|webm|mkv|avi|wmv|flv|mpe?g|ts|m2ts|ogv|3gp|mp3|m4a|aac|ogg|opus|flac|wav)$/i;

/** Something to watch or hear in a download that is not finished. */
export function canPlay(d: Download): boolean {
  if (["completed", "cancelled", "deleted"].includes(d.status)) return false;
  // A recording is played from what is there; of other streams all is known at the start.
  if (d.downloaded === 0 && (d.live || !/\.m3u8($|\?)/i.test(d.url))) return false;
  if (d.torrent) return d.torrent.files.some((f) => f.selected && MEDIA.test(f.path));
  // A DASH stream has its picture and sound joined at the end.
  return MEDIA.test(d.filename) && !/\.mpd($|\?)/i.test(d.url);
}

/** How the app's player reaches a download (`play_download`). */
export interface Playable {
  url: string;
  /** The sound, when it is a file of its own. */
  sound_url: string | null;
  name: string;
  /** `url` is a playlist (HLS). */
  stream: boolean;
}

/** Keep the sound of `video` together with it; returns how to stop. */
export function followVideo(video: HTMLVideoElement, audio: HTMLAudioElement): () => void {
  const follow = () => {
    audio.volume = video.volume;
    audio.muted = video.muted;
    audio.playbackRate = video.playbackRate;
    // A jump is heard, so small differences are left alone.
    if (Math.abs(audio.currentTime - video.currentTime) > 0.25) audio.currentTime = video.currentTime;
    const running = !video.paused && !video.ended && !video.seeking && video.readyState > 2;
    if (running && audio.paused) void audio.play().catch(() => undefined);
    if (!running && !audio.paused) audio.pause();
  };
  // The picture waits for the sound as well.
  let held = false;
  const wait = () => {
    if (video.paused || audio.ended) return;
    held = true;
    video.pause();
  };
  const go = () => {
    if (held) void video.play().catch(() => undefined);
    held = false;
  };
  const events = ["play", "playing", "pause", "waiting", "seeking", "seeked", "ratechange", "volumechange", "timeupdate", "ended"];
  events.forEach((e) => video.addEventListener(e, follow));
  audio.addEventListener("waiting", wait);
  audio.addEventListener("canplay", go);
  return () => {
    events.forEach((e) => video.removeEventListener(e, follow));
    audio.removeEventListener("waiting", wait);
    audio.removeEventListener("canplay", go);
    audio.pause();
  };
}
