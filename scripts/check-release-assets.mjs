import { readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

/** Require both architectures and the exact extension ZIPs for this tag. */
export function checkAssets(files, tag) {
  const required = [
    /\.msi$/i, /setup\.exe$/i, /_(x64|amd64|x86_64)\.dmg$/i, /_(aarch64|arm64)\.dmg$/i,
    /\.deb$/i, /\.rpm$/i, /\.AppImage$/,
  ];
  const missing = required.filter(pattern => !files.some(file => pattern.test(file)));
  for (const browser of ["chrome", "firefox"]) {
    const name = "fdownly-extension-" + browser + "-" + tag.replace(/^v/, "") + ".zip";
    if (!files.includes(name)) missing.push(name);
  }
  for (const image of files.filter(file => file.endsWith(".AppImage"))) {
    if (!files.includes(image + ".zsync")) missing.push(image + ".zsync");
  }
  if (missing.length) throw Error("Missing or empty release assets: " + missing.join(", "));
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [, , dir, tag] = process.argv;
  checkAssets(readdirSync(dir).filter(name => {
    const file = statSync(join(dir, name));
    return file.isFile() && file.size > 0;
  }), tag);
}
