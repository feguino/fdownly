import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Check, CheckCircle2, Copy, Globe, Loader2 } from "@/components/ui/icons";
import { Button } from "@/components/ui/button";

interface Browser { id: string; name: string }
/** What to paste, where (src-tauri/src/extensions.rs). */
interface Steps { address: string; path: string }

/**
 * Adds the bundled extension to a browser. Browsers let no other program do it
 * alone, so each button prepares everything and shows the clicks that are left.
 * The extension then pairs by itself.
 */
export function BrowserSetup() {
  const { t } = useTranslation();
  const [browsers, setBrowsers] = useState<Browser[]>([]);
  const [active, setActive] = useState<string>();
  const [busy, setBusy] = useState<string>();
  const [steps, setSteps] = useState<Steps>();
  const [paired, setPaired] = useState(false);

  useEffect(() => {
    invoke<Browser[]>("installed_browsers").then(setBrowsers).catch(console.error);
    const pending = listen("browser-pairing-changed", () => {
      setPaired(true);
      setSteps(undefined);
    });
    return () => { void pending.then((unlisten) => unlisten()).catch(() => {}); };
  }, []);

  async function add(id: string) {
    setBusy(id);
    setPaired(false);
    try {
      setSteps(await invoke<Steps>("add_extension", { browser: id }));
      setActive(id);
    } catch (error) {
      setSteps(undefined);
      toast.error(String(error));
    } finally {
      setBusy(undefined);
    }
  }

  const firefox = active === "firefox";
  const choices = [...browsers, { id: "other", name: t("setup.otherBrowser") }];

  return (
    <div className="space-y-3">
      <p className="text-xs text-muted-foreground">{t("setup.extensionHint")}</p>
      <div className="flex flex-wrap gap-2">
        {choices.map(({ id, name }) => (
          <Button key={id} size="sm" variant={steps && active === id ? "default" : "outline"} disabled={!!busy} onClick={() => add(id)}>
            {busy === id ? <Loader2 className="size-4 me-1.5 animate-spin" /> : <Globe className="size-4 me-1.5" />}
            {name}
          </Button>
        ))}
      </div>
      {steps && (
        <ol className="list-decimal space-y-2 rounded-xl border bg-card py-3 pe-3 ps-8 text-xs">
          <li>{t("setup.openPage")}<CopyRow text={steps.address} /></li>
          {!firefox && <li>{t("setup.developerMode")}</li>}
          <li>{t(firefox ? "setup.loadFirefox" : "setup.loadUnpacked")}<CopyRow text={steps.path} /></li>
          {firefox && <p className="-ms-4 text-warning">{t("setup.firefoxTemporary")}</p>}
        </ol>
      )}
      <p role="status" className="flex items-center gap-1.5 text-xs text-muted-foreground">
        {paired ? <><CheckCircle2 className="size-4 text-success" />{t("setup.connected")}</>
          : steps && <><Loader2 className="size-4 animate-spin" />{t("setup.waiting")}</>}
      </p>
    </div>
  );
}

function CopyRow({ text }: { text: string }) {
  const { t } = useTranslation();
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
    } catch {
      /* clipboard blocked: the text can be selected */
    }
  };
  return (
    <span className="mt-1 flex items-center gap-2">
      <code dir="ltr" className="min-w-0 flex-1 select-all break-all rounded bg-muted px-2 py-1">{text}</code>
      <Button variant="ghost" size="icon" className="size-7 shrink-0" onClick={copy} aria-label={`${t("setup.copy")}: ${text}`} title={t("setup.copy")}>
        {copied ? <Check className="size-4" /> : <Copy className="size-4" />}
      </Button>
    </span>
  );
}
