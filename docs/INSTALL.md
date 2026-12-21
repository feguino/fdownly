# Installation

FDownly 1.14.0 (December 21, 2026) uses a separate profile. See the [migration notes](REBRANDING.md) before switching from DLMan. For source builds, see [Development](DEVELOPMENT.md).

New installs save files in Downloads by default. In List view, click a row to select it. Click the arrow on the right to show or hide details.

Download from [Releases](https://github.com/feguino/fdownly/releases). Each release
has a `SHA256SUMS.txt` file to check your download against.

## Windows

1. Download `.msi` or `.exe`
2. Run the installer. It is not signed, so Windows SmartScreen may warn you:
   choose **More info ▸ Run anyway**
3. Open FDownly from the Start menu

### Portable mode

Put an empty file named `portable.flag` next to the FDownly program
(`fdownly-desktop.exe`). FDownly then keeps its data in a `data` folder there instead
of your user profile. Passwords still go to Windows Credential Manager, so they do
not move with the folder.

### Magnet links and `.torrent` files

Turn on **Settings ▸ Torrents ▸ Open magnet links and .torrent files with FDownly**.

## macOS

### Installation Steps

1. **Download the DMG**
   - Intel Mac: Download `FDownly_*_x64.dmg`
   - Apple Silicon (M1/M2/M3): Download `FDownly_*_aarch64.dmg`

2. **Install the App**
   - Open the `.dmg` file
   - Drag FDownly to your Applications folder

3. **First Launch (Required for unsigned apps)**
   
   Since FDownly is not signed with an Apple Developer certificate, macOS will block it by default. You have two options:

   **Option A: Remove quarantine via Terminal (Recommended)**
   ```bash
   xattr -cr /Applications/FDownly.app
   ```
   Then open FDownly normally.

   **Option B: Manual bypass**
   - Try to open FDownly (it will be blocked)
   - Go to **System Preferences → Security & Privacy → General**
   - Click **"Open Anyway"** next to the FDownly message
   - Click **"Open"** in the confirmation dialog

4. **Grant Permissions**
   - On first launch, you may be asked to allow:
     - **Notifications** - For download complete alerts
     - **Downloads folder access** - If saving there
   - Click "Allow" for the best experience

### Troubleshooting

**"App is damaged and can't be opened"**
```bash
xattr -cr /Applications/FDownly.app
```

**"Cannot be opened because the developer cannot be verified"**
- Use Option A or B from step 3 above

**Notifications not working**
1. Go to **System Preferences → Notifications**
2. Find FDownly in the list
3. Enable **Allow Notifications**

## Linux

Passwords are kept by the Secret Service (GNOME Keyring or KWallet). Without one,
saved logins stay in FDownly's database and archive passwords are not saved.

**Debian/Ubuntu:**
```bash
sudo dpkg -i fdownly_*_amd64.deb
```

**Fedora/RHEL:**
```bash
sudo dnf install fdownly-*.rpm
```

**AppImage:**
```bash
chmod +x FDownly_*.AppImage
./FDownly_*.AppImage
```

## Browser extension

Install it and pair it with FDownly: see the
[Extension README](../apps/extension/README.md).
