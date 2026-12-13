"use client";

import Link from "next/link";
import type { ComponentProps } from "react";
import { useI18n } from "@/i18n/provider";

/**
 * A `next/link` that keeps the reader's language: in the Spanish docs,
 * href="/docs/cli" goes to /es/docs/cli. Other sites' links are unchanged.
 */
export function LocalLink({ href, ...props }: ComponentProps<typeof Link> & { href: string }) {
  const { href: localize } = useI18n();
  return <Link href={localize(href)} {...props} />;
}
