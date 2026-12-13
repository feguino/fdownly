import Link from "next/link";
import { Button } from "@/components/ui/button";
import { IconBrandGithub, IconHeart } from "@/components/icons";
import { siteConfig } from "@/data/site";
import { getMessages, localeHref, type Locale } from "@/i18n";

export function SupportCta({ locale }: { locale: Locale }) {
  const t = getMessages(locale).home.support;
  return (
    <section className="border-t py-20 md:py-24">
      <div className="container mx-auto flex max-w-6xl flex-col gap-8 px-4 md:flex-row md:items-end md:justify-between">
        <div className="max-w-xl">
          <h2 className="text-2xl font-semibold tracking-[-0.02em] md:text-3xl">
            {t.title}
          </h2>
          <p className="mt-3 text-lg leading-relaxed text-muted-foreground">
            {t.body}
          </p>
        </div>
        <div className="flex flex-wrap gap-3">
          <Button asChild className="gap-2">
            <Link href={localeHref(locale, "/support")}>
              <IconHeart className="h-4 w-4" />
              {t.support}
            </Link>
          </Button>
          <Button asChild variant="outline" className="gap-2">
            <Link href={siteConfig.github.stars} target="_blank" rel="noopener">
              <IconBrandGithub className="h-4 w-4" />
              {t.star}
            </Link>
          </Button>
        </div>
      </div>
    </section>
  );
}
