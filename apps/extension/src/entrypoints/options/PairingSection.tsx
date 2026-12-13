import { useEffect, useState } from 'react';
import { KeyRound, CheckCircle, Loader2, Unlink } from 'lucide-react';
import { FDownlyClient } from '@/lib/api-client';
import { pairingStorage, settingsStorage } from '@/lib/storage';

/**
 * Pair this browser with the desktop app: the user types the one-time code
 * shown in FDownly → Settings → Browser integration, and we keep the token it
 * returns in local extension storage.
 */

const ERRORS: Record<string, string> = {
  wrong_code: 'That code is not right. Check it in FDownly and try again.',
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
        setError(`FDownly is not reachable on port ${port}. Start the app and check the port.`);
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

  return (
    <section className="mb-8">
      <h2 className="flex items-center gap-2 text-lg font-semibold mb-4">
        <KeyRound className="w-5 h-5" />
        Pairing
      </h2>

      <div className="space-y-4 bg-card border rounded-lg p-4">
        {paired ? (
          <div className="flex items-center justify-between gap-4">
            <div className="flex items-center gap-2 text-green-600 dark:text-green-400">
              <CheckCircle className="w-5 h-5" />
              <div>
                <p className="font-medium">{justPaired ? 'Paired with FDownly' : 'This browser is paired'}</p>
                <p className="text-sm text-muted-foreground">
                  To disconnect every browser, use Disconnect browsers in FDownly's Settings.
                </p>
              </div>
            </div>
            <button
              onClick={forget}
              className="flex items-center gap-2 px-3 py-1.5 text-sm border rounded-md hover:bg-muted transition-colors shrink-0"
            >
              <Unlink className="w-4 h-4" />
              Forget pairing
            </button>
          </div>
        ) : (
          <>
            <div>
              <p className="font-medium">Connect this browser to FDownly</p>
              <p className="text-sm text-muted-foreground">
                In FDownly, open Settings → Browser integration and click <strong>Pair browser</strong>.
                Enter the code it shows here. Until then, downloads stay in the browser.
              </p>
            </div>
            <form
              className="flex gap-2"
              onSubmit={(e) => {
                e.preventDefault();
                void pair();
              }}
            >
              <input
                type="text"
                value={code}
                onChange={(e) => setCode(e.target.value)}
                placeholder="XXXX-XXXX"
                aria-label="Pairing code"
                autoComplete="off"
                spellCheck={false}
                maxLength={20}
                className="w-40 px-3 py-1.5 text-sm font-mono uppercase tracking-widest bg-background border rounded-md focus:outline-none focus:ring-2 focus:ring-primary/50"
              />
              <button
                type="submit"
                disabled={busy || !code.trim()}
                className="flex items-center gap-2 px-4 py-1.5 text-sm bg-primary text-primary-foreground rounded-md hover:bg-primary/90 disabled:opacity-50 transition-colors"
              >
                {busy && <Loader2 className="w-4 h-4 animate-spin" />}
                Pair
              </button>
            </form>
            {error && (
              <p className="text-sm text-destructive" role="alert">
                {error}
              </p>
            )}
          </>
        )}
      </div>
    </section>
  );
}
