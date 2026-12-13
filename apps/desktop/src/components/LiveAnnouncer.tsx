import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { registerAnnouncer } from "@/lib/announce";

/** Visually hidden polite live region fed by `announce()` (design.md §15). */
export function LiveAnnouncer() {
  const { t } = useTranslation();
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    registerAnnouncer(ref.current, (n) => t("activity.burst", { count: n }));
    return () => registerAnnouncer(null);
  }, [t]);
  return <div ref={ref} role="status" aria-live="polite" aria-atomic="true" className="sr-only" />;
}
