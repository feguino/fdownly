import Link from "next/link";
import { Button } from "@/components/ui/button";
import { CodeBlock } from "@/components/code-block";
import { getMessages, localeHref, type Locale } from "@/i18n";

export function CliSection({ locale }: { locale: Locale }) {
  const m = getMessages(locale);
  const t = m.home.cli;
  return (
    <section className="border-t bg-ground py-20 md:py-28">
      <div className="container mx-auto grid grid-cols-1 max-w-6xl items-center gap-10 px-4 lg:grid-cols-2 lg:gap-14">
        <div>
          <h2 className="text-3xl font-semibold tracking-[-0.02em] text-balance md:text-4xl">
            {t.title}
          </h2>
          <p className="mt-4 text-lg leading-relaxed text-muted-foreground">
            {t.before}
            <code className="rounded bg-background px-1.5 py-0.5 font-mono text-[0.875em]">fdownly</code>
            {t.after}
          </p>
          <Button asChild variant="outline" className="mt-8">
            <Link href={localeHref(locale, "/docs/cli")}>{t.guide}</Link>
          </Button>
        </div>
        <CodeBlock id="cli-basic" title={m.common.terminal} />
      </div>
    </section>
  );
}
