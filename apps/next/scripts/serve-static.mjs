// Serves the static export in `out/` on http://localhost:4173 (or PORT),
// the way a static host would: `/download/` serves `download/index.html`.
// Run `pnpm build` first.
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { extname, join, normalize, sep } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../out", import.meta.url));
const port = Number(process.env.PORT) || 4173;

const types = {
	".html": "text/html; charset=utf-8",
	".js": "text/javascript; charset=utf-8",
	".css": "text/css; charset=utf-8",
	".json": "application/json; charset=utf-8",
	".txt": "text/plain; charset=utf-8",
	".xml": "application/xml; charset=utf-8",
	".svg": "image/svg+xml",
	".png": "image/png",
	".jpg": "image/jpeg",
	".ico": "image/x-icon",
	".webp": "image/webp",
	".woff": "font/woff",
	".woff2": "font/woff2",
};

async function resolveFile(urlPath) {
	const path = normalize(join(root, decodeURIComponent(urlPath)));
	if (path !== root && !path.startsWith(root + sep)) return null;
	for (const candidate of [path, join(path, "index.html"), `${path}.html`]) {
		try {
			if ((await stat(candidate)).isFile()) return candidate;
		} catch {
			// try the next candidate
		}
	}
	return null;
}

createServer(async (req, res) => {
	const urlPath = new URL(req.url ?? "/", "http://localhost").pathname;
	const file = (await resolveFile(urlPath)) ?? (await resolveFile("/404.html"));
	if (!file) {
		res.writeHead(404).end("Not found. Run `pnpm build` first.");
		return;
	}
	const status = file.endsWith(`${sep}404.html`) && urlPath !== "/404.html" ? 404 : 200;
	res.writeHead(status, { "Content-Type": types[extname(file)] ?? "application/octet-stream" });
	res.end(await readFile(file));
}).listen(port, () => {
	console.log(`Serving ${root} on http://localhost:${port}`);
});
