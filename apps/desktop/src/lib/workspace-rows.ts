import type { Download, Package } from "@/types";
import { aggregatePackage, type PackageAggregate } from "./package-aggregate";

type Item = Download & { speed?: number; eta?: number | null };

export type WorkspaceRow =
  | {
      kind: "package";
      key: string;
      pkg: Package;
      aggregate: PackageAggregate;
      /** Members matching current filters (shown when expanded). */
      visibleCount: number;
      expanded: boolean;
    }
  | { kind: "download"; key: string; download: Item; depth: 0 | 1 };

interface BuildOptions {
  /** Already filtered + sorted downloads. */
  visible: Item[];
  /** Every download, for package aggregates that cover hidden members too. */
  all: Map<string, Item>;
  packages: Map<string, Package>;
  membership: Map<string, string>;
  grouped: boolean;
  collapsed: string[];
}

/**
 * Flatten the workspace into rows. Grouped: a package appears if any member is
 * visible, positioned where its first visible member sorts; standalone
 * downloads keep their sorted position. Aggregates always cover all members,
 * since package-level operations affect every member (design.md §6).
 */
export function buildWorkspaceRows(opts: BuildOptions): WorkspaceRow[] {
  const { visible, all, packages, membership, grouped, collapsed } = opts;
  if (!grouped) {
    return visible.map((d) => ({ kind: "download", key: d.id, download: d, depth: 0 }));
  }

  const visibleByPackage = new Map<string, Item[]>();
  for (const d of visible) {
    const pkgId = membership.get(d.id);
    if (pkgId && packages.has(pkgId)) {
      const list = visibleByPackage.get(pkgId) ?? [];
      list.push(d);
      visibleByPackage.set(pkgId, list);
    }
  }

  const rows: WorkspaceRow[] = [];
  const emitted = new Set<string>();
  for (const d of visible) {
    const pkgId = membership.get(d.id);
    const pkg = pkgId ? packages.get(pkgId) : undefined;
    if (!pkg) {
      rows.push({ kind: "download", key: d.id, download: d, depth: 0 });
      continue;
    }
    if (emitted.has(pkg.id)) continue;
    emitted.add(pkg.id);

    const members = pkg.member_ids.map((id) => all.get(id)).filter((m): m is Item => m !== undefined);
    const children = visibleByPackage.get(pkg.id) ?? [];
    const expanded = !collapsed.includes(pkg.id);
    rows.push({
      kind: "package",
      key: `pkg:${pkg.id}`,
      pkg,
      aggregate: aggregatePackage(members),
      visibleCount: children.length,
      expanded,
    });
    if (expanded) {
      for (const c of children) rows.push({ kind: "download", key: c.id, download: c, depth: 1 });
    }
  }
  return rows;
}

/** Download rows in on-screen order, for keyboard navigation and range selection. */
export function navigableDownloads(rows: WorkspaceRow[]): Item[] {
  const out: Item[] = [];
  for (const r of rows) if (r.kind === "download") out.push(r.download);
  return out;
}
