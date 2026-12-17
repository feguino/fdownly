import Link from "next/link";
import { notFound } from "next/navigation";
import { Card, CardContent } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { CodeBlock } from "@/components/code-block";
import { IconArrowLeft } from "@/components/icons";
import { createMetadata } from "@/data/seo";
import { getBlogPost, getBlogPosts } from "@/data/blog";
import { siteConfig } from "@/data/site";
import { getMessages, localeHref, localeTags, type Locale } from "@/i18n";

function formatDate(date: string, locale: Locale) {
  return new Date(date).toLocaleDateString(localeTags[locale], { dateStyle: "long", timeZone: "UTC" });
}

export const blogMetadata = (locale: Locale) => {
  const t = getMessages(locale).blog;
  return createMetadata({ locale, title: t.title, description: t.metaDescription, path: "/blog" });
};

export function BlogIndexPage({ locale }: { locale: Locale }) {
  const t = getMessages(locale).blog;
  const posts = getBlogPosts();

  return (
    <div className="container mx-auto max-w-4xl px-4 py-16">
      <div className="text-center mb-12">
        <h1 className="text-3xl font-semibold tracking-tight">{t.title}</h1>
        <p className="mt-2 text-muted-foreground">{t.body}</p>
      </div>

      <div className="space-y-4">
        {posts.map((post) => {
          const text = t.posts[post.slug as keyof typeof t.posts];
          return (
            <Link key={post.slug} href={localeHref(locale, `/blog/${post.slug}`)} className="block">
              <Card className="transition-colors hover:bg-selected">
                <CardContent className="p-5">
                  <h2 className="font-semibold">{text.title}</h2>
                  <p className="mt-1 text-sm text-muted-foreground">{text.description}</p>
                  <div className="mt-3 flex flex-wrap items-center gap-2">
                    <span className="text-xs text-muted-foreground">{formatDate(post.publishedAt, locale)}</span>
                    {post.tags.map((tag) => (
                      <Badge key={tag} variant="secondary" className="text-[10px]">
                        {t.tags[tag] ?? tag}
                      </Badge>
                    ))}
                  </div>
                </CardContent>
              </Card>
            </Link>
          );
        })}
      </div>
    </div>
  );
}

export const introducingFDownlyMetadata = (locale: Locale) => {
  const post = getMessages(locale).blog.posts["introducing-fdownly"];
  return createMetadata({ locale, title: post.title, description: post.description, path: "/blog/introducing-fdownly" });
};

export function IntroducingFDownlyPage({ locale }: { locale: Locale }) {
  const post = getBlogPost("introducing-fdownly");
  if (!post) notFound();
  const m = getMessages(locale);
  const t = m.blog;
  const p = t.posts["introducing-fdownly"];
  const link = "text-foreground underline underline-offset-4 hover:text-muted-foreground";

  return (
    <div className="container mx-auto max-w-3xl px-4 py-16">
      <Button asChild variant="ghost" size="sm" className="gap-1.5 mb-6 -ml-2 text-muted-foreground">
        <Link href={localeHref(locale, "/blog")}>
          <IconArrowLeft className="h-3.5 w-3.5" />
          {t.back}
        </Link>
      </Button>

      <article>
        <header className="mb-8">
          <h1 className="text-3xl font-semibold tracking-tight">{p.title}</h1>
          <p className="mt-3 text-sm text-muted-foreground">
            {p.author}, {formatDate(post.publishedAt, locale)}
          </p>
          <div className="mt-2 flex gap-1.5">
            {post.tags.map((tag) => (
              <Badge key={tag} variant="secondary" className="text-[10px]">
                {t.tags[tag] ?? tag}
              </Badge>
            ))}
          </div>
        </header>

        <div className="max-w-[70ch] text-[0.9375rem] leading-relaxed text-muted-foreground [&>h2]:mb-3 [&>h2]:mt-8 [&>h2]:text-xl [&>h2]:font-semibold [&>h2]:text-foreground [&>p]:mb-4">
          <p>{p.intro}</p>

          <h2>{p.rustTitle}</h2>
          <p>{p.rust}</p>

          <h2>{p.crashTitle}</h2>
          <p>{p.crash}</p>

          <h2>{p.tryTitle}</h2>
          <p>
            {p.tryBefore}
            <Link href={localeHref(locale, "/download")} className={link}>
              {p.tryLink}
            </Link>
            {p.tryAfter}
          </p>

          <CodeBlock id="cli-install" title={m.common.terminal} className="my-4" />

          <p>
            {p.endBefore}
            <Link href={siteConfig.github.url} target="_blank" rel="noopener" className={link}>
              {p.endLink}
            </Link>
            {p.endAfter}
          </p>
        </div>
      </article>
    </div>
  );
}
