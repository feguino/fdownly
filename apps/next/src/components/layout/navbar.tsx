"use client";

import { useState } from "react";
import Link from "next/link";
import Image from "next/image";
import { usePathname } from "next/navigation";
import { Button } from "@/components/ui/button";
import { Sheet, SheetContent, SheetTrigger, SheetTitle } from "@/components/ui/sheet";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Separator } from "@/components/ui/separator";
import { ThemeToggle } from "@/components/theme-toggle";
import { LanguageSwitcher } from "@/components/language-switcher";
import { siteConfig, navLinks } from "@/data/site";
import { useI18n } from "@/i18n/provider";
import { IconMenu2, IconBrandGithub, IconDownload } from "@/components/icons";
import { cn } from "@/lib/utils";

/** Compare paths whether or not they end in a slash. */
const samePath = (a: string, b: string) => a.replace(/\/$/, "") === b.replace(/\/$/, "");

export function Navbar() {
  const [open, setOpen] = useState(false);
  const pathname = usePathname() ?? "/";
  const { t, href } = useI18n();

  return (
    <header className="sticky top-0 z-50 w-full border-b bg-background/80 backdrop-blur-md">
      <div className="container mx-auto flex h-14 max-w-6xl items-center justify-between px-4">
        {/* Logo */}
        <Link href={href("/")} className="flex items-center gap-2 font-semibold text-base">
          <Image src="/logo.png" alt="" width={28} height={28} className="rounded-md" />
          <span>{siteConfig.name}</span>
        </Link>

        {/* Desktop Nav */}
        <nav className="hidden md:flex items-center gap-1">
          {navLinks.map((link) => (
            <Button
              key={link.href}
              asChild
              variant="ghost"
              size="sm"
              className={cn(samePath(pathname, href(link.href)) && "bg-accent text-accent-foreground")}
            >
              <Link href={href(link.href)}>{t.nav[link.key]}</Link>
            </Button>
          ))}
        </nav>

        {/* Desktop Right */}
        <div className="hidden md:flex items-center gap-1">
          <LanguageSwitcher />
          <ThemeToggle />
          <Button asChild variant="ghost" size="icon" className="h-8 w-8">
            <Link href={siteConfig.github.url} target="_blank" rel="noopener" aria-label={t.nav.githubLabel}>
              <IconBrandGithub className="h-4 w-4" />
            </Link>
          </Button>
          <Button asChild size="sm" className="ml-1 gap-1.5">
            <Link href={href("/download")}>
              <IconDownload className="h-3.5 w-3.5" />
              {t.nav.download}
            </Link>
          </Button>
        </div>

        {/* Mobile Menu */}
        <div className="flex md:hidden items-center gap-1">
          <LanguageSwitcher />
          <ThemeToggle />
          <Sheet open={open} onOpenChange={setOpen}>
            <SheetTrigger asChild>
              <Button variant="ghost" size="icon" className="h-8 w-8" aria-label={t.nav.menu}>
                <IconMenu2 className="h-4 w-4" />
              </Button>
            </SheetTrigger>
            <SheetContent side="right" className="w-72 p-0">
              <SheetTitle className="sr-only">{t.nav.menu}</SheetTitle>
              <ScrollArea className="h-full">
                <div className="flex flex-col p-6">
                  <Link href={href("/")} className="flex items-center gap-2 font-semibold text-base mb-6" onClick={() => setOpen(false)}>
                    <Image src="/logo.png" alt="" width={24} height={24} className="rounded-md" />
                    <span>{siteConfig.name}</span>
                  </Link>

                  <nav className="flex flex-col gap-1">
                    {navLinks.map((link) => (
                      <Button
                        key={link.href}
                        asChild
                        variant="ghost"
                        className={cn(
                          "w-full justify-start",
                          samePath(pathname, href(link.href)) && "bg-accent text-accent-foreground"
                        )}
                      >
                        <Link href={href(link.href)} onClick={() => setOpen(false)}>
                          {t.nav[link.key]}
                        </Link>
                      </Button>
                    ))}
                  </nav>

                  <Separator className="my-4" />

                  <div className="flex flex-col gap-2">
                    <Button asChild variant="outline" className="w-full gap-2">
                      <Link href={siteConfig.github.url} target="_blank" rel="noopener" onClick={() => setOpen(false)}>
                        <IconBrandGithub className="h-4 w-4" />
                        {t.nav.github}
                      </Link>
                    </Button>
                    <Button asChild className="w-full gap-2">
                      <Link href={href("/download")} onClick={() => setOpen(false)}>
                        <IconDownload className="h-4 w-4" />
                        {t.nav.download}
                      </Link>
                    </Button>
                  </div>
                </div>
              </ScrollArea>
            </SheetContent>
          </Sheet>
        </div>
      </div>
    </header>
  );
}
