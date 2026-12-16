import Link from "next/link";
import { Button } from "@/components/ui/button";
import { IconBrandGithub, IconDownload } from "@/components/icons";
import { SegmentBar } from "@/components/segment-bar";
import { AppScreenshot } from "@/components/app-screenshot";
import { siteConfig } from "@/data/site";
import { getLatestRelease } from "@/data/downloads";
import { getMessages, localeHref, type Locale } from "@/i18n";

export async function HeroSection({ locale }: { locale: Locale }) {
  const release = await getLatestRelease();
  const t = getMessages(locale);
  const h = t.home.hero;

  return (
    <section className="relative">
      <div className="container mx-auto max-w-6xl px-4 pt-16 md:pt-24">
        <div className="max-w-2xl">
          {(!release || release.version.localeCompare("1.13.0", "en", { numeric: true }) < 0) && (
            <p className="mb-3 text-sm font-medium text-flow-foreground">{t.common.preview}</p>
          )}
          <h1 className="text-4xl font-semibold leading-[1.08] tracking-[-0.025em] text-balance sm:text-5xl md:text-[3.5rem]">
            {h.title}
          </h1>

          <SegmentBar className="mt-8 max-w-md" />

          <p className="mt-8 max-w-xl text-lg leading-relaxed text-muted-foreground">
            {h.body}
          </p>

          <div className="mt-8 flex flex-wrap items-center gap-3">
            <Button asChild size="lg" className="gap-2">
              <Link href={localeHref(locale, "/download")}>
                <IconDownload className="h-4 w-4" />
                {h.download}
              </Link>
            </Button>
            <Button asChild size="lg" variant="outline" className="gap-2">
              <Link href={siteConfig.github.url} target="_blank" rel="noopener">
                <IconBrandGithub className="h-4 w-4" />
                {h.source}
              </Link>
            </Button>
          </div>

          <p className="mt-5 text-sm text-muted-foreground">
            {h.platforms}
            {release && <> {h.version(release.version)}</>}
          </p>
        </div>
      </div>

      {/* The screenshot sits across the edge of the ground band below it. */}
      <div className="relative mt-14 md:mt-20">
        <div aria-hidden className="absolute inset-x-0 bottom-0 top-1/3 bg-ground" />
        <div className="container relative mx-auto max-w-6xl px-4">
          <AppScreenshot
            name="app-detailed"
            alt={h.screenshotAlt}
            windowTitle={t.common.screenshotTitle}
            priority
          />
        </div>
      </div>
    </section>
  );
}
