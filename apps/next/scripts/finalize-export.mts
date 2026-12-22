import { readdir, readFile, writeFile } from "node:fs/promises";
import { basename, dirname, join, sep } from "node:path";
import { siteConfig } from "../src/data/site";
import { localeDirection, splitLocale } from "../src/i18n/config";

const output = "out";
const urls: string[] = [];

// With trailingSlash enabled, each public route has its own index.html.
for (const file of await readdir(output, { recursive: true })) {
  if (basename(file) !== "index.html") continue;
  const path = file === "index.html" ? "/" : "/" + dirname(file).split(sep).join("/") + "/";
  const filename = join(output, file);
  const html = await readFile(filename, "utf8");
  if (/<meta name="robots" content="[^"]*noindex/i.test(html)) continue;

  const url = new URL(path, siteConfig.url).href;
  if (!html.includes(`rel="canonical" href="${url}"`)) {
    throw new Error(`Expected canonical URL ${url} in ${file}`);
  }
  urls.push(url);

  // The shared root layout cannot read the nested [locale] parameter.
  const { locale } = splitLocale(path);
  const localized = html.replace(/(<html\b[^>]*\blang=")[^"]*"/, `$1${locale}" dir="${localeDirection(locale)}"`);
  if (localized !== html) await writeFile(filename, localized);
}

const entries = urls.sort().map((url) => `  <url><loc>${url.replaceAll("&", "&amp;")}</loc></url>`);
await writeFile(join(output, "sitemap.xml"), `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${entries.join("\n")}
</urlset>
`);
await writeFile(join(output, "robots.txt"), `User-agent: *
Allow: /

Sitemap: ${siteConfig.url}/sitemap.xml
`);
console.log(`Wrote sitemap with ${urls.length} canonical URLs.`);
