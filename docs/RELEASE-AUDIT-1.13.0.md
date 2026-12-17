# FDownly 1.13.0 release audit

Reviewed December 16, 2026 on Windows, starting from commit `890cad5`. The release files agree on 1.13.0.

## Packaging fixes

- The [Tauri step](../.github/workflows/release.yml#L214) now passes the macOS matrix arguments to the build. Both targets were checked in the workflow. Verify each DMG on macOS with `lipo -archs` on the executable in the mounted app. Expect x86_64 for Intel and arm64 for Apple Silicon.
- The release workflow previously changed Firefox's minimum version when rewriting the extension version. [WXT](../apps/extension/wxt.config.ts) now uses the package version. Both [manifest checks](../scripts/check-extension-manifests.mjs) passed locally for 1.13.0, including Firefox minimum 109.0.

## Release safeguards

- [Checks](../.github/workflows/checks.yml) run on main and pull requests. [Publication](../.github/workflows/release.yml#L385) depends on packaging and checksums but does not require a passing check run for the tagged commit. Require the same commit to pass the workspace tests, Clippy, locales, frontend checks and builds. Add a manual approval before publishing the first stable release. A tag currently starts automatic publication.
- [Checksums](../.github/workflows/release.yml#L367) cover whatever was uploaded. Assert the expected inventory first, including Windows installers, both DMGs, Linux packages, the patched AppImage and its zsync companion, and both browser ZIPs. Download the draft assets to a fresh directory and verify `sha256sum -c SHA256SUMS.txt`. Keep the optional Store MSIX separate.
- Smoke-test a clean profile and an upgrade separately. Verify settings restore, pairing, disconnect fallback to the browser, pause/resume after restart, and an interrupted archive extraction. Include the reported case of choosing a later multipart volume alongside its first part. The detector tests cover sibling discovery. The exact file-picker path remains unverified.

## Documentation and website

The changelog, installation guides and website now describe the December 16 release. The static export generated 50 pages. Check the [release guide](RELEASE.md) after publication and rebuild the website to fetch the public artifacts.

## Efficiency improvements in priority order

1. **Reuse extension builds.** The four desktop matrix entries each build both browsers, and the standalone job builds both again. Build once on a clean runner and distribute the same two directories to the packaging jobs. Keep the local Tauri build hook for development. Measure total runner minutes and verify identical manifest and payload hashes.
2. **Reduce repeated archive scans.** [Core detection](../crates/fdownly-core/src/archive/mod.rs#L124) loads every download and enumerates destination folders. [The UI](../apps/desktop/src/stores/extraction.ts#L140) discards stale responses but still starts overlapping scans. Coalesce concurrent requests with one trailing refresh when files change. Benchmark a burst of completed downloads in the same directory and count directory reads. Preserve explicit rescans and discovery of files copied outside FDownly.
3. **Reduce social overlay work.** [The overlay](../apps/extension/src/lib/social-overlay.ts#L155) polls every 700 ms and measures every video before positioning the button. Suspend polling while hidden, resume on visibility change and profile a long feed before replacing polling with event-driven updates. Check scrolling, fullscreen transitions and navigation between videos.
4. **Measure the desktop under load.** Repeat the 10,000-row scenario in [the UI audit](../design/AUDIT.md) with the inspector open and closed. Track input latency and long tasks during concurrent progress updates. These are proposed measurements, not measured speedups.

## Local evidence

| Check | Result |
| --- | --- |
| `node scripts/check-version.mjs --tag v1.13.0` | Passed for desktop, Rust and extension versions |
| `node scripts/check-locales.mjs --all` | Five translations matched 1,370 English keys |
| `cargo test --offline --locked -p fdownly-core --lib --no-fail-fast` | 221 passed |
| `pnpm --filter @fdownly/extension test` | 31 passed in four files |
| Extension compile, desktop and website TypeScript checks | Passed |
| `pnpm lint` | Initial run reported five website warnings. Website lint passed with zero warnings after cleanup. |
| Relative Markdown file links in root and extension READMEs and top-level docs | No missing local files found in the checked links. Anchors and external URLs were outside this check. |

Both extension directories and the static site were built locally. Installers and ZIPs remain unverified. Full workspace tests, Clippy, clean frozen installation, live browser pairing, installer signing, platform smoke tests and deployed links remain release checks.
