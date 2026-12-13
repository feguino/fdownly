import { getFeatures } from "@/data/features";
import { getMessages, type Locale } from "@/i18n";
import { cn } from "@/lib/utils";

export function FeaturesSection({ locale }: { locale: Locale }) {
  const t = getMessages(locale).home.features;
  const features = getFeatures(locale);
  return (
    <section id="features" className="bg-ground pb-20 pt-16 md:pb-28 md:pt-24">
      <div className="container mx-auto max-w-6xl px-4">
        <div className="max-w-2xl">
          <h2 className="text-3xl font-semibold tracking-[-0.02em] text-balance md:text-4xl">
            {t.title}
          </h2>
          <p className="mt-4 text-lg leading-relaxed text-muted-foreground">
            {t.body}
          </p>
        </div>

        <ul className="mt-12 grid gap-x-12 sm:grid-cols-2">
          {features.map((feature) => (
            <li key={feature.title} className="flex gap-4 border-t py-6">
              <div
                className={cn(
                  "flex h-10 w-10 shrink-0 items-center justify-center rounded-lg",
                  `tile-${feature.tone}`
                )}
              >
                <feature.icon className="h-5 w-5" />
              </div>
              <div>
                <h3 className="font-semibold">{feature.title}</h3>
                <p className="mt-1 max-w-[46ch] text-[0.9375rem] leading-relaxed text-muted-foreground">
                  {feature.description}
                </p>
              </div>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
