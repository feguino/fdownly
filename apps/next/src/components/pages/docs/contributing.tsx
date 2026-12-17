import { Card, CardContent } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Separator } from "@/components/ui/separator";
import { CodeBlock } from "@/components/code-block";
import { createMetadata } from "@/data/seo";
import type { Locale } from "@/i18n";
import { docsText } from "@/i18n/docs";
import { siteConfig } from "@/data/site";
import { LocalLink as Link } from "@/components/local-link";
import {
  IconGitBranch,
  IconGitPullRequest,
  IconBug,
  IconBulb,
  IconCode,
  IconTerminal2,
  IconBrandRust,
  IconBrandReact,
  IconFolders,
  IconCheck,
  IconHeart,
} from "@/components/icons";

export function contributingDocsMetadata(locale: Locale) {
  const { tx } = docsText(locale);
  return createMetadata({
    locale,
    title: tx("Contributing"),
    description: tx("How to contribute to FDownly — setup, code style, and pull request guidelines."),
    path: "/docs/contributing",
  });
}

export function ContributingDocsPage({ locale }: { locale: Locale }) {
  const { tx } = docsText(locale);

  return (
    <>
      <div className="not-prose mb-8">
        <Badge variant="outline" className="mb-3 gap-1.5">
          <IconHeart className="h-3 w-3" />
          {tx("Contributing")}
        </Badge>
        <h1 className="text-2xl font-bold tracking-tight">{tx("Contributing to FDownly")}</h1>
        <p className="mt-2 text-sm text-muted-foreground max-w-2xl">{tx("We welcome contributions of all kinds — bug fixes, features, docs, and ideas. Here's how to get started.")}</p>
      </div>

      {/* Prerequisites */}
      <h2>{tx("Prerequisites")}</h2>
      <div className="not-prose my-4">
        <div className="grid gap-2 sm:grid-cols-3">
          {[
            { icon: IconCode, name: "Node.js", version: "v24+" },
            { icon: IconBrandRust, name: "Rust", version: "1.95+" },
            { icon: IconFolders, name: "pnpm", version: "v9+" },
          ].map((p) => (
            <Card key={p.name}>
              <CardContent className="flex items-center gap-3 p-4">
                <p.icon className="h-5 w-5 text-primary shrink-0" />
                <div>
                  <p className="text-sm font-medium">{p.name}</p>
                  <p className="text-xs text-muted-foreground font-mono">{p.version}</p>
                </div>
              </CardContent>
            </Card>
          ))}
        </div>
      </div>

      {/* Quick Start */}
      <h2>{tx("Quick Start")}</h2>
      <CodeBlock id="cli-install" title={tx("Setup")} className="my-4" />

      {/* Project Structure */}
      <h2>{tx("Project Structure")}</h2>
      <div className="not-prose my-4">
        <div className="space-y-2">
          {[
            { path: "apps/desktop/", desc: tx("Tauri + React desktop application"), icon: IconBrandReact },
            { path: "apps/cli/", desc: tx("CLI application (Rust)"), icon: IconTerminal2 },
            { path: "apps/extension/", desc: tx("Browser extension (WXT)"), icon: IconCode },
            { path: "crates/fdownly-core/", desc: tx("Core download engine (Rust)"), icon: IconBrandRust },
            { path: "crates/fdownly-types/", desc: tx("Shared type definitions"), icon: IconFolders },
          ].map((item) => (
            <div key={item.path} className="flex items-start gap-3 rounded-lg border p-3">
              <item.icon className="h-4 w-4 text-primary shrink-0 mt-0.5" />
              <div>
                <code className="text-xs font-mono font-medium">{item.path}</code>
                <p className="text-xs text-muted-foreground mt-0.5">{item.desc}</p>
              </div>
            </div>
          ))}
        </div>
      </div>

      {/* Development commands */}
      <h2>{tx("Development")}</h2>

      <h3>{tx("Desktop App")}</h3>
      <div className="not-prose my-4 space-y-2">
        {[
          { cmd: "pnpm tauri dev", desc: tx("Development mode with hot reload") },
          { cmd: "pnpm tauri build", desc: tx("Build for production") },
        ].map((c) => (
          <div key={c.cmd} className="flex items-center justify-between gap-3 rounded-lg border p-3">
            <code className="text-xs font-mono">{c.cmd}</code>
            <span className="text-xs text-muted-foreground shrink-0">{c.desc}</span>
          </div>
        ))}
      </div>

      <h3>CLI</h3>
      <div className="not-prose my-4 space-y-2">
        {[
          { cmd: "cargo run -p fdownly-cli -- --help", desc: tx("Run CLI in dev") },
          { cmd: "cargo build -p fdownly-cli --release", desc: tx("Build release binary") },
        ].map((c) => (
          <div key={c.cmd} className="flex items-center justify-between gap-3 rounded-lg border p-3">
            <code className="text-xs font-mono">{c.cmd}</code>
            <span className="text-xs text-muted-foreground shrink-0">{c.desc}</span>
          </div>
        ))}
      </div>

      <h3>{tx("Browser Extension")}</h3>
      <div className="not-prose my-4 space-y-2">
        {[
          { cmd: "pnpm --filter @fdownly/extension dev", desc: tx("Chrome dev mode") },
          { cmd: "pnpm --filter @fdownly/extension dev:firefox", desc: tx("Firefox dev mode") },
          { cmd: "pnpm --filter @fdownly/extension build:chrome", desc: tx("Build for Chrome") },
        ].map((c) => (
          <div key={c.cmd} className="flex items-center justify-between gap-3 rounded-lg border p-3">
            <code className="text-xs font-mono">{c.cmd}</code>
            <span className="text-xs text-muted-foreground shrink-0">{c.desc}</span>
          </div>
        ))}
      </div>

      {/* Code Style */}
      <h2>{tx("Code Style")}</h2>
      <div className="not-prose my-4">
        <div className="grid gap-3 sm:grid-cols-2">
          <Card>
            <CardContent className="p-4">
              <div className="flex items-center gap-2 mb-3">
                <IconBrandReact className="h-4 w-4 text-primary" />
                <p className="text-sm font-medium">TypeScript / React</p>
              </div>
              <ul className="space-y-1.5">
                {[
                  tx("Strict mode enabled, avoid any types"),
                  tx("One component per file"),
                  tx("Functional components with hooks"),
                  tx("Prefer named exports"),
                ].map((r) => (
                  <li key={r} className="flex items-start gap-2 text-xs text-muted-foreground">
                    <IconCheck className="h-3 w-3 text-primary shrink-0 mt-0.5" />
                    {r}
                  </li>
                ))}
              </ul>
            </CardContent>
          </Card>
          <Card>
            <CardContent className="p-4">
              <div className="flex items-center gap-2 mb-3">
                <IconBrandRust className="h-4 w-4 text-primary" />
                <p className="text-sm font-medium">Rust</p>
              </div>
              <ul className="space-y-1.5">
                {[
                  tx("Follow standard clippy lints"),
                  tx("Keep functions focused and small"),
                  tx("Document public APIs"),
                  tx("Files under 300 lines when possible"),
                ].map((r) => (
                  <li key={r} className="flex items-start gap-2 text-xs text-muted-foreground">
                    <IconCheck className="h-3 w-3 text-primary shrink-0 mt-0.5" />
                    {r}
                  </li>
                ))}
              </ul>
            </CardContent>
          </Card>
        </div>
      </div>

      {/* Workflow */}
      <h2>{tx("Submitting Changes")}</h2>

      <h3>{tx("Bug Fixes")}</h3>
      <div className="not-prose my-4 space-y-2">
        {[
          { step: 1, text: tx("Check if an issue already exists"), icon: IconBug },
          { step: 2, text: tx("Fork the repo and create a branch: fix/issue-description"), icon: IconGitBranch },
          { step: 3, text: tx("Make your changes and test thoroughly"), icon: IconCode },
          { step: 4, text: tx("Submit a pull request"), icon: IconGitPullRequest },
        ].map((s) => (
          <div key={s.step} className="flex items-start gap-3 rounded-lg border p-3">
            <div className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-primary/10">
              <s.icon className="h-3.5 w-3.5 text-primary" />
            </div>
            <p className="text-sm text-muted-foreground mt-0.5">{s.text}</p>
          </div>
        ))}
      </div>

      <h3>{tx("New Features")}</h3>
      <div className="not-prose my-4 space-y-2">
        {[
          { step: 1, text: tx("Open an issue to discuss the feature first"), icon: IconBulb },
          { step: 2, text: tx("Wait for feedback from maintainers"), icon: IconCheck },
          { step: 3, text: tx("Fork and create a branch: feature/feature-name"), icon: IconGitBranch },
          { step: 4, text: tx("Implement, test, and submit a PR"), icon: IconGitPullRequest },
        ].map((s) => (
          <div key={s.step} className="flex items-start gap-3 rounded-lg border p-3">
            <div className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-primary/10">
              <s.icon className="h-3.5 w-3.5 text-primary" />
            </div>
            <p className="text-sm text-muted-foreground mt-0.5">{s.text}</p>
          </div>
        ))}
      </div>

      {/* PR Guidelines */}
      <h2>{tx("Pull Request Guidelines")}</h2>
      <div className="not-prose my-4">
        <div className="space-y-2">
          {[
            tx("Keep PRs focused on a single change"),
            tx("Update documentation if needed"),
            tx("Ensure all tests pass"),
            tx("Follow the existing code style"),
            tx("Write a clear PR description"),
          ].map((g) => (
            <div key={g} className="flex items-start gap-3 rounded-lg border p-3">
              <IconCheck className="h-4 w-4 text-primary shrink-0 mt-0.5" />
              <p className="text-sm text-muted-foreground">{g}</p>
            </div>
          ))}
        </div>
      </div>

      {/* Testing */}
      <h2>{tx("Testing")}</h2>
      <div className="not-prose my-4 space-y-2">
        {[
          { cmd: "cargo test", desc: tx("Run Rust tests") },
          { cmd: "cd apps/desktop && pnpm tsc --noEmit", desc: tx("Type check frontend") },
        ].map((c) => (
          <div key={c.cmd} className="flex items-center justify-between gap-3 rounded-lg border p-3">
            <code className="text-xs font-mono">{c.cmd}</code>
            <span className="text-xs text-muted-foreground shrink-0">{c.desc}</span>
          </div>
        ))}
      </div>

      <Separator className="my-6" />

      {/* Links */}
      <div className="not-prose grid gap-3 sm:grid-cols-2">
        <Link href={siteConfig.github.issues} target="_blank" rel="noopener">
          <Card className="group hover:border-primary/30 transition-colors h-full">
            <CardContent className="flex items-center gap-3 p-4">
              <IconBug className="h-5 w-5 text-muted-foreground group-hover:text-primary transition-colors" />
              <div>
                <p className="text-sm font-medium group-hover:text-primary transition-colors">{tx("Report a Bug")}</p>
                <p className="text-xs text-muted-foreground">{tx("Open a GitHub issue")}</p>
              </div>
            </CardContent>
          </Card>
        </Link>
        <Link href={siteConfig.github.url} target="_blank" rel="noopener">
          <Card className="group hover:border-primary/30 transition-colors h-full">
            <CardContent className="flex items-center gap-3 p-4">
              <IconGitBranch className="h-5 w-5 text-muted-foreground group-hover:text-primary transition-colors" />
              <div>
                <p className="text-sm font-medium group-hover:text-primary transition-colors">{tx("Fork on GitHub")}</p>
                <p className="text-xs text-muted-foreground">{tx("Start contributing")}</p>
              </div>
            </CardContent>
          </Card>
        </Link>
      </div>
    </>
  );
}
