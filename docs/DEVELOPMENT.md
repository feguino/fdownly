# Development Guide

## Prerequisites

- [Node.js](https://nodejs.org/) 24+ (`.node-version` sets it for version managers and CI)
- [Rust](https://rustup.rs/) 1.95+
- [pnpm](https://pnpm.io/) 9+
- The [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system

## Setup

```bash
git clone https://github.com/feguino/fdownly.git
cd fdownly
pnpm install
```

## Running

Run these from the repository root:

```bash
# Desktop app, with hot reload
pnpm tauri dev

# Interface only, in a browser at http://localhost:1420
# (no engine: downloads do not run)
pnpm --filter @fdownly/desktop dev

# CLI
cargo run -p fdownly-cli -- --help

# Browser extension
pnpm ext:dev            # Chrome
pnpm ext:dev:firefox    # Firefox

# Installers, in target/release/bundle
pnpm tauri build
```

> The development build uses the same data folder as an installed FDownly
> (`com.feguens.fdownly`). On Windows you can keep them apart by putting a file named
> `portable.flag` next to the program in `target/debug`: its data then lives in
> `target/debug/data`.

## Project Structure

```
fdownly/
├── apps/
│   ├── desktop/          # Tauri + React app
│   │   ├── src/          # React frontend
│   │   └── src-tauri/    # Rust backend
│   ├── cli/              # Command-line tool
│   ├── extension/        # Browser extension (WXT)
│   └── next/             # Website
├── crates/
│   ├── fdownly-core/       # Engine: downloads, torrents, archives, queues
│   └── fdownly-types/      # Shared types
├── design/               # Interface specification
├── docs/                 # Documentation
└── scripts/              # Version, translation and packaging scripts
```

## Tech Stack

**Frontend:** React 19.1.5, TypeScript, Tailwind CSS, shadcn/ui, Zustand, Hugeicons

**Backend:** Tauri v2, Rust, tokio, reqwest, librqbit, SQLite (sqlx)

## Code Style

- TypeScript: strict mode, no `any`
- Rust: standard clippy lints
- Files under 300 lines preferred
- One component per file
- Interface text goes in the translation files, never in the components

## Checks

```bash
# Rust tests
cargo test -p fdownly-core -p fdownly-types -p fdownly-cli

# Types and lint of the desktop frontend
cd apps/desktop
pnpm exec tsc --noEmit -p .
pnpm lint        # some older files still report errors
cd ../..

# Extension tests
pnpm --filter @fdownly/extension test

# Every language has every text
pnpm check:locales

# All version numbers match
pnpm check:version
```

On GitHub, every pull request runs the translation check. The version check
runs when a release is built.

## Submitting Changes

See the [Contributing Guide](../CONTRIBUTING.md).

## Docs

- [Architecture](ARCHITECTURE.md) — System design
- [Core Engine](CORE.md) — Downloads, torrents, archives and queues
- [Mirrors](multi-mirror.md) — Downloading from several servers
- [CLI](CLI.md) — Command-line tool
- [Extension](EXTENSION.md) — Browser extension
- [Translating](TRANSLATING.md) — Adding and updating languages
- [Release](RELEASE.md) and [Microsoft Store](MICROSOFT_STORE.md) — Publishing
- [AI Guidelines](AI_GUIDELINES.md) — For AI-assisted development
