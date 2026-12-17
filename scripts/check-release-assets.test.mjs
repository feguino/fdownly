import { test } from "node:test";
import assert from "node:assert/strict";
import { checkAssets } from "./check-release-assets.mjs";

const files = [
  "FDownly_1.13.0_x64_en-US.msi", "FDownly_1.13.0_x64-setup.exe",
  "FDownly_1.13.0_x64.dmg", "FDownly_1.13.0_aarch64.dmg",
  "FDownly_1.13.0_amd64.deb", "FDownly-1.13.0-1.x86_64.rpm",
  "FDownly_1.13.0_amd64.AppImage", "FDownly_1.13.0_amd64.AppImage.zsync",
  "fdownly-extension-chrome-1.13.0.zip", "fdownly-extension-firefox-1.13.0.zip",
];

test("require each release asset including a matching zsync companion", () => {
  checkAssets(files, "v1.13.0");
  for (const file of files) {
    assert.throws(() => checkAssets(files.filter(name => name !== file), "v1.13.0"), /Missing/);
  }
  assert.throws(() => checkAssets(files, "v1.13.1"), /chrome-1.13.1/);
});
