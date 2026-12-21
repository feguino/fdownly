import { invoke } from "@tauri-apps/api/core";
import type { VideoFormat } from "@/types";

export interface Installing {
  pending: string;
  progress: number | null;
}

/** The core labels audio choices like this (social.rs), in every language. */
const AUDIO_PREFIX = "Audio only · ";

export const isAudio = (f: VideoFormat) => f.label.startsWith(AUDIO_PREFIX);
export const isSubtitle = (f: VideoFormat) => f.id.startsWith("sub-");
export const isAutomatic = (f: VideoFormat) => f.id.startsWith("sub-auto-");
export const audioLabel = (f: VideoFormat) => f.label.slice(AUDIO_PREFIX.length);

/** What to ask of every video in a playlist (`SocialVideo::pick` in the core). */
export const PLAYLIST_VIDEO = ["best", "2160", "1440", "1080", "720", "480", "360"];
export const PLAYLIST_AUDIO = ["m4a", "mp3-320", "mp3-192", "mp3-128"];

/** A link to one video opened from a playlist, where either can be meant. */
export function hasOwnVideo(link: string): boolean {
  try {
    const url = new URL(link);
    return url.searchParams.has("v") || url.hostname.endsWith("youtu.be");
  } catch {
    return false;
  }
}

export function formatDuration(seconds: number): string {
  const two = (n: number) => String(n).padStart(2, "0");
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  return h ? `${h}:${two(m)}:${two(seconds % 60)}` : `${m}:${two(seconds % 60)}`;
}

/**
 * Call a command that may have to install a tool first. It then answers
 * "pending" before doing anything, so asking again never adds a download twice.
 * Resolves to undefined once `active` says nobody is waiting.
 */
export async function invokeWithTools<T extends object>(
  command: string,
  args: Record<string, unknown>,
  onInstalling: (tool: Installing) => void,
  active: () => boolean
): Promise<T | undefined> {
  const answer = await invoke<T | Installing>(command, args);
  if (!active()) return undefined;
  if (!("pending" in answer)) return answer;
  onInstalling(answer);
  await new Promise((resolve) => setTimeout(resolve, 2000));
  return active() ? invokeWithTools(command, args, onInstalling, active) : undefined;
}
