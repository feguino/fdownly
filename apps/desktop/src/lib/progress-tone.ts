/** Fill colour for a download's state: amber while data flows, teal when done. */
export function progressTone(status: string): string {
  switch (status) {
    case "completed":
      return "bg-success";
    case "failed":
      return "bg-destructive";
    case "paused":
    case "queued":
    case "pending":
    case "cancelled":
      return "bg-muted-foreground/50";
    default:
      return "bg-flow";
  }
}
