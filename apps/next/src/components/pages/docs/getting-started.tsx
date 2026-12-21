import { CodeBlock } from "@/components/code-block";
import { Card, CardContent } from "@/components/ui/card";
import { createMetadata } from "@/data/seo";
import type { Locale } from "@/i18n";
import { docsText } from "@/i18n/docs";
import { LocalLink as Link } from "@/components/local-link";

export function gettingStartedDocsMetadata(locale: Locale) {
  const { tx } = docsText(locale);
  return createMetadata({
    locale,
    title: tx("Getting Started"),
    description: tx("Install FDownly and start downloading — getting started guide."),
    path: "/docs",
  });
}

export function GettingStartedDocsPage({ locale }: { locale: Locale }) {
  const { tx, rich } = docsText(locale);

  return (
    <>
      <h1>{tx("Getting Started")}</h1>
      <p>{tx("FDownly is a free, open-source download manager built with Rust. This guide covers installation and basic usage.")}</p>

      <h2>{tx("Install the Desktop App")}</h2>
      <p>{rich("Download the latest release for your operating system from the [download page](/download) or [GitHub Releases](https://github.com/feguino/fdownly/releases/latest).")}</p>

      <CodeBlock id="install-commands" title={tx("Installation")} className="my-4" />

      <h2>{tx("FDownly 1.14.0 · December 21, 2026")}</h2>
      <ul>
        <li>{rich("Choose **+ Add** and paste a file link. Use **Reorder** to move downloads in a manually sorted queue.")}</li>
        <li>{tx("New installs save files in Downloads by default. In List view, click a row to select it. Click the arrow on the right to show or hide details.")}</li>
        <li>{tx("Select a download in Detailed view and pin the right panel to keep its details and activity visible. Drag the divider to resize it.")}</li>
        <li>{tx("Search Settings for a preference. Under Downloads, you can pause transfers on metered networks.")}</li>
        <li>{rich("Removed an entry by mistake? Choose **Undo** within 10 seconds. Deleted files cannot be restored this way.")}</li>
      </ul>

      <h2>{tx("Connect Your Browser")}</h2>
      <p>{rich("Version 1.14.0 includes the extension. Open **Settings → Browser Integration** and follow the [browser setup guide](/docs/extension) to load and pair it.")}</p>

      <h2>{tx("Install the CLI")}</h2>
      <p>{tx("The CLI shares the same core engine as the desktop app. Install it from source:")}</p>

      <CodeBlock id="cli-install" title={tx("Terminal")} className="my-4" />

      <h2>{tx("Quick Start")}</h2>
      <p>{tx("Start a download from the command line:")}</p>

      <CodeBlock id="cli-basic" title={tx("Terminal")} className="my-4" />

      <h2>{tx("Next Steps")}</h2>
      <div className="not-prose grid gap-3 sm:grid-cols-2 mt-4">
        <Link href="/docs/cli">
          <Card className="group hover:border-primary/30 transition-colors h-full">
            <CardContent className="p-4">
              <p className="text-sm font-medium group-hover:text-primary transition-colors">{tx("CLI Reference →")}</p>
              <p className="text-xs text-muted-foreground">{tx("Commands, options, and automation")}</p>
            </CardContent>
          </Card>
        </Link>
        <Link href="/docs/extension">
          <Card className="group hover:border-primary/30 transition-colors h-full">
            <CardContent className="p-4">
              <p className="text-sm font-medium group-hover:text-primary transition-colors">{tx("Browser Extension →")}</p>
              <p className="text-xs text-muted-foreground">{tx("Capture downloads from your browser")}</p>
            </CardContent>
          </Card>
        </Link>
      </div>
    </>
  );
}
