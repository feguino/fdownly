/**
 * Colours for queues and categories. Both store a hex colour; the app's own
 * palette is drawn with theme colours, so it follows light and dark.
 */

/** The interface's navy: the colour of new queues and categories. */
export const DEFAULT_COLOR = "#132a3d";

/**
 * Blue that the Default queue had before it followed the interface. The picker
 * offers it in capitals, which tells a picked blue from that old default.
 */
export const LEGACY_DEFAULT_COLOR = "#3b82f6";

/** The app's palette: stored as hex, drawn as theme colours. */
const PALETTE: Record<string, string> = {
  [DEFAULT_COLOR]: "hsl(var(--primary))",
  "#e39a2d": "hsl(var(--flow))",
  "#1f7a6e": "hsl(var(--success))",
  "#b42318": "hsl(var(--destructive))",
  "#3e6a96": "var(--swatch-blue)",
  "#6b4e96": "var(--swatch-violet)",
  "#56636f": "hsl(var(--muted-foreground))",
};

/** What the colour picker offers, 8 per row: the app's palette first. */
export const COLORS = [
  ...Object.keys(PALETTE), LEGACY_DEFAULT_COLOR.toUpperCase(),
  "#ef4444", "#f97316", "#f59e0b", "#eab308", "#84cc16", "#22c55e", "#14b8a6", "#06b6d4",
  "#0ea5e9", "#6366f1", "#8b5cf6", "#a855f7", "#d946ef", "#ec4899", "#f43f5e", "#92400e",
];

/** The CSS colour to draw for a stored colour. */
export function appColor(color: string | null | undefined): string {
  if (!color) return PALETTE[DEFAULT_COLOR];
  return PALETTE[color.toLowerCase()] ?? color;
}
