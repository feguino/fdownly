import type { Locale } from "./config";
import { en, type Messages } from "./messages/en";
import { es } from "./messages/es";
import { ptBR } from "./messages/pt-BR";
import { de } from "./messages/de";
import { hi } from "./messages/hi";
import { id } from "./messages/id";
import { ar } from "./messages/ar";
import { fr } from "./messages/fr";

export type { Messages } from "./messages/en";
export * from "./config";

const messages: Record<Locale, Messages> = { en, es, fr, "pt-BR": ptBR, de, hi, id, ar };

/** The site's text in one language. */
export function getMessages(locale: Locale): Messages {
  return messages[locale];
}
