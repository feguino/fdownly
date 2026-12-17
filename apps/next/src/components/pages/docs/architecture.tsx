import { Card, CardContent } from "@/components/ui/card";
import { Separator } from "@/components/ui/separator";
import { createMetadata } from "@/data/seo";
import type { Locale } from "@/i18n";
import { docsText } from "@/i18n/docs";
import { LocalLink as Link } from "@/components/local-link";

export function architectureDocsMetadata(locale: Locale) {
  const { tx } = docsText(locale);
  return createMetadata({
    locale,
    title: tx("Architecture"),
    description: tx("FDownly system architecture — Rust core, Tauri desktop, and download engine design."),
    path: "/docs/architecture",
  });
}

export function ArchitectureDocsPage({ locale }: { locale: Locale }) {
  const { tx, rich } = docsText(locale);

  return (
    <>
      <h1>{tx("Architecture")}</h1>
      <p>{tx("FDownly is a monorepo with a shared Rust core library used by both the desktop app and CLI.")}</p>

      <h2>{tx("Project Structure")}</h2>
      <ul>
        <li>{rich("`apps/desktop/` — Tauri + React desktop application")}</li>
        <li>{rich("`apps/cli/` — Command-line interface")}</li>
        <li>{rich("`apps/extension/` — Browser extension (Chrome, Firefox, Edge)")}</li>
        <li>{rich("`crates/fdownly-core/` — Core download engine (Rust)")}</li>
        <li>{rich("`crates/fdownly-types/` — Shared type definitions")}</li>
      </ul>

      <h2>{tx("Technology Stack")}</h2>

      <h3>{tx("Frontend")}</h3>
      <div className="not-prose">
        <div className="grid gap-2 grid-cols-2 sm:grid-cols-3 my-4">
          {[
            { name: "React 19.1.5", desc: tx("UI Framework") },
            { name: "TypeScript", desc: tx("Type Safety") },
            { name: "Tailwind CSS", desc: tx("Styling") },
            { name: "shadcn/ui", desc: tx("Components") },
            { name: "Zustand", desc: tx("State Management") },
            { name: "Framer Motion", desc: tx("Animations") },
          ].map((t) => (
            <Card key={t.name}>
              <CardContent className="p-3">
                <p className="text-xs font-medium">{t.name}</p>
                <p className="text-[11px] text-muted-foreground">{t.desc}</p>
              </CardContent>
            </Card>
          ))}
        </div>
      </div>

      <h3>{tx("Backend (Rust)")}</h3>
      <div className="not-prose">
        <div className="grid gap-2 grid-cols-2 sm:grid-cols-3 my-4">
          {[
            { name: "Tauri v2", desc: tx("Desktop Framework") },
            { name: "tokio", desc: tx("Async Runtime") },
            { name: "reqwest", desc: tx("HTTP Client") },
            { name: "sqlx", desc: tx("Database (SQLite)") },
            { name: "serde", desc: tx("Serialization") },
            { name: "thiserror", desc: tx("Error Handling") },
          ].map((t) => (
            <Card key={t.name}>
              <CardContent className="p-3">
                <p className="text-xs font-medium">{t.name}</p>
                <p className="text-[11px] text-muted-foreground">{t.desc}</p>
              </CardContent>
            </Card>
          ))}
        </div>
      </div>

      <h2>{tx("Download Engine")}</h2>
      <p>{rich("The core download engine (`fdownly-core`) handles all download operations:")}</p>
      <ul>
        <li>{rich("**Multi-segment downloads** — Splits files into configurable parallel segments")}</li>
        <li>{rich("**SQLite persistence** — All progress saved atomically, crash-safe")}</li>
        <li>{rich("**Token bucket rate limiting** — Smooth per-download and per-queue speed control")}</li>
        <li>{rich("**Queue scheduler** — Background scheduler with time-based start/stop")}</li>
        <li>{rich("**Event system** — Real-time progress, status changes via broadcast channels")}</li>
      </ul>

      <h2>{tx("Desktop App Architecture")}</h2>
      <p>{tx("The desktop app uses Tauri v2 as the framework. The React frontend communicates with the Rust backend through Tauri's IPC system (commands and events). Zustand stores manage frontend state and sync with the backend.")}</p>

      <h2>{tx("Browser Extension Architecture")}</h2>
      <p>{tx("The extension runs a background script that intercepts browser downloads. It communicates with the desktop app through a local HTTP/WebSocket server on port 7899. Content scripts handle deep link navigation and page-level interactions.")}</p>

      <Separator className="my-6" />

      <div className="not-prose">
        <Link href="/docs">
          <Card className="group hover:border-primary/30 transition-colors">
            <CardContent className="p-4">
              <p className="text-sm font-medium group-hover:text-primary transition-colors">{tx("← Back to Getting Started")}</p>
            </CardContent>
          </Card>
        </Link>
      </div>
    </>
  );
}
