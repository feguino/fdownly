import Link from "next/link";
import Image from "next/image";
import { Card, CardContent } from "@/components/ui/card";
import { Separator } from "@/components/ui/separator";
import { IconBrandGithub, IconCode, IconLicense } from "@/components/icons";
import { createMetadata } from "@/data/seo";
import { siteConfig } from "@/data/site";
import { getMessages, localeHref, type Locale, type Messages } from "@/i18n";

export const aboutMetadata = (locale: Locale) => {
  const t = getMessages(locale);
  return createMetadata({ locale, title: t.nav.about, description: t.about.metaDescription, path: "/about" });
};

const techStack: { name: string; key: keyof Messages["about"]["stack"] }[] = [
  { name: "Rust", key: "rust" },
  { name: "Tauri v2", key: "tauri" },
  { name: "React 19.1.5", key: "react" },
  { name: "TypeScript", key: "typescript" },
  { name: "SQLite", key: "sqlite" },
  { name: "Tailwind CSS", key: "tailwind" },
];

export function AboutPage({ locale }: { locale: Locale }) {
  const m = getMessages(locale);
  const t = m.about;

  return (
    <div className="container mx-auto max-w-4xl px-4 py-16">
      <div className="text-center mb-12">
        <Image src="/logo.png" alt="" width={64} height={64} className="mx-auto rounded-xl mb-4" />
        <h1 className="text-3xl font-semibold tracking-tight">{t.title}</h1>
        <p className="mt-3 text-muted-foreground max-w-lg mx-auto">{m.meta.description}</p>
      </div>

      <section className="mb-12">
        <h2 className="text-xl font-semibold mb-4">{t.whyTitle}</h2>
        <div className="text-[0.9375rem] text-muted-foreground space-y-3 leading-relaxed max-w-[70ch]">
          <p>{t.why1}</p>
          <p>{t.why2}</p>
        </div>
      </section>

      <Separator className="my-8" />

      <section className="mb-12">
        <h2 className="text-xl font-semibold mb-4">{t.stackTitle}</h2>
        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {techStack.map((tech) => (
            <Card key={tech.name}>
              <CardContent className="p-4">
                <p className="text-sm font-medium">{tech.name}</p>
                <p className="text-sm text-muted-foreground">{t.stack[tech.key]}</p>
              </CardContent>
            </Card>
          ))}
        </div>
      </section>

      <Separator className="my-8" />

      <section className="mb-12">
        <h2 className="text-xl font-semibold mb-4">{t.linksTitle}</h2>
        <div className="grid gap-3 sm:grid-cols-2">
          <Link href={siteConfig.github.url} target="_blank" rel="noopener">
            <Card className="group h-full transition-colors hover:bg-selected">
              <CardContent className="flex items-center gap-3 p-4">
                <IconBrandGithub className="h-5 w-5 text-muted-foreground" />
                <div>
                  <p className="text-sm font-medium">{t.repo}</p>
                  <p className="text-sm text-muted-foreground">{t.repoBody}</p>
                </div>
              </CardContent>
            </Card>
          </Link>
          <Link href={localeHref(locale, "/docs")}>
            <Card className="group h-full transition-colors hover:bg-selected">
              <CardContent className="flex items-center gap-3 p-4">
                <IconCode className="h-5 w-5 text-muted-foreground" />
                <div>
                  <p className="text-sm font-medium">{t.docs}</p>
                  <p className="text-sm text-muted-foreground">{t.docsBody}</p>
                </div>
              </CardContent>
            </Card>
          </Link>
        </div>
      </section>

      <Card className="bg-muted">
        <CardContent className="flex items-center gap-3 p-4">
          <IconLicense className="h-5 w-5 text-muted-foreground" />
          <div>
            <p className="text-sm font-medium">{t.licenseTitle}</p>
            <p className="text-sm text-muted-foreground">
              {t.licenseBody}{" "}
              <Link href={siteConfig.builtBy.url} target="_blank" rel="noopener" className="text-foreground underline-offset-4 hover:underline">
                {siteConfig.builtBy.name}
              </Link>
              .
            </p>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
