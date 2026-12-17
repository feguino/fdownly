import { CodeBlock } from "@/components/code-block";
import { Card, CardContent } from "@/components/ui/card";
import { createMetadata } from "@/data/seo";
import { LocalLink as Link } from "@/components/local-link";

export const metadata = createMetadata({
  title: "Getting Started",
  description: "Install FDownly and start downloading — getting started guide.",
  path: "/docs",
});

export default function DocsGettingStarted() {
  return (
    <>
      <h1>Getting Started</h1>
      <p>
        FDownly is a free, open-source download manager built with Rust. This guide
        covers installation and basic usage.
      </p>

      <h2>Install the Desktop App</h2>
      <p>
        Download the latest release for your operating system from the{" "}
        <Link href="/download" className="text-primary hover:underline">download page</Link> or{" "}
        <Link href="https://github.com/feguino/fdownly/releases/latest" target="_blank" rel="noopener" className="text-primary hover:underline">
          GitHub Releases
        </Link>.
      </p>

      <CodeBlock id="install-commands" title="Installation" className="my-4" />

      <h2>FDownly 1.13.0 &middot; December 16, 2026</h2>
      <ul>
        <li>Choose <strong>+ Add</strong> and paste a file link. Use <strong>Reorder</strong> to move downloads in a manually sorted queue.</li>
        <li>Select a download in Detailed view and pin the right panel to keep its details and activity visible. Drag the divider to resize it.</li>
        <li>Search Settings for a preference. Under Downloads, you can pause transfers on metered networks.</li>
        <li>Removed an entry by mistake? Choose <strong>Undo</strong> within 10 seconds. Deleted files cannot be restored this way.</li>
      </ul>

      <h2>Connect Your Browser</h2>
      <p>
        Version 1.13.0 includes the extension. Open <strong>Settings → Browser Integration</strong> and
        follow the <Link href="/docs/extension" className="underline">browser setup guide</Link> to load and pair it.
      </p>

      <h2>Install the CLI</h2>
      <p>
        The CLI shares the same core engine as the desktop app. Install it from source:
      </p>

      <CodeBlock id="cli-install" title="Terminal" className="my-4" />

      <h2>Quick Start</h2>
      <p>Start a download from the command line:</p>

      <CodeBlock id="cli-basic" title="Terminal" className="my-4" />

      <h2>Next Steps</h2>
      <div className="not-prose grid gap-3 sm:grid-cols-2 mt-4">
        <Link href="/docs/cli">
          <Card className="group hover:border-primary/30 transition-colors h-full">
            <CardContent className="p-4">
              <p className="text-sm font-medium group-hover:text-primary transition-colors">CLI Reference →</p>
              <p className="text-xs text-muted-foreground">Commands, options, and automation</p>
            </CardContent>
          </Card>
        </Link>
        <Link href="/docs/extension">
          <Card className="group hover:border-primary/30 transition-colors h-full">
            <CardContent className="p-4">
              <p className="text-sm font-medium group-hover:text-primary transition-colors">Browser Extension →</p>
              <p className="text-xs text-muted-foreground">Capture downloads from your browser</p>
            </CardContent>
          </Card>
        </Link>
      </div>
    </>
  );
}
