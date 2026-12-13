import { useCallback, useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { open as openUrl } from '@tauri-apps/plugin-shell';
import { useTranslation } from 'react-i18next';
import { toast } from 'sonner';
import { AlertTriangle, CheckCircle2, Chrome, CircleDashed, ClipboardCopy, ExternalLink, Globe, RefreshCw, Unplug, XCircle } from "@/components/ui/icons";

import { Button } from '@/components/ui/button';

import { RELEASES_URL } from '@/lib/links';
/** Seen this recently = "Connected" even without a live WebSocket. */
const RECENT_MS = 2 * 60 * 1000;

/** What `browser_integration_status` returns (src-tauri/src/integration.rs). */
interface IntegrationStatus {
  listeningPort: number | null;
  error: string | null;
  paired: boolean;
  lastSeen: string | null;
  browser: string | null;
  extensionVersion: string | null;
  extensionProtocol: number | null;
  protocol: number;
  appVersion: string;
  wsClients: number;
}

type State = 'unknown' | 'notListening' | 'notPaired' | 'waiting' | 'connected' | 'idle';

function stateOf(s: IntegrationStatus | null): State {
  if (!s) return 'unknown';
  if (s.listeningPort === null) return s.error ? 'notListening' : 'unknown';
  if (!s.paired) return 'notPaired';
  if (!s.lastSeen) return 'waiting';
  const recent = Date.now() - new Date(s.lastSeen).getTime() < RECENT_MS;
  return s.wsClients > 0 || recent ? 'connected' : 'idle';
}

function relativeTime(iso: string, lang: string): string {
  const seconds = Math.round((new Date(iso).getTime() - Date.now()) / 1000);
  const rtf = new Intl.RelativeTimeFormat(lang, { numeric: 'auto' });
  const abs = Math.abs(seconds);
  if (abs < 60) return rtf.format(seconds, 'second');
  if (abs < 3600) return rtf.format(Math.round(seconds / 60), 'minute');
  if (abs < 86400) return rtf.format(Math.round(seconds / 3600), 'hour');
  return rtf.format(Math.round(seconds / 86400), 'day');
}

/**
 * Settings → Browser integration status (issue #20): is the local server
 * listening, is a browser paired, when did the extension last talk to FDownly,
 * which browser and extension version. Unknown until verified.
 */
export function BrowserIntegrationStatus({ configuredPort }: { configuredPort: number }) {
  const { t, i18n } = useTranslation();
  const [status, setStatus] = useState<IntegrationStatus | null>(null);
  const isTauri = typeof window !== 'undefined' && (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

  const refresh = useCallback(async () => {
    if (!isTauri) return;
    try {
      setStatus(await invoke<IntegrationStatus>('browser_integration_status'));
    } catch (err) {
      console.error('[Integration] status failed:', err);
    }
  }, [isTauri]);

  useEffect(() => {
    void refresh();
    const timer = window.setInterval(() => void refresh(), 3000);
    return () => window.clearInterval(timer);
  }, [refresh]);

  const state = stateOf(status);
  const protocolMismatch =
    status?.extensionProtocol != null && status.extensionProtocol !== status.protocol;
  const noVersion = !!status?.lastSeen && !status.extensionVersion;
  const restartForPort = status?.listeningPort != null && status.listeningPort !== configuredPort;

  const icon = {
    unknown: <CircleDashed className="h-5 w-5 text-muted-foreground" />,
    notListening: <XCircle className="h-5 w-5 text-destructive" />,
    notPaired: <Unplug className="h-5 w-5 text-warning" />,
    waiting: <CircleDashed className="h-5 w-5 text-warning" />,
    connected: <CheckCircle2 className="h-5 w-5 text-success" />,
    idle: <CheckCircle2 className="h-5 w-5 text-muted-foreground" />,
  }[state];

  const description =
    state === 'notListening'
      ? `${t('integration.desc.notListening')} ${status?.error ?? ''}`
      : state === 'idle' && status?.lastSeen
        ? t('integration.desc.idle', { time: relativeTime(status.lastSeen, i18n.language) })
        : t(`integration.desc.${state}`);

  const copyDiagnostics = async () => {
    if (!status) return;
    const lines = [
      `FDownly ${status.appVersion}`,
      status.listeningPort !== null
        ? `Server: listening on 127.0.0.1:${status.listeningPort}`
        : `Server: not listening (${status.error ?? 'unknown'})`,
      `Configured port: ${configuredPort}`,
      `Paired: ${status.paired ? 'yes' : 'no'}`,
      `Extension: ${status.extensionVersion ?? 'version not reported'}, protocol ${status.extensionProtocol ?? '?'} (app ${status.protocol})`,
      `Browser: ${status.browser ?? 'unknown'}`,
      `Last contact: ${status.lastSeen ?? 'not since FDownly started'}`,
      `Live connections: ${status.wsClients}`,
    ];
    try {
      await navigator.clipboard.writeText(lines.join('\n'));
      toast.success(t('integration.diagnosticsCopied'));
    } catch (err) {
      toast.error(String(err));
    }
  };

  return (
    <div className="rounded-lg border p-4 space-y-3">
      <div className="flex items-start justify-between gap-3">
        <div className="flex items-start gap-3 min-w-0">
          <div className="mt-0.5">{icon}</div>
          <div className="min-w-0">
            <p className="font-medium text-sm">{t(`integration.state.${state}`)}</p>
            <p className="text-xs text-muted-foreground break-words">{description}</p>
          </div>
        </div>
        <div className="flex gap-1 flex-shrink-0">
          <Button variant="ghost" size="icon" className="h-8 w-8" onClick={() => void refresh()} aria-label={t('integration.refresh')} title={t('integration.refresh')}>
            <RefreshCw className="h-4 w-4" />
          </Button>
          <Button variant="ghost" size="icon" className="h-8 w-8" onClick={() => void copyDiagnostics()} disabled={!status} aria-label={t('integration.copyDiagnostics')} title={t('integration.copyDiagnostics')}>
            <ClipboardCopy className="h-4 w-4" />
          </Button>
        </div>
      </div>

      {status && (
        <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-xs pl-8">
          <dt className="text-muted-foreground">{t('integration.browser')}</dt>
          <dd>{status.browser ?? t('integration.unknown')}</dd>
          <dt className="text-muted-foreground">{t('integration.extension')}</dt>
          <dd>{status.extensionVersion ?? t('integration.unknown')}</dd>
          <dt className="text-muted-foreground">{t('integration.appVersion')}</dt>
          <dd>{status.appVersion}</dd>
          <dt className="text-muted-foreground">{t('integration.port')}</dt>
          <dd>{status.listeningPort ?? '—'}</dd>
          <dt className="text-muted-foreground">{t('integration.liveConnections')}</dt>
          <dd>{status.wsClients}</dd>
        </dl>
      )}

      {(protocolMismatch || noVersion || restartForPort) && (
        <div className="space-y-1.5 pl-8">
          {protocolMismatch && (
            <Warning text={t('integration.protocolMismatch', { ext: status?.extensionProtocol, app: status?.protocol })} />
          )}
          {!protocolMismatch && noVersion && <Warning text={t('integration.noVersion')} />}
          {restartForPort && (
            <Warning text={t('integration.restartForPort', { current: status?.listeningPort, next: configuredPort })} />
          )}
        </div>
      )}
    </div>
  );
}

function Warning({ text }: { text: string }) {
  return (
    <p className="flex items-start gap-1.5 text-xs text-warning">
      <AlertTriangle className="h-3.5 w-3.5 flex-shrink-0 mt-px" />
      {text}
    </p>
  );
}

/** How to install the extension, without claiming more than was tested. */
export function ExtensionInstallHelp() {
  const { t } = useTranslation();
  const rows = [
    { icon: <Chrome className="h-5 w-5 text-white" />, bg: 'from-blue-500 to-green-500', title: t('integration.install.chromium'), steps: t('integration.install.chromiumSteps') },
    { icon: <Globe className="h-5 w-5 text-white" />, bg: 'from-orange-500 to-red-500', title: t('integration.install.firefox'), steps: t('integration.install.firefoxSteps') },
  ];
  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between gap-3">
        <p className="text-sm text-muted-foreground">{t('settings.browserExtensionsDesc')}</p>
        <Button variant="outline" size="sm" className="flex-shrink-0" onClick={() => void openUrl(RELEASES_URL)}>
          <ExternalLink className="h-4 w-4 mr-2" />
          {t('integration.install.openReleases')}
        </Button>
      </div>
      {rows.map((r) => (
        <div key={r.title} className="flex items-start gap-3 rounded-lg border p-3">
          <div className={`h-9 w-9 flex-shrink-0 rounded-lg bg-gradient-to-br ${r.bg} flex items-center justify-center`}>{r.icon}</div>
          <div className="min-w-0">
            <p className="text-sm font-medium">{r.title}</p>
            <p className="text-xs text-muted-foreground">{r.steps}</p>
          </div>
        </div>
      ))}
      <p className="text-xs text-muted-foreground">{t('integration.install.tested')}</p>
      <p className="text-xs text-muted-foreground">{t('integration.install.rulesHint')}</p>
    </div>
  );
}
