import Link from "next/link";
import { IconBook, IconChevronRight, IconGitPullRequest, IconTerminal2 } from "@/components/icons";
import { getMessages, localeHref, type Locale } from "@/i18n";

export function DocsPreviewSection({ locale }: { locale: Locale }) {
  const t = getMessages(locale).home.docs;
  const guides = [
    { href: "/docs", icon: IconBook, title: t.gettingStarted, description: t.gettingStartedBody },
    { href: "/docs/cli", icon: IconTerminal2, title: t.cli, description: t.cliBody },
    { href: "/docs/contributing", icon: IconGitPullRequest, title: t.contributing, description: t.contributingBody },
  ];

  return (
    <section className="py-20 md:py-28">
      <div className="container mx-auto max-w-6xl px-4">
        <h2 className="text-3xl font-semibold tracking-[-0.02em] md:text-4xl">{t.title}</h2>
        <ul className="mt-10 grid border-t sm:grid-cols-3 sm:divide-x">
          {guides.map((g) => (
            <li key={g.href} className="border-b sm:border-b-0">
              <Link
                href={localeHref(locale, g.href)}
                className="group flex h-full gap-4 py-6 transition-colors hover:bg-selected sm:flex-col sm:px-6 sm:first:pl-0"
              >
                <g.icon className="h-6 w-6 shrink-0 text-muted-foreground transition-colors group-hover:text-foreground" />
                <span>
                  <span className="flex items-center gap-1 font-semibold">
                    {g.title}
                    <IconChevronRight className="h-4 w-4 text-muted-foreground transition-transform group-hover:translate-x-0.5" />
                  </span>
                  <span className="mt-1 block text-[0.9375rem] text-muted-foreground">
                    {g.description}
                  </span>
                </span>
              </Link>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
