# AI Guidelines for FDownly

Guidelines for AI-assisted development on this project.

## Project Overview

FDownly is a cross-platform download manager:
- **Frontend:** React 19.1.5 + TypeScript + Tailwind + shadcn/ui + Zustand
- **Backend:** Tauri v2 + Rust + SQLite (sqlx) + librqbit for torrents
- **Core:** `fdownly-core` crate (shared between desktop and CLI)

## Key Architecture Points

### Data Storage
- **SQLite is the single source of truth** for downloads, segments, and settings
- Queues use JSON files
- Passwords go to the OS credential store (`secrets.rs`), never to logs or backups; the UI shows an archive password only when the user asks
- Frontend syncs with backend on startup via `get_settings()` command

### State Flow
```
User Action → Zustand Store → Tauri Command → FDownlyCore → SQLite
                                    ↓
                              Tauri Event → Zustand Store → UI Update
```

### File Organization
```
apps/desktop/src/           # React frontend
apps/desktop/src-tauri/src/ # Tauri/Rust backend
crates/fdownly-core/src/      # Core engine (shared)
crates/fdownly-types/src/     # Shared types
```

## Code Standards

### TypeScript
- Strict mode, no `any`
- One component per file
- Use existing shadcn/ui components
- Icons come only from `components/ui/icons.tsx`
- Colours come from the theme variables; queue and category colours go through `lib/app-colors.ts`
- Interface text uses `t()`, with the key added to all six languages (`pnpm check:locales`)

### Rust
- Use `thiserror` for errors
- No `.unwrap()` in production code
- Async with tokio

### General
- Files under 300 lines
- Events over polling
- Memoize expensive operations

## Important Files

| File | Purpose |
|------|---------|
| `commands.rs` | Tauri commands (frontend ↔ backend) |
| `fdownly-core/src/lib.rs` | Core API |
| `persistence.rs`, `*_store.rs` | SQLite operations |
| `torrent.rs` | BitTorrent |
| `archive/` | Archive extraction |
| `lib/app-actions.ts` | Commands shared by menu, toolbar and shortcuts |
| `stores/*.ts` | Zustand stores |

## Common Tasks

### Adding a Tauri Command
1. Add function in `commands.rs`
2. Register in `lib.rs`
3. Call from frontend with `invoke()`

### Adding a Setting
1. Add field to `Settings` struct in `fdownly-types`
2. Add its column in `persistence.rs`: the `CREATE TABLE` and an `ALTER TABLE` for existing databases
3. Add to settings dialog UI

### Modifying Download Logic
1. Core logic in `fdownly-core/src/engine/`
2. Add a case to the engine tests (`engine_tests.rs`, with the local `test_server.rs`)
3. Run `cargo test -p fdownly-core -p fdownly-cli`, then try it in the desktop app

## Don'ts

- Don't poll for updates (use Tauri events)
- Don't store settings in JSON (use SQLite)
- Don't put business logic in React components
- Don't use inline styles (use Tailwind)
