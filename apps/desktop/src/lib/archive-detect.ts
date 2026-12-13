import type { ArchiveFormat, ArchivePart, ArchiveSet, Download, UnsupportedReason } from "@/types";

/**
 * Browser-preview mirror of `fdownly-core/src/archive/detect.rs`. The desktop
 * app always uses the Rust detector (which also scans sibling files on disk);
 * this keeps the preview usable and must follow the same naming rules.
 */

type Scheme = "rar_part" | "rar_old" | "7z" | "7z_split" | "zip" | "zip_split" | "single" | "single_split";
/** Volume numbering of a split tarball/compressed file: .001 (from 1), .00 (from 0), .aa (from 0). */
type SplitStyle = "numeric" | "numeric0" | "letters";

interface Volume {
  scheme: Scheme;
  base: string;
  index: number;
  width: number;
  spanned: boolean;
  /** Format of a "single" / "single_split" (tarball or compressed file) volume. */
  format?: ArchiveFormat;
  style?: SplitStyle;
}

/** Tarballs and single compressed files, longest suffix first (mirrors detect.rs). */
const SINGLE_SUFFIXES: [string, ArchiveFormat][] = [
  [".tar.gz", "tar.gz"],
  [".tar.bz2", "tar.bz2"],
  [".tar.xz", "tar.xz"],
  [".tar.zst", "tar.zst"],
  [".tbz2", "tar.bz2"],
  [".tzst", "tar.zst"],
  [".tgz", "tar.gz"],
  [".tbz", "tar.bz2"],
  [".txz", "tar.xz"],
  [".tar", "tar"],
  [".bz2", "bz2"],
  [".zst", "zst"],
  [".gz", "gz"],
  [".xz", "xz"],
];

function singleSuffix(filename: string): [ArchiveFormat, string] | null {
  const lower = filename.toLowerCase();
  for (const [suffix, format] of SINGLE_SUFFIXES) {
    if (lower.endsWith(suffix) && lower.length > suffix.length) return [format, filename.slice(0, -suffix.length)];
  }
  return null;
}

/** Name without its archive suffix: `x.tar.gz` → `x`, `x.rar` → `x`. */
export function archiveStem(name: string): string {
  const single = singleSuffix(name);
  if (single) return single[1];
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(0, dot) : name;
}

/** `x.tar.gz.001` / `.00` / `.aa`: base keeps the whole name before the volume suffix. */
function splitSingle(filename: string): Volume | null {
  if (singleSuffix(filename)) return null; // `x.tar.gz` is a tarball, not volume "gz" of `x.tar`
  const dot = filename.lastIndexOf(".");
  if (dot <= 0) return null;
  const stem = filename.slice(0, dot);
  const ext = filename.slice(dot + 1).toLowerCase();
  const inner = singleSuffix(stem);
  if (!inner) return null;
  let style: SplitStyle;
  let index: number;
  if (/^\d{3,}$/.test(ext)) [style, index] = ["numeric", Number(ext)];
  else if (/^\d{2}$/.test(ext)) [style, index] = ["numeric0", Number(ext)];
  else if (/^[a-z]{2}$/.test(ext)) [style, index] = ["letters", (ext.charCodeAt(0) - 97) * 26 + (ext.charCodeAt(1) - 97)];
  else return null;
  return { scheme: "single_split", base: stem, index, width: ext.length, spanned: false, format: inner[0], style };
}

export function classifyVolume(filename: string): Volume | null {
  const split = splitSingle(filename);
  if (split) return split;
  const single = singleSuffix(filename);
  if (single) return { scheme: "single", base: single[1], index: 0, width: 0, spanned: false, format: single[0] };
  const lower = filename.toLowerCase();
  const dot = lower.lastIndexOf(".");
  if (dot <= 0) return null;
  const stem = lower.slice(0, dot);
  const ext = lower.slice(dot + 1);
  const vol = (scheme: Scheme, baseLen: number, index: number, width: number, spanned = false): Volume | null =>
    baseLen > 0 ? { scheme, base: filename.slice(0, baseLen), index, width, spanned } : null;

  if (ext === "rar") {
    const m = /^(.*)\.part(\d+)$/.exec(stem);
    if (m && m[1]) return vol("rar_part", m[1].length, Number(m[2]), m[2].length);
    return vol("rar_old", stem.length, 0, 2);
  }
  if (ext === "7z") return vol("7z", stem.length, 0, 0);
  if (ext === "zip") return vol("zip", stem.length, 0, 0);
  if (/^\d{3,}$/.test(ext)) {
    if (stem.endsWith(".7z")) return vol("7z_split", stem.length - 3, Number(ext), ext.length);
    if (stem.endsWith(".zip")) return vol("zip_split", stem.length - 4, Number(ext), ext.length);
    return null;
  }
  const m = /^([rz])(\d{2,})$/.exec(ext);
  if (m) {
    const n = Number(m[2]);
    return m[1] === "r" ? vol("rar_old", stem.length, n + 1, m[2].length) : vol("zip", stem.length, n, m[2].length, true);
  }
  return null;
}

const pad = (n: number, width: number) => String(n).padStart(width, "0");

function volumeName(scheme: Scheme, base: string, index: number, width: number, style?: SplitStyle): string {
  switch (scheme) {
    case "single_split":
      return style === "letters"
        ? `${base}.${String.fromCharCode(97 + Math.floor(index / 26), 97 + (index % 26))}`
        : `${base}.${pad(index, width)}`;
    case "rar_part":
      return `${base}.part${pad(index, width)}.rar`;
    case "rar_old":
      return index === 0 ? `${base}.rar` : `${base}.r${pad(index - 1, width)}`;
    case "7z_split":
      return `${base}.7z.${pad(index, width)}`;
    case "zip_split":
      return `${base}.zip.${pad(index, width)}`;
    case "zip":
      return `${base}.z${pad(index, width)}`;
    case "7z":
      return `${base}.7z`;
    case "single":
      return base;
  }
}

const dirKey = (dir: string) => dir.replace(/\\/g, "/").replace(/\/+$/, "").toLowerCase();
const FORMAT: Record<Exclude<Scheme, "single" | "single_split">, ArchiveFormat> = {
  rar_part: "rar",
  rar_old: "rar",
  "7z": "7z",
  "7z_split": "7z",
  zip: "zip",
  zip_split: "zip",
};
const LAST = Number.MAX_SAFE_INTEGER;

export function detectArchiveSets(downloads: Download[]): ArchiveSet[] {
  const groups = new Map<
    string,
    {
      dir: string;
      scheme: Scheme;
      base: string;
      format: ArchiveFormat;
      style?: SplitStyle;
      width: number;
      items: [Volume, Download][];
    }
  >();
  for (const d of downloads) {
    if (d.status === "deleted") continue;
    const v = classifyVolume(d.filename);
    if (!v) continue;
    // A single-file set is identified by its whole name (`x.tgz` ≠ `x.tar.gz`).
    const ident = v.scheme === "single" ? d.filename : v.base;
    const format = v.scheme === "single" || v.scheme === "single_split" ? v.format! : FORMAT[v.scheme];
    const key = `${dirKey(d.destination)}|${ident.toLowerCase()}|${v.scheme}|${format}|${v.style ?? ""}`;
    const g = groups.get(key) ?? {
      dir: d.destination,
      scheme: v.scheme,
      base: ident,
      format,
      style: v.style,
      width: v.width,
      items: [],
    };
    g.width = Math.max(g.width, v.width);
    g.items.push([v, d]);
    groups.set(key, g);
  }

  const sets: ArchiveSet[] = [];
  for (const g of groups.values()) {
    const format = g.format;
    const spanned = g.scheme === "zip" && g.items.some(([v]) => v.spanned);
    const sep = g.dir.includes("\\") ? "\\" : "/";
    const parts: ArchivePart[] = g.items
      .map(([v, d]) => ({
        filename: d.filename,
        path: `${g.dir}${sep}${d.filename}`,
        index: spanned && !v.spanned ? LAST : v.index,
        download_id: d.id,
        download_status: d.status,
        ready: d.status === "completed",
      }))
      .sort((a, b) => a.index - b.index);

    const missing: string[] = [];
    const first =
      ["rar_part", "7z_split", "zip_split"].includes(g.scheme) || spanned || g.style === "numeric"
        ? 1
        : g.scheme === "rar_old" || g.scheme === "single_split"
          ? 0
          : null;
    if (first !== null) {
      const present = new Set(parts.map((p) => p.index));
      const max = Math.max(first, ...parts.map((p) => p.index).filter((i) => i !== LAST));
      for (let i = first; i <= max; i++) if (!present.has(i)) missing.push(volumeName(g.scheme, g.base, i, g.width, g.style));
      if (spanned && !present.has(LAST)) missing.push(`${g.base}.zip`);
    }

    const unsupported: UnsupportedReason | null = null;
    const keyBase = g.scheme === "single_split" ? `${g.base}.*` : g.base;
    sets.push({
      key: `${dirKey(g.dir)}|${keyBase.toLowerCase()}|${format}`,
      name: g.scheme === "single" || g.scheme === "single_split" ? g.base : `${g.base}.${format}`,
      format,
      directory: g.dir,
      multipart: parts.length > 1 || spanned || ["rar_part", "7z_split", "zip_split", "single_split"].includes(g.scheme),
      parts,
      missing_parts: missing,
      state: unsupported ? "unsupported" : missing.length || parts.some((p) => !p.ready) ? "waiting_for_parts" : "ready",
      unsupported,
      has_password: false,
    });
  }
  return sets;
}
