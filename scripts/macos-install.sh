#!/bin/bash
# FDownly macOS Installation Helper
# This script removes the quarantine attribute from FDownly
# Run this after copying FDownly.app to /Applications

set -e

APP_PATH="/Applications/FDownly.app"

echo "🚀 FDownly macOS Installation Helper"
echo "=================================="
echo ""

if [ -d "$APP_PATH" ]; then
    echo "📦 Found FDownly at $APP_PATH"
    echo "🔓 Removing quarantine attribute..."
    xattr -cr "$APP_PATH"
    echo ""
    echo "✅ Success! FDownly is now ready to use."
    echo ""
    echo "You can open FDownly from:"
    echo "  • Launchpad"
    echo "  • Applications folder"
    echo "  • Spotlight (Cmd + Space, type 'FDownly')"
    echo ""
else
    echo "❌ FDownly.app not found in /Applications"
    echo ""
    echo "Please follow these steps:"
    echo "  1. Download FDownly from the releases page"
    echo "  2. Open the .dmg file"
    echo "  3. Drag FDownly.app to the Applications folder"
    echo "  4. Run this script again"
    echo ""
    echo "Alternatively, run manually:"
    echo "  xattr -cr /path/to/FDownly.app"
    exit 1
fi
