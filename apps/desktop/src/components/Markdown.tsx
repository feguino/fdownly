import { Fragment, type ReactNode } from "react";
import { openExternal } from "@/lib/links";

/**
 * A small Markdown renderer for the app's own documents (changelog and
 * policies): headings, paragraphs, nested lists, rules, bold, inline code and
 * links. It builds React elements, so no HTML from the text is ever injected.
 */
export function Markdown({ source }: { source: string }) {
  return <div className="space-y-3 text-sm leading-relaxed">{parse(source)}</div>;
}

type Block =
  | { kind: "heading"; level: number; text: string }
  | { kind: "paragraph"; text: string }
  | { kind: "rule" }
  | { kind: "list"; items: { depth: number; ordered: boolean; text: string }[] };

function blocks(source: string): Block[] {
  const out: Block[] = [];
  let paragraph: string[] = [];
  const flush = () => {
    if (paragraph.length) out.push({ kind: "paragraph", text: paragraph.join(" ") });
    paragraph = [];
  };
  for (const raw of source.replace(/\r\n/g, "\n").split("\n")) {
    const line = raw.trimEnd();
    const heading = /^(#{1,4})\s+(.*)$/.exec(line);
    const item = /^(\s*)([-*]|\d+\.)\s+(.*)$/.exec(line);
    if (!line.trim()) {
      flush();
    } else if (heading) {
      flush();
      out.push({ kind: "heading", level: heading[1].length, text: heading[2] });
    } else if (/^(-{3,}|\*{3,})$/.test(line.trim())) {
      flush();
      out.push({ kind: "rule" });
    } else if (item) {
      flush();
      const entry = { depth: Math.floor(item[1].replace(/\t/g, "  ").length / 2), ordered: /\d/.test(item[2]), text: item[3] };
      const last = out[out.length - 1];
      if (last?.kind === "list") last.items.push(entry);
      else out.push({ kind: "list", items: [entry] });
    } else {
      const last = out[out.length - 1];
      // A wrapped line continues the list item above it.
      if (!paragraph.length && last?.kind === "list" && /^\s/.test(raw)) last.items[last.items.length - 1].text += ` ${line.trim()}`;
      else paragraph.push(line.trim());
    }
  }
  flush();
  return out;
}

const HEADING = ["", "text-xl font-semibold", "text-lg font-semibold pt-3 border-t first:border-t-0 first:pt-0", "text-sm font-semibold pt-1", "text-sm font-medium"];

function parse(source: string): ReactNode[] {
  return blocks(source).map((b, i) => {
    switch (b.kind) {
      case "heading": {
        const Tag = (`h${b.level + 1}` as "h2");
        return <Tag key={i} className={HEADING[b.level]}>{inline(b.text)}</Tag>;
      }
      case "rule":
        return <hr key={i} className="border-border" />;
      case "paragraph":
        return <p key={i}>{inline(b.text)}</p>;
      case "list":
        return (
          <ul key={i} className="space-y-1">
            {b.items.map((it, j) => (
              <li
                key={j}
                className="flex gap-2"
                style={{ paddingInlineStart: `${it.depth * 1.25}rem` }}
              >
                <span aria-hidden className="select-none text-muted-foreground">{it.ordered ? "–" : "•"}</span>
                <span className="min-w-0">{inline(it.text)}</span>
              </li>
            ))}
          </ul>
        );
    }
  });
}

const INLINE = /(\*\*[^*]+\*\*|`[^`]+`|\[[^\]]+\]\([^)\s]+\))/g;

function inline(text: string): ReactNode {
  return text.split(INLINE).map((part, i) => {
    if (part.startsWith("**") && part.endsWith("**")) return <strong key={i}>{part.slice(2, -2)}</strong>;
    if (part.startsWith("`") && part.endsWith("`"))
      return <code key={i} className="rounded bg-muted px-1 py-0.5 font-mono text-xs">{part.slice(1, -1)}</code>;
    const link = /^\[([^\]]+)\]\(([^)\s]+)\)$/.exec(part);
    if (link) {
      return /^https?:\/\//i.test(link[2]) ? (
        <button key={i} type="button" className="text-primary underline underline-offset-2" onClick={() => void openExternal(link[2])}>
          {link[1]}
        </button>
      ) : (
        <Fragment key={i}>{link[1]}</Fragment>
      );
    }
    return <Fragment key={i}>{part}</Fragment>;
  });
}
