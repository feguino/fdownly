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

## One-time setup

1. **Partner Center account**: register at <https://partner.microsoft.com/dashboard>
   (Apps and games). Individual accounts are cheaper than company accounts.
2. **Reserve the app name.** Use a name of your own: the Store rejects names
   that suggest another publisher's product.
3. **Copy the identity** from *Product management > Product identity*:
   - `Package/Identity/Name` → `MSSTORE_IDENTITY_NAME`
   - `Package/Identity/Publisher` (`CN=...`) → `MSSTORE_PUBLISHER`
   - `Package/Properties/PublisherDisplayName` → `MSSTORE_PUBLISHER_DISPLAY_NAME`
   - the reserved name → `MSSTORE_DISPLAY_NAME`
4. Add those four as **repository variables** (not secrets; they are public in
   the package anyway): *Settings > Secrets and variables > Actions > Variables*.

## Each release

1. Push a stable tag (`v1.14.0`) as usual. For stable tags the Windows job also
   builds `FDownly_<version>_x64.msix` and attaches it to the workflow run as the
   `msstore-msix` artifact. Pre-release tags are skipped: MSIX versions are
   numbers only (`1.14.0` → `1.14.0.0`).
2. Download the artifact, then in Partner Center create a submission and upload
   the `.msix` under *Packages*. It is unsigned on purpose: the Store signs it.
3. First submission only, fill in the listing:
   - **Privacy policy URL** (required: the app uses the network). Use the text
     of `apps/desktop/src/content/privacy-policy.md`; it covers torrents, which
     connect to other people's computers and upload to them.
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
