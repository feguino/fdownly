import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Markdown } from "@/components/Markdown";
import { KeyboardShortcutsHelp } from "@/hooks/useKeyboardShortcuts";
import { useUIStore, type DocumentView } from "@/stores/ui";

// Loaded on first use, so the texts stay out of the startup bundle.
const SOURCES: Record<Exclude<DocumentView, "shortcuts">, () => Promise<{ default: string }>> = {
  changelog: () => import("../../../../../CHANGELOG.md?raw"),
  usage: () => import("@/content/usage-policy.md?raw"),
  privacy: () => import("@/content/privacy-policy.md?raw"),
  terms: () => import("@/content/terms-of-service.md?raw"),
};

const TITLES: Record<DocumentView, string> = {
  shortcuts: "appMenu.shortcuts",
  changelog: "appMenu.changelog",
  usage: "appMenu.usagePolicy",
  privacy: "appMenu.privacyPolicy",
  terms: "appMenu.termsOfService",
};

/** Help → Keyboard Shortcuts, Changelog and the policies. The documents are in English. */
export function DocumentDialog() {
  const { t } = useTranslation();
  const view = useUIStore((s) => s.documentView);
  const [text, setText] = useState<{ view: DocumentView; source: string } | null>(null);

  useEffect(() => {
    if (!view || view === "shortcuts") return;
    let live = true;
    SOURCES[view]()
      .then((m) => live && setText({ view, source: m.default }))
      .catch((err) => console.error("Failed to load document:", err));
    return () => {
      live = false;
    };
  }, [view]);

  // The dialog title already names the document, so its own top heading is dropped.
  const source = text && text.view === view ? text.source.replace(/^\s*# [^\n]*\n/, "") : "";

  return (
    <Dialog open={view !== null} onOpenChange={(open) => !open && useUIStore.getState().setDocumentView(null)}>
      <DialogContent className="flex max-h-[85vh] max-w-2xl flex-col gap-0 p-0">
        <DialogHeader className="border-b px-6 py-4">
          <DialogTitle>{view ? t(TITLES[view]) : ""}</DialogTitle>
          <DialogDescription className="sr-only">{view ? t(TITLES[view]) : ""}</DialogDescription>
        </DialogHeader>
        <ScrollArea className="min-h-0 flex-1">
          <div className="px-6 py-4">
            {view === "shortcuts" ? <KeyboardShortcutsHelp /> : <Markdown source={source} />}
          </div>
        </ScrollArea>
      </DialogContent>
    </Dialog>
  );
}
