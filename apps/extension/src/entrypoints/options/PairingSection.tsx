import { useEffect, useState } from 'react';
import { CheckCircle, Key, Loader, Unlink } from '@/components/icons';
import { Button, Input } from '@/components/ui';
import { FDownlyClient } from '@/lib/api-client';
import { pairingStorage, settingsStorage } from '@/lib/storage';
import { Card } from './Card';

/**
 * Pair this browser with the desktop app: the user types the one-time code
 * shown in FDownly → Settings → Browser integration, and we keep the token it
 * returns in local extension storage.
 */

const ERRORS: Record<string, string> = {
  wrong_code: "That code isn't right. Check it in FDownly and try again.",
  no_active_code: 'No pairing code is active. In FDownly, click Pair browser to get a new one.',
};

export function PairingSection() {
  const [paired, setPaired] = useState<boolean | null>(null);
  const [code, setCode] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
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
        setError(`FDownly isn't reachable on port ${port}. Start the app and check the port.`);
        return;
      }
      const result = await client.pair(trimmed);
      if (result.success) {
        setCode('');
        setJustPaired(true);
      } else {
        setError(ERRORS[result.error ?? ''] ?? `Pairing failed: ${result.error}`);
      }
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
      <Card title="Pairing">
        <div className="flex items-center gap-3 py-3">
          <CheckCircle className="h-5 w-5 shrink-0 text-success" />
          <div className="min-w-0 flex-1">
            <p className="text-sm font-medium">{justPaired ? 'Paired with FDownly' : 'This browser is paired'}</p>
            <p className="text-[13px] text-muted-foreground">
              To disconnect every browser at once, use Disconnect browsers in FDownly's Settings.
            </p>
          </div>
          <Button variant="outline" onClick={() => void forget()}>
            <Unlink className="h-4 w-4" />
            Forget pairing
          </Button>
        </div>
      </Card>
    );
  }

  return (
    <Card
      title="Pair this browser"
      description="In FDownly, open Settings, then Browser integration, and click Pair browser. Enter the code it shows. Until then, downloads stay in the browser."
    >
      <div className="py-3">
        <form
          className="flex gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            void pair();
          }}
        >
          <div className="relative">
            <Key className="pointer-events-none absolute start-2.5 top-1/2 h-4 w-4 -translate-y-1/2 text-muted-foreground" />
            <Input
              value={code}
              onChange={(e) => setCode(e.target.value)}
              placeholder="XXXX-XXXX"
              aria-label="Pairing code"
              aria-invalid={error !== null}
              autoComplete="off"
              spellCheck={false}
              maxLength={20}
              className="w-44 ps-8 font-mono uppercase tracking-widest"
            />
          </div>
          <Button type="submit" disabled={busy || !code.trim()}>
            {busy && <Loader className="h-4 w-4 animate-spin" />}
            Pair
          </Button>
        </form>
        {error && (
          <p className="mt-2 text-sm text-destructive" role="alert">
            {error}
          </p>
        )}
      </div>
    </Card>
  );
}
