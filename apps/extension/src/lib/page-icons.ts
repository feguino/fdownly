/**
 * Icons for what the extension draws on web pages, where there is no React:
 * the same Hugeicons glyphs, names and 1.8 stroke as components/icons.tsx and
 * the desktop app (scripts/check-icons.mjs keeps them in step), plus the app's
 * own mark. Built with DOM calls, not innerHTML, to pass Firefox add-on
 * validation.
 */
import type { IconSvgElement } from '@hugeicons/react';
import {
  AlertCircleIcon,
  ArrowDown01Icon,
  Cancel01Icon,
  Video01Icon,
} from '@hugeicons/core-free-icons';

const ICONS = {
  AlertCircle: AlertCircleIcon,
  ChevronDown: ArrowDown01Icon,
  FileVideo: Video01Icon,
  X: Cancel01Icon,
} satisfies Record<string, IconSvgElement>;

const NS = 'http://www.w3.org/2000/svg';

function svg(attributes: Record<string, string>, children: Array<[string, Record<string, string>]>): SVGSVGElement {
  const root = document.createElementNS(NS, 'svg');
  root.setAttribute('aria-hidden', 'true');
  for (const [name, value] of Object.entries(attributes)) root.setAttribute(name, value);
  for (const [tag, attrs] of children) {
    const child = document.createElementNS(NS, tag);
    for (const [name, value] of Object.entries(attrs)) child.setAttribute(name, value);
    root.appendChild(child);
  }
  return root;
}

/** React writes `strokeWidth`; SVG reads `stroke-width`. */
const attributeName = (name: string) => name.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);

export function pageIcon(name: keyof typeof ICONS): SVGSVGElement {
  return svg(
    { viewBox: '0 0 24 24', fill: 'none' },
    ICONS[name].map(([tag, attrs]) => {
      const own = Object.entries(attrs).filter(([key]) => key !== 'key');
      const out = Object.fromEntries(own.map(([key, value]) => [attributeName(key), String(value)]));
      // As HugeiconsIcon does: one weight for every stroke.
      if (out.stroke) out['stroke-width'] = '1.8';
      return [tag, out];
    }),
  );
}

/** The app icon's mark (design/icon/fdownly-glyph-on-dark.svg) in flat colours, for small sizes on ink. */
export function brandMark(): SVGSVGElement {
  return svg({ viewBox: '213 194 860 860', fill: 'none' }, [
    ['path', { fill: '#f09a24', d: 'M690 406C735 260 831 182 898 258C937 302 965 402 988 481Q994 513 964 508L725 464Q687 458 690 406Z' }],
    ['path', { fill: '#eaf2fb', d: 'M413 612V503C413 349 489 222 592 222H826Q865 222 891 251C812 168 677 363 677 527V612H768C793 612 804 637 787 655L568 889Q548 908 527 889L307 655C290 637 302 612 326 612Z' }],
    ['rect', { fill: '#fff', 'fill-opacity': '.24', x: '331', y: '927', width: '579', height: '99', rx: '49.5' }],
    ['rect', { fill: '#f9b03c', x: '331', y: '927', width: '347', height: '99', rx: '49.5' }],
  ]);
}
