// Takes the desktop app screenshots the website shows (public/screenshots/),
// and the two the README shows (docs/images/).
//
// The app's interface runs in a headless Chrome or Edge with sample
// downloads, in light and dark, at 1280 × 800 and twice the pixel density.
//
// 1. Start the app's interface:  pnpm --filter @fdownly/desktop dev   (port 1420)
// 2. Then, in apps/next:          pnpm screenshots
//
// Set BROWSER_PATH to use a browser this script does not find by itself, and
// APP_URL if the interface runs somewhere other than http://localhost:1420.
import { spawn } from "node:child_process";
import { existsSync, mkdirSync, rmSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const APP_URL = process.env.APP_URL ?? "http://localhost:1420";
const OUT_DIR = fileURLToPath(new URL("../public/screenshots/", import.meta.url));
const README_DIR = fileURLToPath(new URL("../../../docs/images/", import.meta.url));
/* The README shows these two, as PNG. */
const README_SHOTS = { "app-list-light": "list-light.png", "app-detailed-dark": "detailed-dark.png" };
const DEBUG_PORT = 9333;

/* What each screenshot shows. `name` gets -light / -dark added. */
const SHOTS = [
  { name: "app-detailed", view: "detailed", inspector: true, tab: "download", select: ["demo-1"] },
  { name: "app-list", view: "list", inspector: false, select: [] },
];

/* Sample downloads, put straight into the app's stores. */
const SEED = `(async () => {
  const { useDownloadStore } = await import("/src/stores/downloads.ts");
  const { useQueueStore } = await import("/src/stores/queues.ts");
  const queueId = [...useQueueStore.getState().queues.keys()][0];
  const category = (n) => "00000000-0000-0000-0000-00000000000" + n;
  const MB = 1024 * 1024, GB = 1024 * MB;
  const make = (i, filename, size, done, status, cat, speed, eta, minutesAgo) => {
    const downloaded = Math.round(size * done);
    const parts = status === "downloading" ? 8 : 1;
    const partSize = Math.ceil(size / parts);
    const segments = Array.from({ length: parts }, (_, k) => {
      const start = k * partSize, end = Math.min(size, (k + 1) * partSize) - 1, len = end - start + 1;
      const got = Math.min(len, Math.round(len * Math.min(1, done * (0.7 + (0.6 * ((k * 37) % 10)) / 10))));
      return { index: k, start, end, downloaded: got, complete: got >= len };
    });
    const at = (m) => new Date(Date.now() - m * 60000).toISOString();
    return {
      id: "demo-" + i, url: "https://example.com/" + filename, final_url: null, filename,
      destination: "C:/Users/me/Downloads", size, downloaded, status, segments, queue_id: queueId,
      category_id: category(cat), color: null, error: null, speed_limit: null,
      created_at: at(minutesAgo), completed_at: status === "completed" ? at(minutesAgo * 0.8) : null,
      speed, eta,
    };
  };
  const downloads = [
    make(1, "ubuntu-26.04-desktop-amd64.iso", 6.2 * GB, 0.62, "downloading", 6, 18.4 * MB, 186, 5),
    make(2, "Blender-5.1-windows-x64.msi", 412 * MB, 0.34, "downloading", 6, 9.6 * MB, 29, 8),
    make(3, "Interview-with-the-maintainers.mp4", 1.4 * GB, 0.81, "downloading", 2, 6.1 * MB, 45, 12),
    make(4, "field-recordings-vol2.flac", 286 * MB, 0.18, "paused", 1, 0, null, 20),
    make(5, "annual-report-2026.pdf", 14.8 * MB, 1, "completed", 3, 0, null, 40),
    make(6, "photo-library-backup.zip", 3.1 * GB, 1, "completed", 5, 0, null, 70),
    make(7, "nightly-build-arm64.tar.gz", 220 * MB, 0, "queued", 5, 0, null, 3),
    make(8, "font-specimens.7z", 48 * MB, 0.42, "failed", 5, 0, null, 90),
  ];
  downloads[7].error = "Server closed the connection";
  const store = useDownloadStore.getState();
  store.setDownloads(downloads);
  for (const d of downloads) store.updateProgress(d.id, d.downloaded, d.size, d.speed, d.eta);
  // The last minute of the selected download, for the inspector's speed graph.
  const { recordSpeed } = await import("/src/lib/speed-history.ts");
  const now = performance.now();
  let bytes = 0;
  for (let s = -64; s <= 2; s++) {
    const wave = 1 + 0.12 * Math.sin(s / 7) + 0.07 * Math.sin(s * 1.9) - (s > -40 && s < -34 ? 0.25 : 0);
    recordSpeed("demo-1", bytes, undefined, now + s * 1000);
    bytes += downloads[0].speed * wave;
  }
  return true;
})()`;

const configure = ({ theme, view, inspector, tab, select }) => `(async () => {
  // Headless browsers can stop a colour transition halfway: switch them off.
  const style = document.createElement("style");
  style.textContent = "*, *::before, *::after { transition: none !important; animation: none !important; }";
  document.head.appendChild(style);
  const { useSettingsStore } = await import("/src/stores/settings.ts");
  const { useViewPreferences } = await import("/src/stores/view-preferences.ts");
  const { useDownloadStore } = await import("/src/stores/downloads.ts");
  useSettingsStore.getState().setTheme(${JSON.stringify(theme)});
  const view = useViewPreferences.getState();
  view.setViewMode(${JSON.stringify(view)});
  view.setInspectorOpen(${inspector});
  ${tab ? `view.setInspectorTab(${JSON.stringify(tab)});` : ""}
  useDownloadStore.getState().setSelected(${JSON.stringify(select)});
  useDownloadStore.getState().setFocusedId(${JSON.stringify(select[0] ?? null)});
  return true;
})()`;

function findBrowser() {
  const candidates = [
    process.env.BROWSER_PATH,
    "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Google/Chrome/Application/chrome.exe",
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
    "/usr/bin/microsoft-edge",
  ];
  const found = candidates.find((p) => p && existsSync(p));
  if (!found) {
    throw new Error("No Chrome or Edge found. Set BROWSER_PATH to the browser's program file.");
  }
  return found;
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function main() {
  try {
    await fetch(APP_URL);
  } catch {
    throw new Error(
      `The app's interface is not running at ${APP_URL}. Start it with: pnpm --filter @fdownly/desktop dev`
    );
  }

  // sharp comes with Next.js; it turns the PNG captures into WebP.
  const require = createRequire(import.meta.url);
  const sharp = require(require.resolve("sharp", { paths: [require.resolve("next")] }));

  const profile = join(tmpdir(), `fdownly-screenshots-${Date.now()}`);
  const browser = spawn(
    findBrowser(),
    [
      "--headless=new", `--remote-debugging-port=${DEBUG_PORT}`, `--user-data-dir=${profile}`,
      "--no-first-run", "--hide-scrollbars", "--force-color-profile=srgb", "about:blank",
    ],
    { stdio: "ignore" }
  );

  try {
    let wsUrl;
    for (let i = 0; i < 50 && !wsUrl; i++) {
      await sleep(200);
      try {
        const targets = await (await fetch(`http://127.0.0.1:${DEBUG_PORT}/json/list`)).json();
        wsUrl = targets.find((t) => t.type === "page")?.webSocketDebuggerUrl;
      } catch {
        // not listening yet
      }
    }
    if (!wsUrl) throw new Error("The browser did not start.");

    const ws = new WebSocket(wsUrl);
    await new Promise((resolve, reject) => {
      ws.addEventListener("open", resolve, { once: true });
      ws.addEventListener("error", reject, { once: true });
    });
    let nextId = 1;
    const pending = new Map();
    ws.addEventListener("message", (event) => {
      const msg = JSON.parse(event.data);
      const call = pending.get(msg.id);
      if (!call) return;
      pending.delete(msg.id);
      if (msg.error) call.reject(new Error(msg.error.message));
      else call.resolve(msg.result);
    });
    const send = (method, params = {}) =>
      new Promise((resolve, reject) => {
        const id = nextId++;
        pending.set(id, { resolve, reject });
        ws.send(JSON.stringify({ id, method, params }));
      });
    const evaluate = async (expression) => {
      const result = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
      if (result.exceptionDetails) {
        throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
      }
      return result.result.value;
    };

    await send("Page.enable");
    await send("Runtime.enable");
    await send("Emulation.setDeviceMetricsOverride", {
      width: 1280, height: 800, deviceScaleFactor: 2, mobile: false,
    });
    mkdirSync(OUT_DIR, { recursive: true });

    for (const shot of SHOTS) {
      for (const theme of ["light", "dark"]) {
        await send("Page.navigate", { url: APP_URL });
        // Wait until the app has drawn its window.
        for (let i = 0; i < 40; i++) {
          await sleep(250);
          if (await evaluate(`document.body.innerText.includes("All Downloads")`)) break;
        }
        await evaluate(SEED);
        await sleep(300);
        await evaluate(configure({ ...shot, theme }));
        await sleep(2000);
        const { data } = await send("Page.captureScreenshot", { format: "png" });
        const file = join(OUT_DIR, `${shot.name}-${theme}.webp`);
        await sharp(Buffer.from(data, "base64")).webp({ quality: 86 }).toFile(file);
        console.log(`Saved ${file}`);
        const readme = README_SHOTS[`${shot.name}-${theme}`];
        if (readme) {
          const png = join(README_DIR, readme);
          await sharp(Buffer.from(data, "base64")).png({ compressionLevel: 9, palette: true, quality: 90 }).toFile(png);
          console.log(`Saved ${png}`);
        }
      }
    }
    ws.close();
  } finally {
    browser.kill();
    await sleep(500);
    rmSync(profile, { recursive: true, force: true, maxRetries: 3 });
  }
}

main().catch((err) => {
  console.error(err.message);
  process.exit(1);
});
