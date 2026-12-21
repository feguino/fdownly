#!/usr/bin/env node
/**
 * The desktop app and the browser extension share one icon language: Hugeicons
 * Stroke Rounded. The extension is built on its own (browser stores ask for its
 * source), so it keeps a small copy of the app's set. This check fails (exit 1)
 * when the copy drifts:
 *   - an extension icon has no app icon of that name, or shows another glyph;
 *   - the stroke weights differ;
 *   - file types get another icon or colour than in the app;
 *   - either side takes an icon from elsewhere or draws one by hand.
 */
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const read = (path) => readFileSync(join(root, path), "utf8");
const problems = [];

const APP = "apps/desktop/src/components/ui/icons.tsx";
const EXTENSION = "apps/extension/src/components/icons.tsx";
const PAGE = "apps/extension/src/lib/page-icons.ts";

const glyphs = (path) => new Map([...read(path).matchAll(/^export const (\w+) = make\((\w+),/gm)].map((m) => [m[1], m[2]]));
const pageGlyphs = new Map([...read(PAGE).matchAll(/^ {2}(\w+): (\w+Icon),$/gm)].map((m) => [m[1], m[2]]));
const app = glyphs(APP);

for (const [path, icons] of [[EXTENSION, glyphs(EXTENSION)], [PAGE, pageGlyphs]]) {
  if (icons.size === 0) problems.push(`${path}: no icons found; has the file changed shape?`);
  for (const [name, glyph] of icons) {
    if (!app.has(name)) problems.push(`${path}: ${name} is not an icon of the app (${APP})`);
    else if (app.get(name) !== glyph) problems.push(`${path}: ${name} is ${glyph}, in the app ${app.get(name)}`);
  }
}

const strokes = [
  [APP, /strokeWidth = ([\d.]+)/],
  [EXTENSION, /strokeWidth = ([\d.]+)/],
  [PAGE, /out\['stroke-width'\] = '([\d.]+)'/],
].map(([path, pattern]) => read(path).match(pattern)?.[1]);
if (!strokes[0] || new Set(strokes).size !== 1) problems.push(`stroke weights differ: ${strokes.join(", ")}`);

/** File endings and looks, as comparable lines. */
const fileTypes = (path) =>
  [...read(path).replaceAll("'", '"').matchAll(/^add\(.*\);|^ {2}\w+: \{ Icon: .*\},/gm)].map((m) => m[0].trim()).join("\n");
const types = fileTypes("apps/desktop/src/components/downloads/FileTypeTile.tsx");
if (!types || types !== fileTypes("apps/extension/src/components/FileTypeTile.tsx"))
  problems.push("FileTypeTile.tsx: file types or their icons differ between the app and the extension");

function* sources(dir) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) yield* sources(path);
    else if (/\.tsx?$/.test(entry.name)) yield path;
  }
}
for (const dir of ["apps/desktop/src", "apps/extension/src"]) {
  for (const file of sources(join(root, dir))) {
    const path = relative(root, file).replaceAll("\\", "/");
    if ([APP, EXTENSION, PAGE].includes(path)) continue;
    const text = readFileSync(file, "utf8");
    if (/from ["'](@hugeicons\/|@radix-ui\/react-icons|lucide-react|react-icons)/.test(text))
      problems.push(`${path}: import icons from the app's icon set, not from a library`);
    // Exclude only the live speed plot. Other SVGs in the same file still count.
    const iconSource = path === "apps/desktop/src/components/inspector/SpeedGraph.tsx"
      ? text.replace(/<svg\s+data-chart="speed-history"/, "")
      : text;
    if (/<svg[\s>]/.test(iconSource)) problems.push(`${path}: draws its own SVG icon`);
  }
}

if (problems.length) {
  for (const problem of problems) console.error(problem);
  process.exit(1);
}
console.log(`icons: ok (${glyphs(EXTENSION).size + pageGlyphs.size} extension icons match the app)`);
