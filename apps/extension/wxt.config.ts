import { defineConfig } from 'wxt';
import react from '@vitejs/plugin-react';
import { version } from './package.json';
import nativeHost from './native-host.json';
import fs from 'fs';
import path from 'path';

// Bundle toolbar icons and the flags used by the options page.
function copyIconsPlugin() {
  return {
    name: 'copy-icons',
    writeBundle(options: any) {
      const outputDir = options.dir || 'dist/chrome-mv3';
      fs.cpSync(path.resolve(__dirname, 'public', 'flags'), path.resolve(outputDir, 'flags'), { recursive: true });
      const iconSourceDir = path.resolve(__dirname, 'public', 'icon');
      const iconOutputDir = path.resolve(outputDir, 'icon');

      if (!fs.existsSync(iconSourceDir)) {
        console.warn('Icon source directory not found:', iconSourceDir);
        return;
      }

      if (!fs.existsSync(iconOutputDir)) {
        fs.mkdirSync(iconOutputDir, { recursive: true });
      }

      const files = fs.readdirSync(iconSourceDir);
      files.forEach((file) => {
        if (file.endsWith('.png')) {
          const src = path.join(iconSourceDir, file);
          const dst = path.join(iconOutputDir, file);
          fs.copyFileSync(src, dst);
        }
      });

      console.log(`✓ Icons copied to ${iconOutputDir}`);
    },
  };
}

// See https://wxt.dev/api/config.html
export default defineConfig({
  srcDir: 'src',
  outDir: 'dist',
  publicDir: 'public',
  manifest: ({ browser }) => ({
    name: 'FDownly - Download Manager',
    description: 'Intercept browser downloads and send them to FDownly desktop app for faster, resumable downloads with queue management.',
    version: version.split('-')[0],
    // A fixed ID in Chromium browsers, unpacked or from a store: the app's
    // native messaging registration allows only this ID (native-host.json).
    ...(browser === 'firefox' ? {} : { key: nativeHost.chromiumKey }),
    // Firefox-specific settings - REQUIRED for Firefox Add-ons
    browser_specific_settings: {
      gecko: {
        id: 'fdownly@feguens.com',
        strict_min_version: '109.0',
        // Required since Nov 2025 - declares NO external data collection
        // Extension only communicates with localhost (FDownly desktop app)
        // Cast to any because WXT types haven't been updated for data_collection_permissions
        data_collection_permissions: {
          required: ['none'],
        },
      } as any,
    },
    permissions: [
      'storage',        // Store user preferences (theme, port, disabled sites)
      'downloads',      // Intercept browser downloads to redirect to FDownly
      'contextMenus',   // "Download with FDownly" context menu option
      'notifications',  // Notify when download is added or app not running
      'activeTab',      // Get current tab URL for referrer header
      'clipboardRead',  // Paste URLs from clipboard in popup
      'alarms',         // Periodic reconnection to FDownly desktop app
      'cookies',        // Read browser cookies to pass session auth to downloads
      'webRequest',     // Detect media stream URLs (HLS/DASH/video) loaded by pages
      'nativeMessaging', // Pair with the FDownly app on this computer without a code
    ],
    host_permissions: [
      'http://localhost:*/*',  // Communicate with FDownly desktop app HTTP API
      'ws://localhost:*/*',    // WebSocket connection for real-time download progress
      '<all_urls>',            // Read cookies for any download domain
    ],
    // Extension icons - copied from desktop app by copy-icons script
    icons: {
      16: 'icon/16.png',
      32: 'icon/32.png',
      48: 'icon/48.png',
      128: 'icon/128.png',
    },
    action: {
      default_title: 'FDownly',
      default_icon: {
        16: 'icon/16.png',
        32: 'icon/32.png',
        48: 'icon/48.png',
        128: 'icon/128.png',
      },
      // Firefox only: toolbar glyphs without the tile, matched to the browser theme.
      // "light" is the icon shown on dark themes, "dark" the one shown on light themes.
      ...(browser === 'firefox' && {
        theme_icons: [16, 32].map((size) => ({
          light: `icon/toolbar-dark-${size}.png`,
          dark: `icon/toolbar-light-${size}.png`,
          size,
        })),
      }),
    },
    web_accessible_resources: [
      {
        resources: ['icon/*', 'media-hook.js'],
        matches: ['<all_urls>'],
      },
    ],
  }),
  vite: () => ({
    plugins: [react(), copyIconsPlugin()],
    publicDir: 'public',
    build: {
      target: 'esnext',
    },
  }),
});
