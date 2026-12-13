# FDownly Vision

**Mission:** a free, modern download manager that makes paid ones unnecessary.

## Goals

1. **Fast** — a Rust engine with several connections per file
2. **Reliable** — progress survives crashes, and files are checked
3. **Simple first** — a plain list for everyday use, detail when you want it
4. **Cross-platform** — Windows, macOS, Linux
5. **Open** — MIT licensed, community-driven

## Why?

Established download managers are often paid, tied to one system, or look dated.
FDownly is free, works everywhere and has a modern interface.

## Roadmap

### Done
- Multi-segment downloads, pause and resume, checksums
- Queues with schedules, priorities, manual order and speed limits
- Packages, categories and the Link Collector
- Several mirrors per file, and Metalink
- BitTorrent: magnet links and `.torrent` files
- Archive extraction, with saved passwords
- Browser extension (Chrome, Edge, Brave, Firefox) with pairing
- Power actions after downloads finish
- Command-line tool (see [CLI.md](CLI.md))
- Six interface languages
- Microsoft Store package (built, not yet published)

### Planned
- First release from this repository
- A new name and look of its own (see [REBRANDING.md](REBRANDING.md))
- Plugin system (see the [design proposal](PLUGIN_SYSTEM.md))

### Later
- Android and iOS apps to control FDownly remotely
