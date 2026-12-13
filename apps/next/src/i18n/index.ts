import type { Locale } from "./config";
import { en, type Messages } from "./messages/en";
import { es } from "./messages/es";
import { fr } from "./messages/fr";

export type { Messages } from "./messages/en";
export * from "./config";

const messages: Record<Locale, Messages> = { en, es, fr };

/** The site's text in one language. */
export function getMessages(locale: Locale): Messages {
  return messages[locale];
}
