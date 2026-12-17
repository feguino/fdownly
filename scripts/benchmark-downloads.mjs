// Run with Node 24 and playwright-core available (NODE_PATH may point to a temporary install).
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { createServer } from "../apps/desktop/node_modules/vite/dist/node/index.js";

const { chromium } = createRequire(import.meta.url)("playwright-core");
const root = fileURLToPath(new URL("../apps/desktop/", import.meta.url));
process.chdir(root);
const server = await createServer({ root, server: { host: "127.0.0.1", port: 1421, strictPort: true } });
let browser;
try {
  await server.listen();
  browser = await chromium.launch({ channel: "chrome" });
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  // Keep update checks and other external requests out of the measurement.
  const errors = [];
  await page.route("**/*", route => {
    const url = new URL(route.request().url());
    if (url.origin === "http://127.0.0.1:1421") return route.continue();
    if (url.hostname === "api.github.com") return route.fulfill({ json: { tag_name: "v1.13.0", assets: [] } });
    return route.fulfill({ status: 204 });
  });
  page.on("pageerror", err => errors.push(err));
  page.on("console", msg => { if (msg.type() === "error") console.error(msg.location().url, msg.text()); });
  await page.goto("http://127.0.0.1:1421/");
  await page.getByText("All Downloads", { exact: true }).first().waitFor();
  await page.evaluate(async () => {
    const { useDownloadStore } = await import("/src/stores/downloads.ts");
    const { useViewPreferences } = await import("/src/stores/view-preferences.ts");
    const { useQueueStore } = await import("/src/stores/queues.ts");
    const queue_id = [...useQueueStore.getState().queues.keys()][0];
    const view = useViewPreferences.getState();
    view.setViewMode("detailed");
    view.setGroupByPackage(false);
    view.setInspectorTab("download");
    const store = useDownloadStore.getState();
    store.setDownloads(Array.from({ length: 10000 }, (_, i) => ({
      id: "perf-" + i, filename: "File-" + i + ".bin", destination: "/downloads",
      url: "https://example.com/" + i, queue_id, segments: [], size: 10000000,
      downloaded: 1000, status: i < 8 ? "downloading" : "queued",
      created_at: new Date(Date.now() - i * 1000).toISOString(), speed: 0, eta: null,
    })));
    store.setSelected(["perf-0"]);
    store.setFocusedId("perf-0");
  });
  const grid = page.locator('[role="grid"][aria-rowcount="10001"]');
  await grid.waitFor();
  for (const open of [false, true]) {
    await page.evaluate(async open => {
      const { useViewPreferences } = await import("/src/stores/view-preferences.ts");
      useViewPreferences.getState().setInspectorOpen(open);
    }, open);
    await grid.evaluate(el => { el.scrollTop = 0; });
    await page.waitForTimeout(1000);
    if (await page.locator("vite-error-overlay").count()) throw Error("Vite error");
    const path = join(tmpdir(), "fdownly-benchmark-" + (open ? "open" : "closed") + ".png");
    await page.screenshot({ path });
    const result = await grid.evaluate(async el => {
      const { useDownloadStore } = await import("/src/stores/downloads.ts");
      const times = [], tasks = [];
      const observer = new PerformanceObserver(list => tasks.push(...list.getEntries()));
      observer.observe({ type: "longtask" });
      const start = performance.now();
      for (let i = 1; i <= 40; i++) {
        const before = performance.now();
        el.scrollTop = i * 3000;
        for (let j = 0; j < 8; j++)
          useDownloadStore.getState().updateProgress("perf-" + j, i * 10000, 10000000, 50000, 180);
        await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
        times.push(performance.now() - before);
      }
      const elapsed = performance.now() - start;
      await new Promise(resolve => setTimeout(resolve, 100));
      observer.disconnect();
      if (el.scrollTop < 120000) throw Error("Grid did not scroll");
      return { elapsedMs: Math.round(elapsed), p95TwoFramesMs: Math.round(times.sort((a,b) => a-b)[37]),
        longTasks: tasks.length, blockedMs: Math.round(tasks.reduce((n,t) => n + t.duration - 50, 0)) };
    });
    console.log({ open, path, ...result });
    if (errors.length) throw errors[0];
  }
} finally {
  await browser?.close();
  await server.close();
}
