/**
 * The website's English text. All translated catalogs must have
 * the same keys: TypeScript reports any that are missing.
 *
 * Terms follow the desktop app's own translations
 * (apps/desktop/src/i18n/locales), so the site and the app say the same thing.
 */
export const en = {
  meta: {
    homeTitle: "FDownly: free, open-source download manager",
    description:
      "Free and open-source download manager built with Rust. Splits each file into parallel parts, resumes after a crash, and runs on Windows, macOS and Linux.",
    keywords: [
      "download manager",
      "open source download manager",
      "free download manager",
      "IDM alternative",
      "download manager for Windows",
      "download manager for Mac",
      "download manager for Linux",
      "multi-segment download",
    ],
  },
  nav: {
    features: "Features",
    download: "Download",
    docs: "Docs",
    about: "About",
    support: "Support",
    menu: "Menu",
    github: "GitHub",
    githubLabel: "FDownly on GitHub",
    toggleTheme: "Switch between light and dark",
    language: "Language",
  },
  footer: {
    tagline: "Free and open-source download manager built with Rust, for Windows, macOS and Linux.",
    product: "Product",
    documentation: "Documentation",
    github: "GitHub",
    community: "Community",
    home: "Home",
    repository: "Repository",
    releases: "Releases",
    issues: "Issues",
    contributing: "Contributing",
    kofi: "Ko-fi",
    privacy: "Privacy Policy",
    license: "MIT License",
    builtWith: "Made by the FDownly community",
  },
  common: {
    copy: "Copy",
    copied: "Copied",
    loading: "Loading…",
    terminal: "Terminal",
    screenshotTitle: "FDownly – Download Manager",
  },
  home: {
    hero: {
      title: "A download manager that finishes what it starts.",
      body:
        "FDownly downloads large files in up to 32 parts at once. If you go offline, active downloads pause and resume when you reconnect.",
      download: "Download FDownly",
      source: "Source on GitHub",
      platforms: "Free and open source for Windows, macOS and Linux.",
      version: (version: string) => `Version ${version}.`,
      screenshotAlt: "Detailed view with download queues on the left and, in the inspector on the right, the selected Ubuntu download’s speed over the last minute and its eight segments.",
    },
    features: {
      title: "Made for big files and connections that drop",
      body: "Written in Rust and built on Tauri, so it starts fast and stays light while it works. No account, no subscription.",
      items: {
        segments: {
          title: "Multi-segment downloads",
          body: "Each file is split into as many as 32 parts that download side by side, so a download can use your whole connection.",
        },
        resume: {
          title: "Recovery after interruptions",
          body: "When your connection returns, only interrupted downloads resume. After a crash or restart, you can resume from saved progress.",
        },
        bandwidth: {
          title: "Bandwidth controls",
          body: "Limit speed for 15, 30 or 60 minutes during a call. FDownly restores your usual limit afterward. Data Saver can pause downloads on detected metered connections.",
        },
        organize: {
          title: "Reorder and undo",
          body: "Use Reorder to move files in a queue. Removed the wrong entries? Undo restores them for ten seconds. Deleting files from disk is permanent.",
        },
        schedules: {
          title: "Schedules",
          body: "Give a queue start and stop times and the days it runs. When it finishes, FDownly can run a command or shut the computer down.",
        },
        queues: {
          title: "Queues and categories",
          body: "Sort downloads into queues with their own speed limits and number of downloads at once. Categories file them by type.",
        },
        signIns: {
          title: "Site sign-ins",
          body: "Save a user name and password for a site, and FDownly uses it for every download from that site.",
        },
        views: {
          title: "List and detailed views",
          body: "Switch between cards and a sortable table. Pin the inspector to keep transfer details and an activity timeline within reach.",
        },
        cli: {
          title: "Command line",
          body: "The fdownly command uses the same download engine as the app, for scripts and automation.",
        },
        extension: {
          title: "Browser extension",
          body: "Send downloads from Chrome, Edge or Firefox to FDownly, one link at a time or every link on a page.",
        },
      },
    },
    views: {
      title: "See which downloads need attention",
      body: "Pause a transfer, retry a failed file or open a completed download right from its card. Switch to Detailed view to compare speeds and time remaining.",
      downloading: "Downloading",
      completed: "Completed",
      paused: "Paused",
      failed: "Failed",
      queued: "Queued",
      screenshotAlt: "List view with blue progress bars, an amber paused transfer, completed files and a Retry button for a failed archive.",
    },
    cli: {
      title: "Script your downloads from the command line",
      before: "The ",
      after:
        " command uses the same engine as the app. Add, pause and resume downloads, manage queues, and use it in your own scripts.",
      guide: "Read the CLI guide",
    },
    extension: {
      title: "Send downloads straight from your browser",
      body: "FDownly 1.14.0 includes the browser extension. Load it once in your browser to pair it with the app. Send individual links, collect links from a page or renew a supported expired link from the original tab.",
      setup: "Set up the extension",
    },
    get: {
      title: "Get FDownly",
      body: "Pick your system. The installers come straight from the latest release on GitHub.",
    },
    docs: {
      title: "Documentation",
      gettingStarted: "Getting started",
      gettingStartedBody: "Install FDownly and add your first download.",
      cli: "Command line",
      cliBody: "Every fdownly command, with examples.",
      contributing: "Contributing",
      contributingBody: "Build FDownly from source and send a change.",
    },
    support: {
      title: "FDownly is free and open source",
      body: "A star, a bug report, a fix or a small donation all help keep it that way.",
      support: "Support the project",
      star: "Star on GitHub",
    },
  },
  downloads: {
    version: "Version",
    released: (date: string) => `, released ${date}`,
    installer: "Installer (.msi)",
    setup: "Setup (.exe)",
    appleSilicon: "Apple Silicon (.dmg)",
    intel: "Intel (.dmg)",
    deb: "Debian and Ubuntu (.deb)",
    rpm: "Fedora and RHEL (.rpm)",
    appImage: "AppImage",
    macNote: "After installing, run this so macOS lets FDownly open:",
    copyCommand: "Copy command",
    notInRelease: "Not in the latest release. See all releases on GitHub.",
    download: "Download",
    browserExtension: "Browser extension",
    bundledExtension: "In 1.14.0, open Settings → Browser Integration to set up the bundled extension. Separate ZIP downloads are optional.",
  },
  downloadPage: {
    metaTitle: "Download",
    metaDescription: "Download FDownly for Windows, macOS and Linux. A free, open-source download manager.",
    title: "Download FDownly",
    body: "For Windows, macOS and Linux",
    installCommands: "Install from the terminal",
    cliFromSource: "Install the command line from source",
  },
  osPages: {
    metaTitle: (os: string) => `Download FDownly for ${os}`,
    metaDescription: (os: string) =>
      `Download FDownly, the free, open-source download manager for ${os}. Parallel downloads that resume after a crash.`,
    windows: {
      title: "FDownly for Windows",
      body: "As an MSI installer or a setup program",
      noteTitle: "If Windows shows a warning",
      note: "FDownly is not code-signed yet, so Windows SmartScreen may warn you the first time. Select “More info”, then “Run anyway”.",
    },
    mac: {
      title: "FDownly for macOS",
      body: "For Macs with Apple silicon (M1 and later) or Intel",
      afterTitle: "After installing",
      quarantineTitle: "Remove the quarantine",
      quarantine:
        "FDownly is not signed with an Apple Developer certificate yet. Run the xattr command above so macOS lets it open.",
      gatekeeperTitle: "Or allow it in Settings",
      gatekeeper: "Open System Settings, then Privacy & Security, and select “Open Anyway”.",
    },
    linux: {
      title: "FDownly for Linux",
      body: "As a .deb, an .rpm or an AppImage",
      terminal: "Install from the terminal",
    },
  },
  privacy: {
    title: "Privacy Policy",
    metaDescription: "What FDownly stores on your computer, which connections it makes, and how torrents share your IP address. No accounts, analytics or telemetry.",
    englishOnly: "This policy is published in English.",
  },
  about: {
    metaDescription: "About FDownly, a free, open-source download manager built with Rust.",
    title: "About FDownly",
    whyTitle: "Why FDownly",
    why1:
      "Most download managers cost money, run only on Windows, or have not changed their look in twenty years. FDownly is free, open source and runs on Windows, macOS and Linux.",
    why2:
      "Its engine is written in Rust. It splits files into parts that download in parallel, saves progress to a SQLite database so nothing is lost in a crash, and shows it all in an interface built with Tauri and React.",
    stackTitle: "Built with",
    stack: {
      rust: "Download engine and command line",
      tauri: "Desktop app",
      react: "Interface",
      typescript: "Interface code",
      sqlite: "Saved downloads and progress",
      tailwind: "Styles",
    },
    linksTitle: "Links",
    repo: "GitHub repository",
    repoBody: "Source code, issues and releases",
    docs: "Documentation",
    docsBody: "Guides, command line and architecture",
    licenseTitle: "MIT License",
    licenseBody: "Free to use, change and share. Made by",
  },
  supportPage: {
    metaDescription: "Help keep FDownly, a free and open-source download manager, going.",
    title: "Support FDownly",
    body: "FDownly is free, open source and made by a small team. Your support keeps it going.",
    thanks: "Every bit of help counts. Thank you.",
    options: {
      kofi: { title: "Ko-fi", body: "A quick way to say thanks.", cta: "Support on Ko-fi" },
      star: { title: "Star the repository", body: "Stars help other people find FDownly. It takes one click.", cta: "Star on GitHub" },
      share: { title: "Tell people about it", body: "Tell a friend, share it online or write about FDownly.", cta: "Open the repository" },
      contribute: { title: "Contribute", body: "Fix a bug, add a feature or improve the docs.", cta: "Read the contributing guide" },
    },
  },
  blog: {
    metaDescription: "FDownly news, guides and announcements.",
    title: "Blog",
    body: "News, guides and announcements",
    back: "Back to the blog",
    tags: { announcement: "announcement", "open-source": "open source" } as Record<string, string>,
    posts: {
      "introducing-fdownly": {
        title: "Introducing FDownly",
        description: "Why we built a modern, open-source download manager.",
        author: "The FDownly team",
        intro:
          "Download managers have been around for decades. IDM is the one most people know, but it costs more than $25, runs only on Windows, and its interface has hardly changed since the early 2000s. We wanted something better.",
        rustTitle: "Built with Rust",
        rust:
          "FDownly's download engine is written in Rust, which gives it native speed without the weight of Electron. Tauri keeps the desktop app light: the whole program is under 10 MB.",
        crashTitle: "Safe from crashes",
        crash:
          "The progress of every download is saved to SQLite as it happens. If FDownly crashes, the power goes out or the network drops, your downloads carry on from the exact byte where they stopped. No broken files, no starting over.",
        tryTitle: "Try it",
        tryBefore: "FDownly runs on Windows, macOS and Linux. Get it from the ",
        tryLink: "download page",
        tryAfter: ", or install the command line from source:",
        endBefore: "We are just getting started. Star the ",
        endLink: "GitHub repository",
        endAfter: " and join us.",
      },
    },
  },
  docs: {
    navTitle: "Documentation",
    openNav: "Open the documentation menu",
    categories: {
      Overview: "Overview",
      Tools: "Tools",
      Technical: "Technical",
      Community: "Community",
    } as Record<string, string>,
    pages: {
      introduction: "Introduction",
      "getting-started": "Getting started",
      cli: "Command line",
      extension: "Browser extension",
      "core-engine": "Download engine",
      architecture: "Architecture",
      contributing: "Contributing",
    } as Record<string, string>,
  },
};

export type Messages = typeof en;
