# Rebranding plan

This project started as a fork of [novincode/dlman](https://github.com/novincode/dlman)
and is becoming an independent app with its own name, look and release
channels. This document tracks the plan and the decisions made so far.

## Migration status (2026-12-16)

FDownly uses [feguino/fdownly](https://github.com/feguino/fdownly) for source, issues and releases. This is a separate repository. Old links and existing installations may still point to the previous release feed.

- The CLI is `fdownly`. Rust crates use the fdownly- prefix and workspace packages use @fdownly.
- Desktop, Microsoft Store, extension and website icons have been updated.
- The desktop accepts both fdownly:// and dlman:// links.
- Desktop ID and data directory name: `com.feguens.fdownly`. The credential service is FDownly. Firefox uses `fdownly@feguens.com`.
- The website is [fdownly.feguens.com](https://fdownly.feguens.com). Support links use [Ko-fi](https://ko-fi.com/feguens).

## Moving from DLMan

The new app starts with a separate profile. Finish active downloads, back up settings in DLMan and quit it before installing FDownly. Restore a trusted settings backup through Settings, then verify download destinations. Keep the original profile until you have checked your queues and history. These do not transfer automatically. Re-enter saved credentials and pair the new extension under Settings → Browser Integration.

The CLI now defaults to the fdownly folder. To access an existing profile, use an explicit --data-dir with the other app closed. Portable builds use the data folder beside the executable. Use separate portable folders for the two apps. Avoid assigning both apps the same link handlers.

## Before the first release

- [x] Preserve the original Novin Code copyright notice alongside any fork attribution.
- [ ] Review the full Git history and files before publishing main. Configure Actions and release credentials in the destination repository.
- [ ] Test migration from DLMan to FDownly 1.13.0 with saved queues, browser pairing and existing links. Document the manual upgrade path for users on the old feed.
- [ ] Verify the Firefox listing, Partner Center identity, DNS, HTTPS and sponsorship accounts.
- [ ] Follow [the release guide](RELEASE.md) and verify the download links after publishing.

## Release channels (free only)

| Channel | Cost | Notes |
|---|---|---|
| GitHub Releases | Free | Already automated by `.github/workflows/release.yml` |
| Website download page | Free | Detects the OS and links to the latest GitHub release |
| Microsoft Store | Free for individual developers (check when registering) | MSIX build is ready; see [MICROSOFT_STORE.md](MICROSOFT_STORE.md). The Store signs the package, so no SmartScreen warning |
| winget | Free | Submit a manifest to `microsoft/winget-pkgs`, pointing at the GitHub `.msi` |
| Flathub (Linux) | Free | Needs a Flatpak manifest and a review |
| Firefox Add-ons | Free | Replaces "load unpacked" for Firefox users |
| Microsoft Edge Add-ons | Free | Chrome-based browsers can install from it |

**Not included (paid)**
- Windows code signing for the `.msi`/`.exe`: without it, SmartScreen warns on
  first install. Free option to try: [SignPath Foundation](https://signpath.org)
  signs open-source projects at no cost after an application.
- Apple Developer Program ($99/year): without it, macOS builds stay unsigned and
  users keep running the `xattr -cr` workaround. This also rules out Homebrew
  casks, which require signed apps.
- Chrome Web Store: one-time $5 registration fee. Chrome users can use the Edge
  Add-ons listing or load the extension unpacked until then.

## Website

Rebrand the existing site in `apps/next` (Next.js) instead of starting over.

- [ ] Verify the new branding and refresh screenshots
- [x] Switch to a static export (`output: 'export'` in `next.config.ts`) and drop
      the Cloudflare Workers setup. `pnpm build` writes the site to `apps/next/out/`,
      and `pnpm serve` previews it on http://localhost:4173
- [ ] Host it for free on GitHub Pages or Cloudflare Pages (your own account),
      deployed by CI on every push to `main`
- [ ] Pages: home, features, download (per OS, plus store links), docs,
      changelog (generated from `CHANGELOG.md`), **privacy policy** (required by
      the Microsoft Store and the add-on stores), support
- [ ] Confirm the production domain

---

## Later (not in this plan)

- **Android and iOS apps** to control the desktop app remotely: add, pause and
  resume downloads, and see progress. They will need the desktop app to accept
  connections from other devices on the network, with secure pairing.
- Paid code signing for Windows and macOS, and the Chrome Web Store, if needed.
