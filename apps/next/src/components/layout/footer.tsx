"use client";

import Link from "next/link";
import Image from "next/image";
import { Separator } from "@/components/ui/separator";
import { siteConfig, footerLinks } from "@/data/site";
import { useI18n } from "@/i18n/provider";
import type { Messages } from "@/i18n";

type FooterLink = (typeof footerLinks)[keyof typeof footerLinks][number];

function label(t: Messages, link: FooterLink): string {
  if (link.group === "docs") return t.docs.pages[link.key];
  if (link.group === "nav") return t.nav[link.key as keyof Messages["nav"]] as string;
  return t.footer[link.key as keyof Messages["footer"]];
}

export function Footer() {
  const { t, href } = useI18n();
  const columns = [
    { title: t.footer.product, links: footerLinks.product },
    { title: t.footer.documentation, links: footerLinks.docs },
    { title: t.footer.github, links: footerLinks.github },
    { title: t.footer.community, links: footerLinks.community },
  ];

  return (
    <footer className="border-t bg-ground">
      <div className="container mx-auto max-w-6xl px-4 py-12">
        <div className="grid grid-cols-2 gap-8 md:grid-cols-5">
          <div className="col-span-2 md:col-span-1">
            <Link href={href("/")} className="flex items-center gap-2 font-semibold text-base mb-3">
              <Image src="/logo.png" alt="" width={24} height={24} className="rounded-md" />
              <span>{siteConfig.name}</span>
            </Link>
            <p className="text-sm text-muted-foreground leading-relaxed">{t.footer.tagline}</p>
          </div>

          {columns.map((column) => (
            <div key={column.title}>
              <h2 className="font-semibold text-sm mb-3">{column.title}</h2>
              <ul className="space-y-2">
                {column.links.map((link) => {
                  const external = link.href.startsWith("http");
                  return (
                    <li key={link.href + link.key}>
                      <Link
                        href={external ? link.href : href(link.href)}
                        target={external ? "_blank" : undefined}
                        rel={external ? "noopener" : undefined}
                        className="text-sm text-muted-foreground hover:text-foreground transition-colors"
                      >
                        {label(t, link)}
                      </Link>
                    </li>
                  );
                })}
              </ul>
            </div>
          ))}
        </div>

        <Separator className="my-8" />

        <div className="flex flex-col items-center justify-between gap-4 sm:flex-row">
          <p className="text-xs text-muted-foreground">
            {t.footer.license} © {siteConfig.currentYear}{" "}
            <Link href={siteConfig.builtBy.url} target="_blank" rel="noopener" className="hover:text-foreground transition-colors">
              {siteConfig.builtBy.name}
            </Link>
          </p>
          <p className="text-xs text-muted-foreground">{t.footer.builtWith}</p>
        </div>
      </div>
    </footer>
  );
}
