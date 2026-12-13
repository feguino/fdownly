/**
 * Download utilities — fetch latest release info from GitHub API.
 * Reusable across download page, hero section, and OS-specific pages.
 */

import { siteConfig } from "./site";
import type { Messages } from "@/i18n";

export interface ReleaseAsset {
  name: string;
  url: string;
  size: number;
  downloadCount: number;
}

export interface ReleaseInfo {
  version: string;
  publishedAt: string;
  assets: ReleaseAsset[];
}

export interface PlatformDownload {
  label: string;
  fileName: string;
  fileType: string;
  asset?: ReleaseAsset;
}

export interface PlatformGroup {
  platform: string;
  icon: string;
  downloads: PlatformDownload[];
  /** A command to run after installing, shown with `noteLabel` above it. */
  note?: string;
  noteLabel?: string;
}

/**
 * Fetch latest release from GitHub API.
 * Read once while the site is built: rebuild the site after a release.
 */
export async function getLatestRelease(): Promise<ReleaseInfo | null> {
  try {
    const res = await fetch(
      `https://api.github.com/repos/${siteConfig.github.repo}/releases/latest`,
      {
        headers: {
          Accept: "application/vnd.github.v3+json",
          ...(process.env.GITHUB_TOKEN
            ? { Authorization: `Bearer ${process.env.GITHUB_TOKEN}` }
            : {}),
        },
      }
    );

    if (!res.ok) return null;

    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    const data: any = await res.json();

    return {
      version: data.tag_name?.replace(/^v/, "") || data.name || "unknown",
      publishedAt: data.published_at,
      assets: (data.assets || []).map((a: Record<string, unknown>) => ({
        name: a.name as string,
        url: a.browser_download_url as string,
        size: a.size as number,
        downloadCount: a.download_count as number,
      })),
    };
  } catch {
    return null;
  }
}

/**
 * Match assets to platform groups for display.
 */
export function getPlatformGroups(
  release: ReleaseInfo | null,
  t: Messages["downloads"]
): PlatformGroup[] {
  const findAsset = (pattern: RegExp) =>
    release?.assets.find((a) => pattern.test(a.name));

  return [
    {
      platform: "Windows",
      icon: "windows",
      downloads: [
        {
          label: t.installer,
          fileType: ".msi",
          fileName: "FDownly_x64_en-US.msi",
          asset: findAsset(/\.msi$/i),
        },
        {
          label: t.setup,
          fileType: ".exe",
          fileName: "FDownly_x64-setup.exe",
          asset: findAsset(/setup\.exe$/i),
        },
      ],
    },
    {
      platform: "macOS",
      icon: "apple",
      downloads: [
        {
          label: t.appleSilicon,
          fileType: ".dmg",
          fileName: "FDownly_aarch64.dmg",
          asset: findAsset(/aarch64\.dmg$/i),
        },
        {
          label: t.intel,
          fileType: ".dmg",
          fileName: "FDownly_x64.dmg",
          asset: findAsset(/amd64\.dmg|x64\.dmg/i) || findAsset(/(?<!aarch64)\.dmg$/i),
        },
      ],
      note: "xattr -cr /Applications/FDownly.app",
      noteLabel: t.macNote,
    },
    {
      platform: "Linux",
      icon: "linux",
      downloads: [
        {
          label: t.deb,
          fileType: ".deb",
          fileName: "FDownly_amd64.deb",
          asset: findAsset(/\.deb$/i),
        },
        {
          label: t.rpm,
          fileType: ".rpm",
          fileName: "FDownly.x86_64.rpm",
          asset: findAsset(/\.rpm$/i),
        },
        {
          label: t.appImage,
          fileType: ".AppImage",
          fileName: "FDownly_amd64.AppImage",
          asset: findAsset(/\.AppImage$/i),
        },
      ],
    },
  ];
}

export function getExtensionDownloads(release: ReleaseInfo | null) {
  const findAsset = (pattern: RegExp) =>
    release?.assets.find((a) => pattern.test(a.name));

  return [
    {
      browser: "Chrome / Edge / Brave",
      asset: findAsset(/chrome.*\.zip$/i),
      storeUrl: undefined,
    },
    {
      browser: "Firefox",
      asset: findAsset(/firefox.*\.zip$/i),
      storeUrl: siteConfig.firefox,
    },
  ];
}

export function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const k = 1024;
  const sizes = ["B", "KB", "MB", "GB"];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return `${(bytes / Math.pow(k, i)).toFixed(1)} ${sizes[i]}`;
}
