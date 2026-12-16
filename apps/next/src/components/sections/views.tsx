import { IconDownload, IconCheck, IconPlayerPause, IconAlertTriangle, IconClock } from "@/components/icons";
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
          <ul className="mt-6 flex flex-wrap gap-2">
            {[
              { label: t.downloading, Icon: IconDownload, tone: "bg-flow/10 text-flow-foreground" },
              { label: t.completed, Icon: IconCheck, tone: "bg-success/10 text-success" },
              { label: t.paused, Icon: IconPlayerPause, tone: "bg-amber-500/10 text-amber-800 dark:text-amber-300" },
              { label: t.failed, Icon: IconAlertTriangle, tone: "bg-red-500/10 text-red-800 dark:text-red-300" },
              { label: t.queued, Icon: IconClock, tone: "bg-muted text-muted-foreground" },
            ].map(({ label, Icon, tone }) => (
              <li key={label} className={`inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-sm font-medium ${tone}`}>
                <Icon aria-hidden className="size-4" />
                {label}
              </li>
            ))}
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
