#!/usr/bin/env node
/**
 * Check the translation catalogs of the desktop app and the browser extension
 * against English.
 *
 *   node scripts/check-locales.mjs            # every locale
 *   node scripts/check-locales.mjs fr ru      # only these
 *   node scripts/check-locales.mjs --all      # list every problem, not the first 50
 *
 * Fails (exit 1) when a locale:
 *   - lacks a key English has (a plural key such as `x_other` is satisfied by
 *     any plural form of `x` the language uses: `_zero`, `_one`, `_two`,
 *     `_few`, `_many`, `_other`);
 *   - has a key English does not have (left over after a rename);
 *   - has an empty value, or a value that is an object where English has a
 *     string (or the other way round);
 *   - uses different {{placeholders}} than English (plural forms only need
 *     the placeholders their English plural group uses).
 *
 * Also fails when a catalog is not registered (in src/i18n/index.ts for the
 * app, src/lib/*-text.ts for the extension), and when the extension lacks one
 * of the app's languages: it always speaks the language of the app.
 */
import { readFileSync, readdirSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const CATALOGS = [
  { name: "app", dir: "apps/desktop/src/i18n/locales", file: "translation.json", index: "apps/desktop/src/i18n/index.ts" },
  { name: "extension", dir: "apps/extension/src/locales", file: "ui.json", index: "apps/extension/src/lib/ui-text.ts" },
  { name: "web pages", dir: "apps/extension/src/locales", file: "page.json", index: "apps/extension/src/lib/page-text.ts" },
];
const BASE = "en";
const PLURAL_SUFFIXES = ["_zero", "_one", "_two", "_few", "_many", "_other"];

function load(catalog, lang) {
  const file = join(root, catalog.dir, lang, catalog.file);
  try {
    return JSON.parse(readFileSync(file, "utf8"));
  } catch (err) {
    throw new Error(`${lang}: cannot read ${file}: ${err.message}`);
  }
}

/** Flatten to { "a.b.c": value }, keeping where an object sat. */
function flatten(obj, prefix = "", out = new Map()) {
  for (const [k, v] of Object.entries(obj)) {
    const key = prefix ? `${prefix}.${k}` : k;
    if (v !== null && typeof v === "object" && !Array.isArray(v)) flatten(v, key, out);
    else out.set(key, v);
  }
  return out;
}

function pluralBase(key) {
  const suffix = PLURAL_SUFFIXES.find((s) => key.endsWith(s));
  return suffix ? key.slice(0, -suffix.length) : null;
}

function placeholders(value) {
  if (typeof value !== "string") return [];
  return [...new Set([...value.matchAll(/\{\{\s*([\w.]+)\s*(?:,[^}]*)?\}\}/g)].map((m) => m[1]))].sort();
}

function checkLocale(catalog, lang, base) {
  const problems = [];
  const flat = flatten(load(catalog, lang));
  const basePlurals = new Map(); // plural base -> union of placeholders
  for (const [key, value] of base) {
    const pb = pluralBase(key);
    if (pb) basePlurals.set(pb, [...new Set([...(basePlurals.get(pb) ?? []), ...placeholders(value)])].sort());
  }

  // Keys English has.
  for (const [key, value] of base) {
    const pb = pluralBase(key);
    if (pb) {
      const hasAny = PLURAL_SUFFIXES.some((s) => flat.has(pb + s));
      if (!hasAny) problems.push(`missing: ${key}`);
      continue;
    }
    if (!flat.has(key)) {
      problems.push(`missing: ${key}`);
      continue;
    }
    const got = flat.get(key);
    if (typeof got !== typeof value) problems.push(`wrong type: ${key}`);
    else if (typeof got === "string" && got.trim() === "" && value.trim() !== "") problems.push(`empty: ${key}`);
    else {
      const want = placeholders(value).join(",");
      const have = placeholders(got).join(",");
      if (want !== have) problems.push(`placeholders differ: ${key} (en {{${want}}}, ${lang} {{${have}}})`);
    }
  }

  // Keys English does not have.
  for (const [key, got] of flat) {
    if (base.has(key)) continue;
    const pb = pluralBase(key);
    if (pb && basePlurals.has(pb)) {
      if (typeof got !== "string" || got.trim() === "") problems.push(`empty: ${key}`);
      // A plural form may drop {{count}} (e.g. "one file"), but must not invent names.
      const extra = placeholders(got).filter((p) => !basePlurals.get(pb).includes(p));
      if (extra.length) problems.push(`unknown placeholders in ${key}: ${extra.join(", ")}`);
      continue;
    }
    problems.push(`not in English: ${key}`);
  }
  return problems;
}

const languagesOf = ({ dir, file }) =>
  readdirSync(join(root, dir), { withFileTypes: true })
    .filter((d) => d.isDirectory() && d.name !== BASE && existsSync(join(root, dir, d.name, file)))
    .map((d) => d.name)
    .sort();

// The app's languages are everyone's.
const all = languagesOf(CATALOGS[0]);
const showAll = process.argv.includes("--all");
const wanted = process.argv.slice(2).filter((a) => !a.startsWith("--"));
const langs = wanted.length ? wanted : all;

let failed = false;
const registry = readFileSync(join(root, "apps/extension/src/lib/language.ts"), "utf8");
for (const lang of all) {
  if (!new RegExp(`^  ['"]?${lang}['"]?: \\{`, "m").test(registry)) {
    console.error(`${lang}: not registered in apps/extension/src/lib/language.ts`);
    failed = true;
  }
}
for (const catalog of CATALOGS) {
  const base = flatten(load(catalog, BASE));
  const index = readFileSync(join(root, catalog.index), "utf8");
  for (const lang of all) {
    if (!index.includes(`locales/${lang}/${catalog.file}`)) {
      console.error(`${lang}: not registered in ${catalog.index}`);
      failed = true;
    }
  }
  for (const lang of langs) {
    if (!existsSync(join(root, catalog.dir, lang, catalog.file))) {
      console.error(`${lang} (${catalog.name}): ${catalog.dir}/${lang}/${catalog.file} is missing`);
      failed = true;
      continue;
    }
    const problems = checkLocale(catalog, lang, base);
    if (problems.length) {
      failed = true;
      console.error(`${lang} (${catalog.name}): ${problems.length} problem(s)`);
      const limit = showAll ? problems.length : 50;
      for (const p of problems.slice(0, limit)) console.error(`  ${p}`);
      if (problems.length > limit) console.error(`  … and ${problems.length - limit} more`);
    } else {
      console.log(`${lang} (${catalog.name}): ok (${base.size} English keys)`);
    }
  }
}
process.exit(failed ? 1 : 0);
