import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const read = (path) => JSON.parse(readFileSync(new URL('../apps/extension/' + path, import.meta.url), 'utf8'));
const version = read('package.json').version.split('-')[0];

for (const [target, mv] of [['chrome-mv3', 3], ['firefox-mv2', 2]]) {
  const manifest = read('dist/' + target + '/manifest.json');
  assert.equal(manifest.version, version, target + ' package version');
  assert.equal(manifest.manifest_version, mv, target + ' manifest version');
  if (target === 'firefox-mv2') {
    assert.equal(manifest.browser_specific_settings?.gecko?.strict_min_version, '109.0', 'Firefox minimum version');
  }
  console.log(target + ' verified for ' + version);
}
