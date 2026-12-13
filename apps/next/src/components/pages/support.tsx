import Link from "next/link";
import { Card, CardContent } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { Separator } from "@/components/ui/separator";
import {
  IconCoffee,
  IconGitPullRequest,
  IconHeart,
  IconShare,
  IconStar,
} from "@/components/icons";
import { createMetadata } from "@/data/seo";
import { siteConfig } from "@/data/site";
import { getMessages, type Locale, type Messages } from "@/i18n";

export const supportMetadata = (locale: Locale) => {
  const t = getMessages(locale);
  return createMetadata({ locale, title: t.nav.support, description: t.supportPage.metaDescription, path: "/support" });
};

const supportOptions: {
  key: keyof Messages["supportPage"]["options"];
  icon: typeof IconHeart;
  href: string;
}[] = [
  { key: "kofi", icon: IconCoffee, href: siteConfig.support.kofi },
  { key: "star", icon: IconStar, href: siteConfig.github.stars },
  { key: "share", icon: IconShare, href: siteConfig.github.url },
  { key: "contribute", icon: IconGitPullRequest, href: `${siteConfig.github.url}/blob/main/CONTRIBUTING.md` },
];

export function SupportPage({ locale }: { locale: Locale }) {
  const t = getMessages(locale).supportPage;

  return (
    <div className="container mx-auto max-w-4xl px-4 py-16">
      <div className="text-center mb-12">
        <div className="flex items-center justify-center mb-4">
          <div className="flex h-14 w-14 items-center justify-center rounded-full tile-red">
            <IconHeart className="h-7 w-7" />
          </div>
        </div>
        <h1 className="text-3xl font-semibold tracking-tight">{t.title}</h1>
        <p className="mt-3 text-muted-foreground max-w-md mx-auto">{t.body}</p>
      </div>

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
        {supportOptions.map((option) => {
          const text = t.options[option.key];
          return (
            <Card key={option.key}>
              <CardContent className="flex flex-col h-full p-5">
                <div className="flex h-10 w-10 items-center justify-center rounded-lg tile-slate mb-3">
                  <option.icon className="h-5 w-5" />
                </div>
                <h2 className="font-semibold text-sm">{text.title}</h2>
                <p className="mt-1.5 text-sm text-muted-foreground leading-relaxed flex-1">{text.body}</p>
                <Button asChild variant="outline" size="sm" className="mt-4 w-full">
                  <Link href={option.href} target="_blank" rel="noopener">
                    {text.cta}
                  </Link>
                </Button>
              </CardContent>
            </Card>
          );
        })}
      </div>

      <Separator className="my-12" />

      <p className="text-center text-sm text-muted-foreground">{t.thanks}</p>
    </div>
  );
}
