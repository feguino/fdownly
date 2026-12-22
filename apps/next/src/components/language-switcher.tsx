"use client";

import { usePathname } from "next/navigation";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import Image from "next/image";
import { IconCheck } from "@/components/icons";
import { localeFlags, localeHref, localeNames, locales, splitLocale } from "@/i18n";
import { useI18n } from "@/i18n/provider";
import { cn } from "@/lib/utils";

/** Switches the page to another language, staying on the same page. */
export function LanguageSwitcher({ className }: { className?: string }) {
  const { locale, t } = useI18n();
  const { path } = splitLocale(usePathname() ?? "/");

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="ghost" size="sm" className={cn("gap-1.5 px-2", className)} aria-label={t.nav.language}>
          <Image src={`/flags/${localeFlags[locale]}.svg`} alt="" width={20} height={14} unoptimized className="h-3.5 w-5 rounded-sm ring-1 ring-border" />
          <span className="uppercase">{locale}</span>
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="min-w-48">
        {locales.map((l) => (
          <DropdownMenuItem key={l} asChild>
            {/* A full page load: the static export can't switch languages client-side. */}
            <a href={localeHref(l, path)} lang={l} hrefLang={l} className="flex items-center gap-2">
              <Image src={`/flags/${localeFlags[l]}.svg`} alt="" width={20} height={14} unoptimized className="h-3.5 w-5 rounded-sm ring-1 ring-border" />
              <bdi className="flex-1">{localeNames[l]}</bdi>
              {l === locale && <IconCheck className="h-4 w-4" />}
            </a>
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
