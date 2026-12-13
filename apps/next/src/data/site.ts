/**
 * Site-wide configuration — single source of truth.
 */

export const siteConfig = {
  name: "FDownly",
  tagline: "A fast, reliable, open-source download manager.",
  description:
    "Free and open-source download manager built with Rust. Multi-segment parallel downloads, crash-safe SQLite persistence, cross-platform. The modern alternative to IDM.",
  url: "https://fdownly.feguens.com",
  github: {
    repo: "feguino/fdownly",
    url: "https://github.com/feguino/fdownly",
    releases: "https://github.com/feguino/fdownly/releases/latest",
    issues: "https://github.com/feguino/fdownly/issues",
    stars: "https://github.com/feguino/fdownly/stargazers",
  },
  support: {
    kofi: "https://ko-fi.com/feguens",
  },
  firefox: "https://github.com/feguino/fdownly/releases/latest",
  builtBy: {
    name: "feguens.com",
    url: "https://feguens.com",
  },
  license: "MIT",
  currentYear: new Date().getFullYear(),
} as const;

/** Labels come from the `nav` and `footer` messages (src/i18n/messages). */
export const navLinks = [
  { key: "features", href: "/#features" },
  { key: "download", href: "/download" },
  { key: "docs", href: "/docs" },
  { key: "about", href: "/about" },
  { key: "support", href: "/support" },
] as const;

export const footerLinks = {
  product: [
    { key: "home", group: "footer", href: "/" },
    { key: "download", group: "nav", href: "/download" },
    { key: "features", group: "nav", href: "/#features" },
    { key: "about", group: "nav", href: "/about" },
  ],
  docs: [
    { key: "introduction", group: "docs", href: "/docs/introduction" },
    { key: "getting-started", group: "docs", href: "/docs" },
    { key: "cli", group: "docs", href: "/docs/cli" },
    { key: "extension", group: "docs", href: "/docs/extension" },
    { key: "core-engine", group: "docs", href: "/docs/core-engine" },
    { key: "architecture", group: "docs", href: "/docs/architecture" },
    { key: "contributing", group: "docs", href: "/docs/contributing" },
  ],
  github: [
    { key: "repository", group: "footer", href: siteConfig.github.url },
    { key: "releases", group: "footer", href: `${siteConfig.github.url}/releases` },
    { key: "issues", group: "footer", href: siteConfig.github.issues },
    { key: "contributing", group: "footer", href: "/docs/contributing" },
  ],
  community: [
    { key: "support", group: "nav", href: "/support" },
    { key: "kofi", group: "footer", href: siteConfig.support.kofi },
  ],
} as const;
