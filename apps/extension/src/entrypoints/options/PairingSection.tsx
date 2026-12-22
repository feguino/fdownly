import { useEffect, useState } from 'react';
import { CheckCircle2, Link2, Link2Off, Loader2 } from '@/components/icons';
import { Button, Input } from '@/components/ui';
import { FDownlyClient } from '@/lib/api-client';
import { pairingStorage, settingsStorage } from '@/lib/storage';
import { pairWithDesktop } from '@/lib/native-pairing';
import { t } from '@/lib/ui-text';
import { Card } from './Card';

/**
 * Pair this browser with the desktop app: automatically, by asking the app on
 * this computer (native messaging), or with the one-time code shown in
 * FDownly → Settings → Browser integration. Either way we keep the token in
 * local extension storage.
 */

type PairingError =
  | { kind: 'unreachable'; port: number }
  | { kind: 'refused'; code: string }
  | { kind: 'automatic' };

/** Worded when shown, so it follows a change of language. */
function pairingError(error: PairingError): string {
  if (error.kind === 'automatic') return t('pairing.automaticFailed');
  if (error.kind === 'unreachable') return t('pairing.unreachable', { port: error.port });
  if (error.code === 'wrong_code') return t('pairing.wrongCode');
  if (error.code === 'no_active_code') return t('pairing.noCode');
  return t('pairing.failed', { error: error.code || t('error.unknown') });
}

export function PairingSection() {
  const [paired, setPaired] = useState<boolean | null>(null);
  const [code, setCode] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<PairingError | null>(null);
  const [justPaired, setJustPaired] = useState(false);

  useEffect(() => {
    pairingStorage.get().then((token) => setPaired(!!token));
    return pairingStorage.watch((token) => setPaired(!!token));
  }, []);

  const pair = async () => {
    const trimmed = code.trim();
    if (!trimmed) return;
    setBusy(true);
    setError(null);
    try {
      // Use the saved port, not an unsaved edit further down the page.
      const { port } = await settingsStorage.get();
      const client = new FDownlyClient({ port });
      if (!(await client.ping())) {
        setError({ kind: 'unreachable', port });
        return;
      }
      const result = await client.pair(trimmed);
      if (result.success) {
        setCode('');
        setJustPaired(true);
      } else {
        setError({ kind: 'refused', code: result.error ?? '' });
      }
    } finally {
      setBusy(false);
    }
  };

  const pairAutomatically = async () => {
    setBusy(true);
    setError(null);
    try {
      if ((await pairWithDesktop()).success) setJustPaired(true);
      else setError({ kind: 'automatic' });
    } finally {
      setBusy(false);
    }
  };

  const forget = async () => {
    await pairingStorage.clear();
    setJustPaired(false);
  };

  if (paired) {
    return (
      <Card title={t('pairing.title')}>
        <div className="flex items-center gap-3 py-3">
          <CheckCircle2 className="h-5 w-5 shrink-0 text-success" />
          <div className="min-w-0 flex-1">
            <p className="text-sm font-medium">{justPaired ? t('pairing.done') : t('pairing.paired')}</p>
            <p className="text-[13px] text-muted-foreground">
              {t('pairing.pairedHint')}
            </p>
          </div>
          <Button variant="outline" onClick={() => void forget()}>
            <Link2Off className="h-4 w-4" />
            {t('pairing.forget')}
          </Button>
        </div>
      </Card>
    );
  }

  return (
    <Card
      title={t('pairing.start')}
      description={t('pairing.intro')}
    >
      <div className="py-3">
        <Button className="mb-3" disabled={busy} onClick={() => void pairAutomatically()}>
          {busy && <Loader2 className="h-4 w-4 animate-spin" />}
          {t('pairing.automatic')}
        </Button>
        <form
          className="flex gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            void pair();
          }}
        >
          <div className="relative">
            <Link2 className="pointer-events-none absolute start-2.5 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
            <Input
              value={code}
              onChange={(e) => setCode(e.target.value)}
              placeholder="XXXX-XXXX"
              dir="ltr"
              aria-label={t('pairing.code')}
              aria-invalid={error !== null}
              autoComplete="off"
              spellCheck={false}
              maxLength={20}
              className="w-44 ps-8 font-mono uppercase tracking-widest"
            />
          </div>
          <Button type="submit" disabled={busy || !code.trim()}>
            {busy && <Loader2 className="h-4 w-4 animate-spin" />}
            {t('pairing.pair')}
          </Button>
        </form>
        {error && (
          <p className="mt-2 text-sm text-destructive" role="alert">
            {pairingError(error)}
          </p>
        )}
      </div>
    </Card>
  );
}
