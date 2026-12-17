# Release Process

This document explains how releases are automated via GitHub Actions.

## First FDownly release

FDownly 1.13.0 is dated December 16, 2026. The desktop app uses a separate profile. Include the [migration and pairing instructions](REBRANDING.md) in the release notes.

Before pushing, confirm that the current branch contains only the intended FDownly history. Push only the intended branch and release tag.

## Overview

When you push a version tag, GitHub Actions automatically:
1. Builds the desktop app for Windows, macOS, and Linux
2. Builds the browser extension for Chrome and Firefox
3. Creates ZIPs for the extensions
4. Uploads all artifacts to the GitHub Release

**No manual building or uploading needed!** ✅

For stable tags the Windows job also builds an MSIX for the Microsoft Store,
which you upload in Partner Center yourself: see [MICROSOFT_STORE.md](MICROSOFT_STORE.md).

## How to Release

### Step 1: Bump Version

The release version is in these files, which must all match:

```
package.json
Cargo.toml                                  (workspace version)
Cargo.lock                                  (updated by cargo)
apps/desktop/package.json
apps/extension/package.json
apps/desktop/src-tauri/tauri.conf.json
```

Edit them, run `cargo check` to update `Cargo.lock`, then check:

```bash
pnpm check:version
node scripts/check-locales.mjs --all
```

The release stops if a version does not match the tag, or if a translation is
incomplete. WXT reads the extension package version. The release job checks both generated manifests and the Firefox minimum of 109.0 before packaging.

The release notes come from the matching changelog section, such as `## [1.13.0] - 2026-12-16`.

### Step 2: Commit and Tag

```bash
git add .
git commit -m "Bump version to 1.13.0"
git tag v1.13.0
git push https://github.com/feguino/fdownly.git HEAD:main
git push https://github.com/feguino/fdownly.git v1.13.0
```

### Step 3: GitHub Actions Takes Over

The tag starts **Build and Release** (`.github/workflows/release.yml`):

- Runs the reusable Checks workflow on the release commit. A failed check stops the release before draft creation.
- Creates the release as a draft, which users do not see
- Runs on: Windows, macOS (Intel & Apple Silicon), Linux
- Builds the two browser bundles once and shares their files and SHA-256 hashes with the desktop jobs. Each runner verifies them before Tauri embeds them. Local Tauri builds still build both extensions.
- Creates platform-specific installers (`.msi`, `.exe`, `.dmg`, `.deb`, `.rpm`, `.AppImage`)
- Builds the extension ZIPs: `fdownly-extension-chrome-X.Y.Z.zip`, `fdownly-extension-firefox-X.Y.Z.zip`
- Checks the draft for nonempty installers, both DMG architectures, the AppImage zsync companion and both versioned ZIPs before uploading `SHA256SUMS.txt`
- Publishes the release once all of that worked

### Step 4: Verify

1. Go to [GitHub Releases](https://github.com/feguino/fdownly/releases)
2. Check that the latest release has:
   - Desktop app binaries for all platforms
   - Browser extension ZIPs
   - Changelog extracted from CHANGELOG.md

3. Verify both macOS architectures and compare the downloads against `SHA256SUMS.txt`.
4. After publication, run `pnpm --filter next build` and deploy `apps/next/out/`. The static site reads release metadata at build time. Check the installer and extension links on the deployed site.

## CI/CD Details

### Caching Strategy

The workflows use GitHub's cache to speed up builds:

**pnpm Cache:**
```yaml
- name: Setup pnpm cache
  uses: actions/cache@v5
  with:
    path: ${{ env.STORE_PATH }}
    key: ${{ runner.os }}-pnpm-store-${{ hashFiles('**/pnpm-lock.yaml') }}
    restore-keys: |
      ${{ runner.os }}-pnpm-store-
```

**Rust Cache:**
```yaml
- name: Setup Rust cache
  uses: Swatinem/rust-cache@v2
  with:
    workspaces: '. -> target'
```

### Why `--frozen-lockfile`?

- Ensures exact versions from `pnpm-lock.yaml` are used
- Prevents dependency updates during CI
- Cache works properly with exact hash
- Reproducible builds

### Local Testing

To test the build locally before releasing:

```bash
# Install
pnpm install --frozen-lockfile

# Copy icons
pnpm --filter @fdownly/extension run copy-icons

# Build extensions
pnpm --filter @fdownly/extension run build:chrome
pnpm --filter @fdownly/extension run build:firefox
node scripts/check-extension-manifests.mjs

# Build the desktop installers (target/release/bundle)
pnpm tauri build
```

To build only the extension on GitHub, run **Build Browser Extensions** by hand from the Actions tab. Its ZIPs are kept with the run.

## Troubleshooting

### The release stays a draft

Review the failed job before retrying. If the shared extension artifact expired after seven days, rerun the extension job and its dependent builds.
1. Go to [Actions](https://github.com/feguino/fdownly/actions)
2. Find the failed workflow
3. Check the step logs for errors
4. Choose "Re-run failed jobs": the release is published when they pass

### Extensions not building

Common causes:
- `pnpm-lock.yaml` out of sync: Run `pnpm install` locally
- Icons not copied: Check `apps/extension/scripts/copy-icons.js`
- WXT build error: Run `pnpm --filter @fdownly/extension run build:chrome` locally

### Version mismatch

Run `pnpm check:version` to identify the mismatch. Correct it before tagging. If a version is already public, publish the correction under a new version.

## Future Improvements

- [ ] Automated changelog generation from commits
- [ ] Signed binaries for macOS
- [ ] Notarization for macOS
- [ ] Browser extension store submissions
