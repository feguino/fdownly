import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { ReactNode } from "react";
import Link from "next/link";
import { createMetadata } from "@/data/seo";
import { getMessages, type Locale } from "@/i18n";

/**
 * The policy shipped inside the desktop app (Help ▸ Privacy Policy) is the
 * single source of truth: the site reads it at build time, so the two never drift.
 */
const policyPath = join(process.cwd(), "..", "desktop", "src", "content", "privacy-policy.md");

export const privacyMetadata = (locale: Locale) => {
  const t = getMessages(locale);
  return createMetadata({ locale, title: t.privacy.title, description: t.privacy.metaDescription, path: "/privacy" });
};

/** Bold, inline code and links: all the inline markdown the policy uses. */
function inline(text: string): ReactNode[] {
  const parts: ReactNode[] = [];
  const pattern = /\*\*(.+?)\*\*|`(.+?)`|\[(.+?)\]\((.+?)\)/g;
  let last = 0;
  for (const match of text.matchAll(pattern)) {
    const index = match.index ?? 0;
    if (index > last) parts.push(text.slice(last, index));
    const key = parts.length;
    if (match[1]) parts.push(<strong key={key} className="font-medium text-foreground">{match[1]}</strong>);
    else if (match[2]) parts.push(<code key={key} className="rounded bg-muted px-1 py-0.5 font-mono text-[0.85em]">{match[2]}</code>);
    else
      parts.push(
        <Link key={key} href={match[4]} target="_blank" rel="noopener" className="text-foreground underline underline-offset-4">
          {match[3]}
        </Link>,
      );
    last = index + match[0].length;
  }
  if (last < text.length) parts.push(text.slice(last));
  return parts;
}

type Block = { kind: "h2" | "p"; text: string } | { kind: "ul"; items: string[] };

/** Headings, paragraphs and bullet lists, the block markdown the policy uses. */
function parse(markdown: string): Block[] {
  const blocks: Block[] = [];
  let paragraph: string[] = [];
  const flush = () => {
    if (paragraph.length) blocks.push({ kind: "p", text: paragraph.join(" ") });
    paragraph = [];
  };
  for (const raw of markdown.split(/\r?\n/)) {
    const line = raw.trim();
    if (!line || line.startsWith("# ")) {
      flush();
    } else if (line.startsWith("## ")) {
      flush();
      blocks.push({ kind: "h2", text: line.slice(3) });
    } else if (line.startsWith("- ")) {
      flush();
      const previous = blocks.at(-1);
      if (previous?.kind === "ul") previous.items.push(line.slice(2));
      else blocks.push({ kind: "ul", items: [line.slice(2)] });
    } else {
      paragraph.push(line);
    }
  }
  flush();
  return blocks;
}

export function PrivacyPage({ locale }: { locale: Locale }) {
  const t = getMessages(locale).privacy;
  const blocks = parse(readFileSync(policyPath, "utf8"));

  return (
    <div className="container mx-auto max-w-3xl px-4 py-16">
      <h1 className="text-3xl font-semibold tracking-tight mb-6">{t.title}</h1>
      {locale !== "en" && (
        <p className="mb-8 rounded-lg bg-muted px-4 py-3 text-sm text-muted-foreground">{t.englishOnly}</p>
      )}
      <div lang="en" dir="ltr" className="text-[0.9375rem] text-muted-foreground leading-relaxed space-y-4 max-w-[70ch]">
        {blocks.map((block, i) => {
          if (block.kind === "h2")
            return (
              <h2 key={i} className="pt-6 text-xl font-semibold text-foreground">
                {block.text}
              </h2>
            );
          if (block.kind === "ul")
            return (
              <ul key={i} className="list-disc ps-5 space-y-2">
                {block.items.map((item, j) => (
                  <li key={j}>{inline(item)}</li>
                ))}
              </ul>
            );
          return <p key={i}>{inline(block.text)}</p>;
        })}
      </div>
    </div>
  );
}
