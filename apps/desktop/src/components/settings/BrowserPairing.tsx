import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";
import { Check, Copy, Link2, Link2Off, Loader2 } from "@/components/ui/icons";
import { Button } from "@/components/ui/button";

/**
 * Settings → Browser integration: pair the extension.
 * The app shows a one-time code; the extension's options page exchanges it
 * for the access token. The token itself never reaches this UI.
 */

interface PairingStatus {
  paired: boolean;
  paired_at: number | null;
}

interface PairingCode {
  code: string;
  expires_in_secs: number;
}

const isTauri = () =>
  typeof window !== "undefined" &&
  (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

function formatRemaining(secs: number) {
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  return `${m}:${s.toString().padStart(2, "0")}`;
}

export function BrowserPairing() {
  const { t, i18n } = useTranslation();
  const [status, setStatus] = useState<PairingStatus | null>(null);
  const [code, setCode] = useState<string | null>(null);
  const [expiresAt, setExpiresAt] = useState(0);
  const [now, setNow] = useState(Date.now());
  const [confirmRevoke, setConfirmRevoke] = useState(false);
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState(false);

  const refresh = useCallback(async () => {
    if (!isTauri()) return;
    try {
      setStatus(await invoke<PairingStatus>("browser_pairing_status"));
    } catch {
      setStatus(null);
    }
  }, []);

  useEffect(() => {
    void refresh();
    if (!isTauri()) return;
    // The server emits this when the extension redeems the code.
    const pending = listen<PairingStatus>("browser-pairing-changed", (event) => {
      setStatus(event.payload);
      setCode(null);
      toast.success(t("settings.pairing.pairedToast"));
    });
    return () => {
      void pending.then((unlisten) => unlisten());
    };
  }, [refresh, t]);

  // Countdown while a code is shown.
  useEffect(() => {
    if (!code) return;
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [code]);

  const remaining = code ? Math.max(0, Math.ceil((expiresAt - now) / 1000)) : 0;
  useEffect(() => {
    if (code && remaining === 0) setCode(null);
  }, [code, remaining]);

  // Closing Settings withdraws an unused code.
  useEffect(
    () => () => {
      if (isTauri() && code) void invoke("browser_pairing_cancel").catch(() => {});
    },
    [code]
  );

  const startPairing = async () => {
    setBusy(true);
    try {
      const result = await invoke<PairingCode>("browser_pairing_start");
      setCode(result.code);
      setExpiresAt(Date.now() + result.expires_in_secs * 1000);
      setNow(Date.now());
      setCopied(false);
    } catch {
      toast.error(t("settings.pairing.failed"));
    } finally {
      setBusy(false);
    }
  };

  const cancelPairing = async () => {
    setCode(null);
    await invoke("browser_pairing_cancel").catch(() => {});
  };

  const copyCode = async () => {
    if (!code) return;
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
    } catch {
      /* clipboard blocked: the code is on screen */
    }
  };

  const revoke = async () => {
    setBusy(true);
    try {
      setStatus(await invoke<PairingStatus>("browser_pairing_revoke"));
      setConfirmRevoke(false);
      setCode(null);
      toast.success(t("settings.pairing.revokedToast"));
    } catch {
      toast.error(t("settings.pairing.failed"));
    } finally {
      setBusy(false);
    }
  };

  if (!isTauri()) {
    return <p className="text-xs text-muted-foreground">{t("settings.pairing.desktopOnly")}</p>;
  }

  const pairedAt =
    status?.paired_at != null
      ? new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "short" }).format(
          new Date(status.paired_at * 1000)
        )
      : null;

  return (
    <div className="space-y-3">
      <Button variant="outline" size="sm" disabled={busy || !!code} onClick={async () => {
        setBusy(true);
        try {
          await invoke("setup_extensions");
        } catch (error) {
          toast.error(String(error));
        } finally {
          setBusy(false);
        }
      }}>
        Set up bundled extension
      </Button>
      <div className="flex items-center justify-between gap-4">
        <div className="space-y-0.5">
          <p className="text-sm font-medium">{t("settings.pairing.title")}</p>
          <p className="text-xs text-muted-foreground" aria-live="polite">
            {status?.paired
              ? t("settings.pairing.pairedSince", { date: pairedAt })
              : t("settings.pairing.notPaired")}
          </p>
        </div>
        <div className="flex items-center gap-2 shrink-0">
          {!code && (
            <Button variant="outline" size="sm" onClick={startPairing} disabled={busy}>
              {busy ? <Loader2 className="h-4 w-4 mr-2 animate-spin" /> : <Link2 className="h-4 w-4 mr-2" />}
              {status?.paired ? t("settings.pairing.pairAnother") : t("settings.pairing.pair")}
            </Button>
          )}
          {status?.paired && !confirmRevoke && (
            <Button variant="ghost" size="sm" onClick={() => setConfirmRevoke(true)} disabled={busy}>
              <Link2Off className="h-4 w-4 mr-2" />
              {t("settings.pairing.revoke")}
            </Button>
          )}
        </div>
      </div>

      {code && (
        <div className="rounded-md border bg-muted/40 p-3 space-y-2">
          <p className="text-xs text-muted-foreground">{t("settings.pairing.instructions")}</p>
          <div className="flex items-center gap-3">
            <code
              className="text-2xl font-mono font-semibold tracking-[0.2em] select-all"
              aria-label={t("settings.pairing.codeLabel")}
            >
              {code}
            </code>
            <Button variant="ghost" size="icon" onClick={copyCode} aria-label={t("settings.pairing.copy")}>
              {copied ? <Check className="h-4 w-4" /> : <Copy className="h-4 w-4" />}
            </Button>
          </div>
          <div className="flex items-center justify-between">
            <span className="text-xs text-muted-foreground">
              {t("settings.pairing.expiresIn", { time: formatRemaining(remaining) })}
            </span>
            <Button variant="ghost" size="sm" onClick={cancelPairing}>
              {t("common.cancel")}
            </Button>
          </div>
        </div>
      )}

      {confirmRevoke && (
        <div className="rounded-md border border-destructive/40 bg-destructive/5 p-3 space-y-2" role="alert">
          <p className="text-xs">{t("settings.pairing.revokeConfirm")}</p>
          <div className="flex justify-end gap-2">
            <Button variant="ghost" size="sm" onClick={() => setConfirmRevoke(false)}>
              {t("common.cancel")}
            </Button>
            <Button variant="destructive" size="sm" onClick={revoke} disabled={busy}>
              {t("settings.pairing.revoke")}
            </Button>
          </div>
        </div>
      )}
    </div>
  );
}
