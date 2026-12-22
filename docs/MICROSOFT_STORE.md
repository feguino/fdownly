# Microsoft Store (MSIX)

The Store build is the same `.exe` as the `.msi`/`.exe` installers, wrapped in
an MSIX package. The app detects package identity at runtime and adapts:

| Feature | Installers | Store (MSIX) |
|---|---|---|
| Updates | GitHub check in the app | Delivered by the Store; the update check, its menu item and its Settings section are hidden |
| Start at sign-in | Registry Run key (`tauri-plugin-autostart`) | Manifest `StartupTask` (`FDownlyStartup`), switched from Settings as usual |
| `fdownly://` links | Registered by the installer | Declared in the manifest |
| `magnet:` links and `.torrent` files | Settings > Torrents switch writes them under HKCU | Declared in the manifest; the user picks FDownly in Windows *Default apps* |

Code: `apps/desktop/src-tauri/src/msix.rs`, `apps/desktop/src/lib/distribution.ts`.
Package: `apps/desktop/packaging/msix/AppxManifest.xml`, `scripts/build-msix.ps1`.

## Store identity

Create an ignored `.env.msix.local` in the repository root. Use one unquoted
`KEY=value` per line with values from Partner Center > Product identity.

- `MSSTORE_IDENTITY_NAME` from Package/Identity/Name
- `MSSTORE_PUBLISHER` from Package/Identity/Publisher (include `CN=`)
- `MSSTORE_PUBLISHER_DISPLAY_NAME` from Package/Properties/PublisherDisplayName
- `MSSTORE_DISPLAY_NAME` for the reserved title (defaults to FDownly)

Run `./scripts/build-msix.ps1` after building the release executable.
Parameters override environment variables, which override the local file.
Local registration with `-Register` ignores the file.

For CI, configure the same keys as GitHub Actions repository secrets.
Without `MSSTORE_IDENTITY_NAME`, the workflow skips MSIX packaging.
The generated artifact contains the identity in its manifest.

## Each release

1. Push a stable tag (`v1.13.0`) as usual. For stable tags the Windows job also
   builds `FDownly_<version>_x64.msix` and attaches it to the workflow run as the
   `msstore-msix` artifact. Pre-release tags are skipped: MSIX versions are
   numbers only (`1.13.0` → `1.13.0.0`).
2. Download the artifact, then in Partner Center create a submission and upload
   the `.msix` under *Packages*. It is unsigned on purpose: the Store signs it.
3. First submission only, fill in the listing:
   - **Privacy policy URL** (required: the app uses the network). Use
     `https://fdownly.feguens.com/privacy/`. The website builds that page from
     `apps/desktop/src/content/privacy-policy.md`, the same text the app shows.
     It covers torrents, which connect to other people's computers and upload
     to them.
   - Screenshots, description, category (Utilities & tools), age rating.
   - **Restricted capability justification for `runFullTrust`**: "Desktop
     (Win32) app packaged with MSIX; it needs full trust to download files to
     user-chosen folders and to run its local browser-integration server."
4. Submit. Certification usually takes a few days.

## Testing locally

Turn on *Settings > System > For developers > Developer Mode*, then:

```powershell
cd apps/desktop; pnpm tauri build; cd ../..
./scripts/build-msix.ps1 -Register      # installs the unpacked package, unsigned
```

Start **FDownly** from the Start menu and check:
- Help menu, About and Settings show no update check.
- Settings > Start at sign-in turns on, and appears in Task Manager > Startup apps.
  After signing out and in, FDownly starts in the tray.
- A `fdownly://add-download?url=...` link (Win+R) opens the add-download popup.
- Downloads, the browser extension and the after-downloads power action work.

Remove it with `Get-AppxPackage FDownly.LocalTest | Remove-AppxPackage`.

## Notes

- **Data location**: a packaged app's writes to `%APPDATA%` are redirected to
  `%LOCALAPPDATA%\Packages\<package>\LocalCache`. Uninstalling removes them, and
  the Store copy does not see the settings of an installer copy (or the reverse).
- **WebView2** is part of Windows 11 and is on almost every Windows 10 PC. The
  package does not bundle it.
- **Icons**: the tiles use the Tauri-generated `Square*Logo.png`. For crisper
  taskbar icons, add `Square44x44Logo.targetsize-*.png` variants later.
- Languages: the manifest declares `en-us` only; add `<Resource>` entries when
  you add store listings in other languages.
