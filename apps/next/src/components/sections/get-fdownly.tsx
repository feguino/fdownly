import { DownloadSection } from "@/components/download-section";
import { getLatestRelease } from "@/data/downloads";
import { getMessages, type Locale } from "@/i18n";

export async function GetFDownlySection({ locale }: { locale: Locale }) {
  const release = await getLatestRelease();
  const t = getMessages(locale).home.get;

  return (
    <section id="download" className="border-t bg-ground py-20 md:py-28">
      <div className="container mx-auto grid grid-cols-1 max-w-6xl gap-10 px-4 lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)] lg:gap-14">
        <div>
          <h2 className="text-3xl font-semibold tracking-[-0.02em] text-balance md:text-4xl">
            {t.title}
          </h2>
          <p className="mt-4 text-lg leading-relaxed text-muted-foreground">
            {t.body}
          </p>
        </div>
        <DownloadSection release={release} compact />
      </div>
    </section>
  );
}
