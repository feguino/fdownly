# FDownly 1.13.0 release audit

Reviewed December 16, 2026 on Windows, starting from commit `890cad5`. The release files agree on 1.13.0.

## Packaging fixes

- The [Tauri step](../.github/workflows/release.yml#L214) now passes the macOS matrix arguments to the build. Both targets were checked in the workflow. Verify each DMG on macOS with `lipo -archs` on the executable in the mounted app. Expect x86_64 for Intel and arm64 for Apple Silicon.
- The release workflow previously changed Firefox's minimum version when rewriting the extension version. [WXT](../apps/extension/wxt.config.ts) now uses the package version. Both [manifest checks](../scripts/check-extension-manifests.mjs) passed locally for 1.13.0, including Firefox minimum 109.0.

## Release safeguards

- The release workflow now calls [Checks](../.github/workflows/checks.yml) on the release commit before creating a draft. Publication remains automatic after successful packaging and verification.
- [Inventory validation](../scripts/check-release-assets.mjs) checks nonempty draft downloads for the expected platform formats, both macOS architectures, matching AppImage zsync filenames and versioned browser ZIPs. Inspect the actual binary architectures and verify the published checksums on clean machines. The Store MSIX remains separate.
- Smoke-test a clean profile and an upgrade separately. Verify settings restore, pairing, disconnect fallback to the browser, pause/resume after restart, and an interrupted archive extraction. Include the reported case of choosing a later multipart volume alongside its first part. The detector tests cover sibling discovery. The exact file-picker path remains unverified.

## Documentation and website

The changelog, installation guides and website now describe the December 16 release. The static export generated 50 pages. Check the [release guide](RELEASE.md) after publication and rebuild the website to fetch the public artifacts.

## Efficiency changes and measurements

- The [release workflow](../.github/workflows/release.yml) builds two browser bundles instead of ten across five jobs. The four desktop targets use the files from the ZIP packaging job. Measure runner minutes on GitHub before drawing conclusions about overall release time.
- The [desktop refresh queue](../apps/desktop/src/lib/archive-refresh.ts) combines overlapping requests. A test simulated one active read and 100 more requests. Two reads ran and only the final result was published. Backend auto-extraction can still initiate its own scans.
- The [social overlay](../apps/extension/src/lib/social-overlay.ts) reacts to media, visibility, scroll, resize, navigation and fullscreen changes. A timer test found no idle rescans and one follow-up scan for 50 synchronous scroll events. A local Chrome fixture verified positioning, fullscreen, route transitions and cleanup. Test real feeds before release.

### Detailed view stress test

Windows, headless Chrome, 1280 x 800, Vite development mode. The [benchmark](../scripts/benchmark-downloads.mjs) loads 10,000 rows, advances 3,000 pixels 40 times and updates eight transfers per step. The table compares one run before and after caching timestamps and sorted snapshots. Blocking time sums the portion of each long task above 50 ms.

| Inspector | Elapsed before | Elapsed after | Blocking before | Blocking after |
| --- | ---: | ---: | ---: | ---: |
| Closed | 26.13 s | 13.72 s | 21.21 s | 9.18 s |
| Open | 24.56 s | 12.37 s | 19.66 s | 7.94 s |

The first pair of runs recorded 80 long tasks per scenario. A repeat with external HTTP requests intercepted took 21.30 s closed (83 long tasks, 16.16 s blocking) and 14.99 s open (80 long tasks, 10.42 s blocking). Timing varied enough that a fixed percentage improvement would be misleading. These synthetic results do not measure native WebView input latency. Profile batching progress updates next. To repeat, install Chrome, make playwright-core available to Node (for example via NODE_PATH pointing to a temporary installation), and run `node scripts/benchmark-downloads.mjs` with port 1421 free. Screenshots go to the OS temporary directory.

## Local evidence

| Check | Result |
| --- | --- |
| `node scripts/check-version.mjs --tag v1.13.0` | Passed for desktop, Rust and extension versions |
| `node scripts/check-locales.mjs --all` | Five translations matched 1,370 English keys |
| `cargo test --offline --locked -p fdownly-core --lib --no-fail-fast` | 221 passed |
| `pnpm --filter @fdownly/extension test` | 32 passed in five files |
| Extension compile, desktop and website TypeScript checks | Passed |
| `pnpm lint` | Initial run reported five website warnings. Website lint passed with zero warnings after cleanup. |
| Relative Markdown file links in root and extension READMEs and top-level docs | No missing local files found in the checked links. Anchors and external URLs were outside this check. |

Both extension directories and the static site were built locally. Installers and ZIPs remain unverified. Full workspace tests, Clippy, clean frozen installation, live browser pairing, installer signing, platform smoke tests and deployed links remain release checks.
