import { CodeBlock } from "@/components/code-block";
import { Card, CardContent } from "@/components/ui/card";
import { Separator } from "@/components/ui/separator";
import { createMetadata } from "@/data/seo";
import type { Locale } from "@/i18n";
import { docsText } from "@/i18n/docs";
import { LocalLink as Link } from "@/components/local-link";

export function cliDocsMetadata(locale: Locale) {
  const { tx } = docsText(locale);
  return createMetadata({
    locale,
    title: tx("CLI Documentation"),
    description: tx("FDownly CLI — full command-line reference for automation and scripting."),
    path: "/docs/cli",
  });
}

export function CliDocsPage({ locale }: { locale: Locale }) {
  const { tx, rich } = docsText(locale);

  return (
    <>
      <h1>{tx("CLI Reference")}</h1>
      <p>{rich("The `fdownly` CLI provides full command-line access to FDownly's download engine. It shares the same core library (`fdownly-core`) as the desktop app.")}</p>

      <h2>{tx("Installation")}</h2>
      <CodeBlock id="cli-install" title={tx("Install")} className="my-4" />

      <h2>{tx("Basic Usage")}</h2>
      <CodeBlock id="cli-basic" title={tx("Terminal")} className="my-4" />

      <h2>{tx("Advanced Usage")}</h2>
      <p>{tx("Queue management, batch imports, and URL probing:")}</p>
      <CodeBlock id="cli-advanced" title={tx("Terminal")} className="my-4" />

      <h2>{tx("Download Management")}</h2>
      <ul>
        <li>{rich("`fdownly add <URL>` — Add a new download")}</li>
        <li>{rich("`fdownly list` — List all downloads")}</li>
        <li>{rich("`fdownly info <ID>` — Show download details")}</li>
        <li>{rich("`fdownly pause <ID>` — Pause a download")}</li>
        <li>{rich("`fdownly resume <ID>` — Resume a download")}</li>
        <li>{rich("`fdownly cancel <ID>` — Cancel a download")}</li>
        <li>{rich("`fdownly delete <ID>` — Delete a download")}</li>
      </ul>

      <h2>{tx("Options")}</h2>
      <ul>
        <li>{rich("`-o, --output <PATH>` — Save location")}</li>
        <li>{rich("`-q, --queue <QUEUE_ID>` — Add to specific queue")}</li>
        <li>{rich("`-s, --segments <N>` — Number of parallel segments")}</li>
        <li>{rich("`-n, --now` — Start immediately")}</li>
        <li>{rich("`--with-file` — Delete downloaded file when deleting")}</li>
      </ul>

      <h2>{tx("Queue Commands")}</h2>
      <ul>
        <li>{rich("`fdownly queue list` — List all queues")}</li>
        <li>{rich("`fdownly queue create <NAME>` — Create a queue")}</li>
        <li>{rich("`fdownly queue delete <ID>` — Delete a queue")}</li>
        <li>{rich("`fdownly queue start <ID>` — Start a queue")}</li>
        <li>{rich("`fdownly queue stop <ID>` — Stop a queue")}</li>
      </ul>

      <Separator className="my-6" />

      <div className="not-prose">
        <Link href="/docs/extension">
          <Card className="group hover:border-primary/30 transition-colors">
            <CardContent className="p-4">
              <p className="text-sm font-medium group-hover:text-primary transition-colors">{tx("Next: Browser Extension →")}</p>
              <p className="text-xs text-muted-foreground">{tx("Capture downloads from your browser")}</p>
            </CardContent>
          </Card>
        </Link>
      </div>
    </>
  );
}
