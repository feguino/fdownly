import { AppScreenshot } from "@/components/app-screenshot";
import { getMessages, type Locale } from "@/i18n";

export function ViewsSection({ locale }: { locale: Locale }) {
  const m = getMessages(locale);
  const t = m.home.views;
  return (
    <section className="py-20 md:py-28">
      <div className="container mx-auto grid grid-cols-1 max-w-6xl items-center gap-10 px-4 lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)] lg:gap-14">
        <div>
          <h2 className="text-3xl font-semibold tracking-[-0.02em] text-balance md:text-4xl">
            {t.title}
          </h2>
          <p className="mt-4 text-lg leading-relaxed text-muted-foreground">
            {t.body}
          </p>
          <ul className="mt-8 space-y-4 text-[0.9375rem]">
            <li className="flex gap-3">
              <span aria-hidden className="mt-2 h-1.5 w-6 shrink-0 rounded-full bg-flow" />
              <p>
                <span className="font-medium">{t.amber}</span>
                <span className="text-muted-foreground">{t.amberBody}</span>
              </p>
            </li>
            <li className="flex gap-3">
              <span aria-hidden className="mt-2 h-1.5 w-6 shrink-0 rounded-full bg-success" />
              <p>
                <span className="font-medium">{t.teal}</span>
                <span className="text-muted-foreground">{t.tealBody}</span>
              </p>
            </li>
            <li className="flex gap-3">
              <span aria-hidden className="mt-2 h-1.5 w-6 shrink-0 rounded-full bg-muted-foreground/50" />
              <p>
                <span className="font-medium">{t.grey}</span>
                <span className="text-muted-foreground">{t.greyBody}</span>
              </p>
            </li>
          </ul>
        </div>
        <AppScreenshot
          name="app-list"
          alt={t.screenshotAlt}
          windowTitle={m.common.screenshotTitle}
        />
      </div>
    </section>
  );
}
