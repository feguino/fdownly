import type { ReactNode } from 'react';

/** A settings section: a titled card on the page's ground, as in the app's Settings. */
export function Card({ title, description, children }: { title: string; description?: string; children: ReactNode }) {
  return (
    <section className="rounded-xl border bg-card px-4 pt-4 pb-1">
      <h2 className="font-semibold">{title}</h2>
      {description && <p className="mt-1 max-w-[62ch] text-[13px] leading-relaxed text-muted-foreground">{description}</p>}
      <div className="mt-1 divide-y">{children}</div>
    </section>
  );
}
