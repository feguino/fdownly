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
    const percent = result.progress == null ? "" : " " + result.progress + "%";
    show("Installing " + result.pending + percent + "… Keep this menu open to continue.");
    await new Promise((resolve) => setTimeout(resolve, 2500));
  }
}
