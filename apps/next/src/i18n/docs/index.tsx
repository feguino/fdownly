import { Fragment, type ReactNode } from "react";
import { LocalLink } from "@/components/local-link";
import type { Locale } from "../config";
import { es } from "./es";
import { ru } from "./ru";
import { fa } from "./fa";
import { zhCN } from "./zh-CN";
import { ptBR } from "./pt-BR";
import { de } from "./de";
import { hi } from "./hi";
import { id } from "./id";
import { ar } from "./ar";
import { fr } from "./fr";

/**
 * The docs' text. Pages are written in English and look up each text's
 * translation by the English itself. A text that is new or has changed does
 * not compile until every translated catalog has it.
 */
export type DocsText = keyof typeof es;

const translations: Record<Exclude<Locale, "en">, Record<DocsText, string>> = { es, fr, ru, fa, "zh-CN": zhCN, "pt-BR": ptBR, de, hi, id, ar };

/** `code`, **bold** and [links](/docs/cli). */
const markup = /(`[^`]+`|\*\*[^*]+\*\*|\[[^\]]+\]\([^)]+\))/;

function format(text: string): ReactNode {
  return text.split(markup).map((part, i) => {
    if (i % 2 === 0) return <Fragment key={i}>{part}</Fragment>;
    if (part.startsWith("`")) return <code key={i}>{part.slice(1, -1)}</code>;
    if (part.startsWith("**")) return <strong key={i}>{part.slice(2, -2)}</strong>;
    const [label, href] = part.slice(1, -1).split("](");
    const external = href.startsWith("http") ? { target: "_blank", rel: "noopener" } : {};
    return (
      <LocalLink key={i} href={href} className="underline" {...external}>
        {label}
      </LocalLink>
    );
  });
}

/** Docs text in one language: `tx` is plain, `rich` reads the markup above. */
export function docsText(locale: Locale) {
  const tx = (text: DocsText): string => locale === "en" ? text : translations[locale][text];
  return { tx, rich: (text: DocsText) => format(tx(text)) };
}
