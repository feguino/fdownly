import { cn } from "@/lib/utils";

/* How long each of the eight parts takes to fill, and when it starts: the
   parts run side by side at different speeds, as they do in the app. */
const SEGMENTS = [
  { time: 1.5, delay: 0.25 },
  { time: 1.9, delay: 0.3 },
  { time: 1.3, delay: 0.2 },
  { time: 2.1, delay: 0.35 },
  { time: 1.6, delay: 0.25 },
  { time: 1.8, delay: 0.3 },
  { time: 1.4, delay: 0.4 },
  { time: 2.0, delay: 0.2 },
];

/**
 * The app's Segments bar: a file split into eight parts that download at
 * once, then turn green when the file is complete. Decorative; it plays once.
 */
export function SegmentBar({ className }: { className?: string }) {
  return (
    <div aria-hidden className={cn("grid grid-cols-8 gap-1.5", className)}>
      {SEGMENTS.map((s, i) => (
        <div key={i} className="h-2 overflow-hidden rounded-full bg-track">
          <div
            className="segment-fill h-full w-full rounded-full"
            style={
              {
                "--fill-time": `${s.time}s`,
                "--fill-delay": `${s.delay}s`,
              } as React.CSSProperties
            }
          />
        </div>
      ))}
    </div>
  );
}
