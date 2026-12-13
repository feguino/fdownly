# macOS — Remove quarantine after install
xattr -cr /Applications/FDownly.app

# Linux — Install .deb package
sudo dpkg -i fdownly_*_amd64.deb

# Linux — Install .rpm package
sudo dnf install fdownly-*.rpm

# Linux — Run AppImage
chmod +x FDownly_*.AppImage && ./FDownly_*.AppImage