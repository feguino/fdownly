import { cn } from "@/lib/utils";

interface AppScreenshotProps {
  /** Base name in /public/screenshots: `<name>-light.webp` and `<name>-dark.webp`. */
  name: string;
  alt: string;
  className?: string;
  /** Load it right away (the hero) instead of when it scrolls into view. */
  priority?: boolean;
  /** The window's title, in the page's language. */
  windowTitle?: string;
}

/**
 * A screenshot of the desktop app in a plain window frame. The light or dark
 * screenshot is shown to match the site's theme.
 */
export function AppScreenshot({
  name,
  alt,
  className,
  priority,
  windowTitle = "FDownly – Download Manager",
}: AppScreenshotProps) {
  const loading = priority ? "eager" : "lazy";
  return (
    <figure
      className={cn(
        "overflow-hidden rounded-lg border bg-card shadow-[0_24px_60px_-28px_hsl(208.6_52.5%_15.7%/0.35)] dark:shadow-[0_24px_60px_-28px_hsl(0_0%_0%/0.7)]",
        className
      )}
    >
      <div aria-hidden className="flex h-8 items-center gap-2 border-b bg-background px-3">
        {/* eslint-disable-next-line @next/next/no-img-element */}
        <img src="/icon-64.png" alt="" className="h-4 w-4 rounded-[3px]" />
        <span className="truncate text-xs text-muted-foreground">{windowTitle}</span>
        <span className="ml-auto flex shrink-0 gap-3 text-muted-foreground/70">
          <span className="h-px w-2.5 self-center bg-current" />
          <span className="h-2.5 w-2.5 rounded-[1px] border border-current" />
          <span className="relative h-2.5 w-2.5 before:absolute before:left-1/2 before:top-0 before:h-full before:w-px before:-translate-x-1/2 before:rotate-45 before:bg-current after:absolute after:left-1/2 after:top-0 after:h-full after:w-px after:-translate-x-1/2 after:-rotate-45 after:bg-current" />
        </span>
      </div>
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img
        src={`/screenshots/${name}-light.webp`}
        alt={alt}
        width={2560}
        height={1600}
        loading={loading}
        className="shot-light block h-auto w-full"
      />
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img
        src={`/screenshots/${name}-dark.webp`}
        alt={alt}
        width={2560}
        height={1600}
        loading={loading}
        className="shot-dark block h-auto w-full"
      />
    </figure>
  );
}
