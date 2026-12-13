# Release Process

This document explains how releases are automated via GitHub Actions.

## First FDownly release

The last DLMan changelog entry is 1.13.0. The recommended next release is **1.14.0** to preserve upgrade ordering. Keep changes under Unreleased until the release is ready. Document the CLI rename and any extension reinstallation steps.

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

The desktop version is in these files, which must all match:

```
package.json
Cargo.toml                                  (workspace version)
Cargo.lock                                  (updated by cargo)
apps/desktop/package.json
apps/desktop/src-tauri/tauri.conf.json
```

Edit them, run `cargo check` to update `Cargo.lock`, then check:

```bash
pnpm check:version
pnpm check:locales
```

The release stops if a version does not match the tag, or if a translation is
incomplete. The extension's version (`apps/extension/package.json` and
`wxt.config.ts`) is set from the tag when it is built.

Add a `## [1.14.0] - YYYY-MM-DD` section to `CHANGELOG.md`: it becomes the release
notes.

### Step 2: Commit and Tag

```bash
git add .
git commit -m "Bump version to 1.14.0"
git tag v1.14.0
git push https://github.com/feguino/fdownly.git HEAD:main
git push https://github.com/feguino/fdownly.git v1.14.0
```

### Step 3: GitHub Actions Takes Over

The tag starts **Build and Release** (`.github/workflows/release.yml`):

- Creates the release as a draft, which users do not see
- Runs on: Windows, macOS (Intel & Apple Silicon), Linux
- Builds the desktop app
- Creates platform-specific installers (`.msi`, `.exe`, `.dmg`, `.deb`, `.rpm`, `.AppImage`)
- Builds the extension ZIPs: `fdownly-extension-chrome-X.Y.Z.zip`, `fdownly-extension-firefox-X.Y.Z.zip`
- Uploads everything to the draft, with a `SHA256SUMS.txt` for every file
- Publishes the release once all of that worked

**Total time:** ~5-10 minutes

### Step 4: Verify

1. Go to [GitHub Releases](https://github.com/feguino/fdownly/releases)
2. Check that the latest release has:
   - Desktop app binaries for all platforms
   - Browser extension ZIPs
   - Changelog extracted from CHANGELOG.md

Done! Users can download everything.

## CI/CD Details

### Caching Strategy

The workflows use GitHub's cache to speed up builds:

**pnpm Cache:**
```yaml
- name: Setup pnpm cache
  uses: actions/cache@v3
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

# Build the desktop installers (target/release/bundle)
pnpm tauri build
```

To build only the extension on GitHub, run **Build Browser Extensions** by hand from the Actions tab. Its ZIPs are kept with the run.

## Troubleshooting

### The release stays a draft

A build failed, so it was not published. Check the workflow logs:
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

Run `pnpm check:version` to see which file differs, and fix it. Delete the tag and
push it again once the files match.

## Future Improvements

- [ ] Automated changelog generation from commits
- [ ] Signed binaries for macOS
- [ ] Notarization for macOS
- [ ] Browser extension store submissions
