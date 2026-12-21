import { t } from "./page-text";

type Pending = { pending: "yt-dlp" | "ffmpeg"; progress: number | null };

// Only retry a request the desktop explicitly deferred before creating a download.
// Network errors and final responses must never replay a download.
export async function awaitMediaTools<T extends { success: boolean }>(
  request: () => Promise<T | Pending>,
  show: (message: string) => void,
  active: () => boolean,
): Promise<T | undefined> {
  while (active()) {
    const result = await request();
    if (!active()) return;
    if (!("pending" in result)) return result;
    show(
      result.progress == null
        ? t("menu.installing", { tool: result.pending })
        : t("menu.installingPercent", { tool: result.pending, percent: result.progress }),
    );
    await new Promise((resolve) => setTimeout(resolve, 2500));
  }
}
