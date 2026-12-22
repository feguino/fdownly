import nativeHost from '../../native-host.json';
import { pairingStorage, settingsStorage } from '@/lib/storage';
import type { PairResult } from '@/lib/api-client';

/**
 * Pair without a code: ask the FDownly app on this computer through native
 * messaging. The browser starts the app only for FDownly's own extension, and
 * only where the app has registered itself (it does at every start).
 *
 * `error` is `no_helper` when the app is not installed or not registered here
 * (portable copies, the Microsoft Store build, Opera): pair with a code then.
 */
export async function pairWithDesktop(): Promise<PairResult> {
  let reply: unknown;
  try {
    reply = await browser.runtime.sendNativeMessage(nativeHost.name, { type: 'pair' });
  } catch {
    return { success: false, error: 'no_helper' };
  }
  const { success, port, token, error } = (reply ?? {}) as {
    success?: boolean; port?: unknown; token?: unknown; error?: string;
  };
  if (!success) return { success: false, error: error || 'no_helper' };
  if (typeof port !== 'number' || !Number.isInteger(port) || port < 1 || port > 65535 ||
      typeof token !== 'string' || !/^[0-9a-f]{64}$/.test(token)) {
    return { success: false, error: 'bad_reply' };
  }
  const settings = await settingsStorage.get();
  if (settings.port !== port) await settingsStorage.update({ port });
  await pairingStorage.set(token);
  return { success: true };
}

/**
 * At a browser start: pair if the extension was installed before the app and
 * has not paired since. A forgotten or revoked pairing never retries.
 */
export async function retryPairing(): Promise<void> {
  if (await pairingStorage.get()) return;
  if (await pairingStorage.autoPairPending()) await pairWithDesktop();
}
