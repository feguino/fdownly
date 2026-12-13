#!/usr/bin/env node
/**
 * Check the desktop app's translation catalogs against English.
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
 * Also fails when a locale folder is not registered in src/i18n/index.ts.
 */
import { readFileSync, readdirSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const localesDir = join(root, "apps/desktop/src/i18n/locales");
const indexFile = join(root, "apps/desktop/src/i18n/index.ts");
const BASE = "en";
const PLURAL_SUFFIXES = ["_zero", "_one", "_two", "_few", "_many", "_other"];

function load(lang) {
  const file = join(localesDir, lang, "translation.json");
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

function checkLocale(lang, base) {
  const problems = [];
  const flat = flatten(load(lang));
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

const base = flatten(load(BASE));
const all = readdirSync(localesDir, { withFileTypes: true })
  .filter((d) => d.isDirectory() && d.name !== BASE && existsSync(join(localesDir, d.name, "translation.json")))
  .map((d) => d.name)
  .sort();
const showAll = process.argv.includes("--all");
const wanted = process.argv.slice(2).filter((a) => !a.startsWith("--"));
const langs = wanted.length ? wanted : all;

let failed = false;
const index = readFileSync(indexFile, "utf8");
for (const lang of all) {
  if (!index.includes(`locales/${lang}/translation.json`)) {
    console.error(`${lang}: not registered in apps/desktop/src/i18n/index.ts`);
    failed = true;
  }
}
for (const lang of langs) {
  const problems = checkLocale(lang, base);
  if (problems.length) {
    failed = true;
    console.error(`${lang}: ${problems.length} problem(s)`);
    const limit = showAll ? problems.length : 50;
    for (const p of problems.slice(0, limit)) console.error(`  ${p}`);
    if (problems.length > limit) console.error(`  … and ${problems.length - limit} more`);
  } else {
    console.log(`${lang}: ok (${base.size} English keys)`);
  }
}
process.exit(failed ? 1 : 0);
