import { Card, CardContent } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { Separator } from "@/components/ui/separator";
import { createMetadata } from "@/data/seo";
import type { Locale } from "@/i18n";
import { docsText } from "@/i18n/docs";
import { LocalLink as Link } from "@/components/local-link";
import {
  IconBrandRust,
  IconDatabase,
  IconRefresh,
  IconClock,
  IconGauge,
  IconArrowsSplit,
  IconShieldCheck,
  IconCalendarEvent,
  IconPlayerPause,
  IconPlayerPlay,
  IconAlertTriangle,
} from "@/components/icons";

export function coreEngineDocsMetadata(locale: Locale) {
  const { tx } = docsText(locale);
  return createMetadata({
    locale,
    title: tx("Core Engine"),
    description: tx("FDownly core download engine — multi-segment downloads, SQLite persistence, and rate limiting internals."),
    path: "/docs/core-engine",
  });
}

export function CoreEngineDocsPage({ locale }: { locale: Locale }) {
  const { tx, rich } = docsText(locale);

  return (
    <>
      <div className="not-prose mb-8">
        <Badge variant="outline" className="mb-3 gap-1.5">
          <IconBrandRust className="h-3 w-3" />
          {tx("Core Engine")}
        </Badge>
        <h1 className="text-2xl font-bold tracking-tight">{tx("Download Engine")}</h1>
        <p className="mt-2 text-sm text-muted-foreground max-w-2xl [&_code]:rounded [&_code]:bg-muted [&_code]:px-1.5 [&_code]:py-0.5 [&_code]:font-mono [&_code]:text-xs">{rich("The `fdownly-core` crate is the heart of FDownly. It handles all download operations and is shared between the desktop app and CLI.")}</p>
      </div>

      {/* Capabilities */}
      <div className="not-prose mb-8">
        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {[
            { icon: IconArrowsSplit, title: tx("Multi-Segment"), desc: tx("Split files into up to 32 parallel segments") },
            { icon: IconDatabase, title: tx("SQLite Persistence"), desc: tx("Progress saved atomically after every chunk") },
            { icon: IconGauge, title: tx("Rate Limiting"), desc: tx("Token bucket algorithm for smooth throttling") },
            { icon: IconCalendarEvent, title: tx("Queue Scheduler"), desc: tx("Time-based start/stop with day-of-week rules") },
            { icon: IconRefresh, title: tx("Auto-Retry"), desc: tx("Exponential backoff with configurable retries") },
            { icon: IconShieldCheck, title: tx("Crash-Safe"), desc: tx("Resume from exact byte position after failures") },
          ].map((f) => (
            <Card key={f.title} className="hover:border-primary/20 transition-colors">
              <CardContent className="p-4">
                <f.icon className="h-5 w-5 text-primary mb-2" />
                <p className="text-sm font-medium">{f.title}</p>
                <p className="text-xs text-muted-foreground mt-1">{f.desc}</p>
              </CardContent>
            </Card>
          ))}
        </div>
      </div>

      {/* How multi-segment downloads work */}
      <h2>{tx("Multi-Segment Downloads")}</h2>
      <p>{rich("When you download a file, FDownly splits it into multiple segments that download in parallel. Each segment uses its own HTTP connection with a `Range` header, writing directly to the correct file offset.")}</p>

      <div className="not-prose my-6">
        <Card className="overflow-hidden">
          <CardContent className="p-0">
            <div className="bg-muted/30 px-4 py-2 border-b">
              <span className="text-xs font-medium text-muted-foreground">{tx("Download Process")}</span>
            </div>
            <div className="p-4 space-y-3">
              {[
                { step: "1", label: tx("Probe"), desc: tx("HEAD request to get file size and check Accept-Ranges header") },
                { step: "2", label: tx("Plan"), desc: tx("Calculate segment boundaries based on file size and settings") },
                { step: "3", label: tx("Spawn"), desc: tx("Launch async segment worker tasks, each with its own HTTP connection") },
                { step: "4", label: tx("Stream"), desc: tx("Stream data in 8KB chunks, writing to correct file offset with seek") },
                { step: "5", label: tx("Progress"), desc: tx("Report progress every 100ms via broadcast channels") },
                { step: "6", label: tx("Complete"), desc: tx("All segments done — verify file integrity if checksum available") },
              ].map((s) => (
                <div key={s.step} className="flex items-start gap-3">
                  <div className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-primary/10">
                    <span className="text-xs font-bold text-primary">{s.step}</span>
                  </div>
                  <div className="flex-1 min-w-0">
                    <p className="text-sm font-medium">{s.label}</p>
                    <p className="text-xs text-muted-foreground">{s.desc}</p>
                  </div>
                </div>
              ))}
            </div>
          </CardContent>
        </Card>
      </div>

      {/* Segment sizing */}
      <h2>{tx("Segment Sizing")}</h2>
      <p>{tx("Segment count is automatically calculated based on file size:")}</p>
      <div className="not-prose my-6">
        <div className="overflow-x-auto rounded-lg border">
          <table className="w-full text-sm">
            <thead>
              <tr className="border-b bg-muted/30">
                <th className="text-left p-3 font-medium text-xs">{tx("File Size")}</th>
                <th className="text-center p-3 font-medium text-xs">{tx("Segments")}</th>
                <th className="text-right p-3 font-medium text-xs">{tx("Per Segment")}</th>
              </tr>
            </thead>
            <tbody>
              {[
                { size: "< 1 MB", segments: "1", each: tx("Full file") },
                { size: "1 – 10 MB", segments: "2", each: "~50%" },
                { size: "10 – 100 MB", segments: "4", each: "~25%" },
                { size: "100 MB – 1 GB", segments: "8", each: "~12.5%" },
                { size: "> 1 GB", segments: "16", each: tx("Variable") },
              ].map((r) => (
                <tr key={r.size} className="border-b last:border-0">
                  <td className="p-3 text-xs">{r.size}</td>
                  <td className="p-3 text-center">
                    <Badge variant="secondary" className="text-[10px] font-mono">{r.segments}</Badge>
                  </td>
                  <td className="p-3 text-right text-xs text-muted-foreground">{r.each}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>

      {/* Pause & Resume */}
      <h2>{tx("Pause & Resume")}</h2>
      <div className="not-prose my-6 grid gap-3 sm:grid-cols-2">
        <Card className="hover:border-primary/20 transition-colors">
          <CardContent className="p-4">
            <div className="flex items-center gap-2 mb-3">
              <IconPlayerPause className="h-4 w-4 text-primary" />
              <p className="text-sm font-medium">{tx("Pausing")}</p>
            </div>
            <ol className="space-y-1.5 text-xs text-muted-foreground list-decimal list-inside">
              <li>{tx("Cancel all segment worker tasks")}</li>
              <li>{tx("Save progress to SQLite immediately")}</li>
              <li>{tx("Record downloaded_bytes per segment")}</li>
            </ol>
          </CardContent>
        </Card>
        <Card className="hover:border-primary/20 transition-colors">
          <CardContent className="p-4">
            <div className="flex items-center gap-2 mb-3">
              <IconPlayerPlay className="h-4 w-4 text-primary" />
              <p className="text-sm font-medium">{tx("Resuming")}</p>
            </div>
            <ol className="space-y-1.5 text-xs text-muted-foreground list-decimal list-inside">
              <li>{tx("Load segment progress from SQLite")}</li>
              <li>{tx("Restart workers from last byte position")}</li>
              <li>{tx("Use Range: bytes=current-end header")}</li>
            </ol>
          </CardContent>
        </Card>
      </div>

      {/* Speed Limiting */}
      <h2>{tx("Speed Limiting")}</h2>
      <p>{rich("FDownly uses a **token bucket** algorithm for smooth speed limiting. Tokens refill at the rate limit speed, and each segment must acquire tokens before downloading more data.")}</p>
      <div className="not-prose my-4">
        <div className="space-y-2">
          {[
            { level: tx("Per-download"), desc: tx("Highest priority — overrides queue and global limits"), priority: "1" },
            { level: tx("Per-queue"), desc: tx("Applied to all downloads in the queue"), priority: "2" },
            { level: tx("Global"), desc: tx("App-wide limit across all downloads"), priority: "3" },
          ].map((l) => (
            <div key={l.level} className="flex items-center gap-3 rounded-lg border p-3">
              <Badge variant="outline" className="text-[10px] font-mono shrink-0 w-6 justify-center">{l.priority}</Badge>
              <div className="flex-1 min-w-0">
                <p className="text-sm font-medium">{l.level}</p>
                <p className="text-xs text-muted-foreground">{l.desc}</p>
              </div>
            </div>
          ))}
        </div>
      </div>

      {/* Queue Scheduler */}
      <h2>{tx("Queue Scheduler")}</h2>
      <p>{rich("The `QueueScheduler` runs as a background task, checking schedules every 30 seconds. It automatically starts and stops queues based on configured times and active days.")}</p>
      <div className="not-prose my-6">
        <Card className="overflow-hidden">
          <CardContent className="p-0">
            <div className="bg-muted/30 px-4 py-2 border-b">
              <span className="text-xs font-medium text-muted-foreground">{tx("Schedule Check (every 30s)")}</span>
            </div>
            <div className="p-4 space-y-2">
              {[
                tx("For each queue with schedule.enabled = true:"),
                tx("→ Is current day in schedule.days? If not, skip."),
                tx("→ Is current time ≥ start_time? Start queue."),
                tx("→ Is current time ≥ stop_time? Stop queue."),
                tx("→ Calculate countdown to next scheduled start."),
              ].map((line, i) => (
                <div key={i} className={`flex items-center gap-2 text-xs ${i === 0 ? "font-medium" : "text-muted-foreground"} ${i > 0 ? "ml-4" : ""}`}>
                  {i === 0 ? <IconClock className="h-3.5 w-3.5 text-primary" /> : <span className="text-muted-foreground/50">·</span>}
                  {line}
                </div>
              ))}
            </div>
          </CardContent>
        </Card>
      </div>

      {/* Retry Policy */}
      <h2>{tx("Retry Policy")}</h2>
      <div className="not-prose my-6">
        <div className="overflow-x-auto rounded-lg border">
          <table className="w-full text-sm">
            <thead>
              <tr className="border-b bg-muted/30">
                <th className="text-left p-3 font-medium text-xs">{tx("Setting")}</th>
                <th className="text-right p-3 font-medium text-xs">{tx("Value")}</th>
              </tr>
            </thead>
            <tbody>
              {[
                { setting: tx("Max retries"), value: "5" },
                { setting: tx("Initial delay"), value: "1s" },
                { setting: tx("Backoff"), value: tx("Exponential (1s, 2s, 4s, 8s, 16s)") },
                { setting: tx("Jitter"), value: "±10%" },
              ].map((r) => (
                <tr key={r.setting} className="border-b last:border-0">
                  <td className="p-3 text-xs">{r.setting}</td>
                  <td className="p-3 text-right text-xs font-mono text-muted-foreground">{r.value}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>

      {/* Error Handling */}
      <h2>{tx("Error Handling")}</h2>
      <p>{rich("All operations return `Result<T, FDownlyError>`. Errors are logged with context, saved to the download record, surfaced to the UI, and retried when possible.")}</p>
      <div className="not-prose my-4">
        <div className="grid gap-2 grid-cols-2 sm:grid-cols-3">
          {[
            "Network", "IO", "NotFound", "InvalidUrl", "ResumeNotSupported", "Database",
          ].map((e) => (
            <div key={e} className="flex items-center gap-2 rounded-lg border p-2.5">
              <IconAlertTriangle className="h-3.5 w-3.5 text-amber-500 shrink-0" />
              <code className="text-xs font-mono">{e}</code>
            </div>
          ))}
        </div>
      </div>

      {/* Post-Download Actions */}
      <h2>{tx("Post-Download Actions")}</h2>
      <p>{tx("When a queue completes all downloads, these actions can trigger:")}</p>
      <div className="not-prose my-4">
        <div className="grid gap-2 sm:grid-cols-2">
          {[
            { action: "Notify", desc: tx("Send OS notification") },
            { action: "Sleep", desc: tx("Put computer to sleep") },
            { action: "Shutdown", desc: tx("Shutdown the computer") },
            { action: "Hibernate", desc: tx("Hibernate the computer") },
            { action: "RunCommand", desc: tx("Execute a custom shell command") },
          ].map((a) => (
            <div key={a.action} className="flex items-center gap-3 rounded-lg border p-3">
              <Badge variant="secondary" className="text-[10px] font-mono shrink-0">{a.action}</Badge>
              <p className="text-xs text-muted-foreground">{a.desc}</p>
            </div>
          ))}
        </div>
      </div>

      <Separator className="my-6" />

      <div className="not-prose grid gap-3 sm:grid-cols-2">
        <Link href="/docs/architecture">
          <Card className="group hover:border-primary/30 transition-colors h-full">
            <CardContent className="p-4">
              <p className="text-sm font-medium group-hover:text-primary transition-colors">{tx("Architecture →")}</p>
              <p className="text-xs text-muted-foreground">{tx("System design overview")}</p>
            </CardContent>
          </Card>
        </Link>
        <Link href="/docs/contributing">
          <Card className="group hover:border-primary/30 transition-colors h-full">
            <CardContent className="p-4">
              <p className="text-sm font-medium group-hover:text-primary transition-colors">{tx("Contributing →")}</p>
              <p className="text-xs text-muted-foreground">{tx("How to contribute to FDownly")}</p>
            </CardContent>
          </Card>
        </Link>
      </div>
    </>
  );
}
