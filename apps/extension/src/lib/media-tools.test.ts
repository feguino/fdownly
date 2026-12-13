import { afterEach, expect, it, vi } from "vitest";
import { awaitMediaTools } from "./media-tools";

afterEach(() => { vi.useRealTimers(); });

it("only retries explicitly deferred requests", async () => {
  vi.useFakeTimers();
  const request = vi.fn().mockResolvedValueOnce({pending: "ffmpeg", progress: 58})
    .mockResolvedValueOnce({success: true});
  const show = vi.fn();
  const result = awaitMediaTools(request, show, () => true);
  await vi.advanceTimersByTimeAsync(2500);
  expect(show).toHaveBeenCalledWith(expect.stringContaining("58%"));
  expect(await result).toEqual({success: true});
  expect(request).toHaveBeenCalledTimes(2);
});

it("stops waiting when the video menu closes", async () => {
  vi.useFakeTimers();
  let active = true;
  const request = vi.fn().mockResolvedValue({pending: "yt-dlp", progress: null});
  const result = awaitMediaTools(request, () => { active = false; }, () => active);
  await vi.advanceTimersByTimeAsync(2500);
  expect(await result).toBeUndefined();
  expect(request).toHaveBeenCalledOnce();
});

it("never retries a network error", async () => {
  const request = vi.fn().mockRejectedValue(new Error("offline"));
  await expect(awaitMediaTools(request, vi.fn(), () => true)).rejects.toThrow("offline");
  expect(request).toHaveBeenCalledOnce();
});
