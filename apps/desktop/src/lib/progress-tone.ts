/** Fill colour for a download's state: blue while transferring, green when done. */
export function progressTone(status: string): string {
  switch (status) {
    case "completed":
      return "bg-success";
    case "failed":
      return "bg-destructive";
    case "paused":
      return "bg-amber-500";
    case "queued":
    case "pending":
    case "cancelled":
      return "bg-muted-foreground/50";
    default:
      return "bg-flow";
  }
}
