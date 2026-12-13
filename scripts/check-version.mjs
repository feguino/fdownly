#!/usr/bin/env node
// Version guard (upstream #15).
//
// The desktop version is declared in several files. A release built from a
// mismatch ships installers whose name, About dialog and updater disagree.
// This checks that they all agree, and optionally that they match a tag:
//
//   node scripts/check-version.mjs            # files agree with each other
//   node scripts/check-version.mjs --tag v1.2.3
//
// The browser extension has its own version and release cycle; it is printed
// for reference but not compared.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const read = (path) => readFileSync(join(root, path), 'utf8');
const json = (path) => JSON.parse(read(path)).version;

function workspaceCargoVersion() {
  const toml = read('Cargo.toml');
  const section = toml.split(/^\[workspace\.package\]\s*$/m)[1]?.split(/^\[/m)[0] ?? '';
  return section.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
}

function lockedCrateVersions() {
  const lock = read('Cargo.lock');
  const found = {};
  for (const name of ['fdownly-desktop', 'fdownly-core', 'fdownly-types']) {
    const m = lock.match(new RegExp(`name = "${name}"\r?\nversion = "([^"]+)"`));
    found[`Cargo.lock (${name})`] = m?.[1];
  }
  return found;
}

const sources = {
  'package.json': json('package.json'),
  'apps/desktop/package.json': json('apps/desktop/package.json'),
  'apps/desktop/src-tauri/tauri.conf.json': json('apps/desktop/src-tauri/tauri.conf.json'),
  'Cargo.toml [workspace.package]': workspaceCargoVersion(),
  ...lockedCrateVersions(),
};

const args = process.argv.slice(2);
const tagIndex = args.indexOf('--tag');
const tag = tagIndex >= 0 ? args[tagIndex + 1] : undefined;
if (tagIndex >= 0 && !tag) {
  console.error('--tag needs a value, e.g. --tag v1.2.3');
  process.exit(2);
}

const expected = tag ? tag.replace(/^v/, '') : sources['package.json'];
const width = Math.max(...Object.keys(sources).map((k) => k.length));
let ok = true;
for (const [file, version] of Object.entries(sources)) {
  const good = version === expected;
  ok &&= good;
  console.log(`${good ? 'ok ' : 'BAD'}  ${file.padEnd(width)}  ${version ?? '(not found)'}`);
}
console.log(`     ${'apps/extension/package.json'.padEnd(width)}  ${json('apps/extension/package.json')} (not compared)`);

if (!ok) {
  console.error(`\nVersion mismatch: expected ${expected}${tag ? ` from tag ${tag}` : ''}.`);
  process.exit(1);
}
console.log(`\nAll desktop versions are ${expected}.`);
