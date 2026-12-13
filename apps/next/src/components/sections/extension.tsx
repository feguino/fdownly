import Link from "next/link";
import { Button } from "@/components/ui/button";
import { IconBrandChrome, IconBrandEdge, IconBrandFirefox } from "@/components/icons";
import { siteConfig } from "@/data/site";
import { getMessages, localeHref, type Locale } from "@/i18n";

const browsers = [
  { name: "Chrome", icon: IconBrandChrome },
  { name: "Edge", icon: IconBrandEdge },
  { name: "Firefox", icon: IconBrandFirefox },
];

export function ExtensionSection({ locale }: { locale: Locale }) {
  const t = getMessages(locale).home.extension;
  return (
    <section className="py-20 md:py-28">
      <div className="container mx-auto max-w-6xl px-4">
        <div className="max-w-2xl">
          <h2 className="text-3xl font-semibold tracking-[-0.02em] text-balance md:text-4xl">
            {t.title}
          </h2>
          <p className="mt-4 text-lg leading-relaxed text-muted-foreground">
            {t.body}
          </p>
        </div>

        <ul className="mt-10 flex flex-wrap gap-x-10 gap-y-4">
          {browsers.map((b) => (
            <li key={b.name} className="flex items-center gap-3 text-[0.9375rem] font-medium">
              <b.icon className="h-7 w-7 text-muted-foreground" />
              {b.name}
            </li>
          ))}
        </ul>

        <div className="mt-10 flex flex-wrap gap-3">
          <Button asChild variant="outline">
            <Link href={localeHref(locale, "/docs/extension")}>{t.setup}</Link>
          </Button>
          <Button asChild variant="ghost">
            <Link href={siteConfig.firefox} target="_blank" rel="noopener">
              {t.firefox}
            </Link>
          </Button>
        </div>
      </div>
    </section>
  );
}
