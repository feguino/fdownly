"use client";

import { usePathname } from "next/navigation";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { IconCheck, IconWorldWww } from "@/components/icons";
import { localeHref, localeNames, locales, splitLocale } from "@/i18n";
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
          <IconWorldWww className="h-4 w-4" />
          <span className="uppercase">{locale}</span>
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="min-w-36">
        {locales.map((l) => (
          <DropdownMenuItem key={l} asChild>
            {/* A full page load: the static export can't switch languages client-side. */}
            <a href={localeHref(l, path)} lang={l} hrefLang={l} className="justify-between">
              {localeNames[l]}
              {l === locale && <IconCheck className="h-4 w-4" />}
            </a>
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
