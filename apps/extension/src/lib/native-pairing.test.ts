import { beforeEach, describe, expect, it, vi } from 'vitest';

const stored = new Map<string, unknown>();
vi.mock('wxt/storage', () => ({
  storage: {
    getItem: async (key: string) => stored.get(key) ?? null,
    setItem: async (key: string, value: unknown) => void stored.set(key, value),
    removeItem: async (key: string) => void stored.delete(key),
    watch: () => () => {},
  },
}));

const sendNativeMessage = vi.fn();
vi.stubGlobal('browser', { runtime: { sendNativeMessage } });

const { pairWithDesktop, retryPairing } = await import('./native-pairing');
const { pairingStorage, settingsStorage } = await import('./storage');

const TOKEN = 'a'.repeat(64);

beforeEach(() => {
  stored.clear();
  sendNativeMessage.mockReset();
});

describe('pairing through native messaging', () => {
  it('keeps the token and the port the app gives', async () => {
    sendNativeMessage.mockResolvedValue({ success: true, port: 7900, token: TOKEN });
    await pairingStorage.setAutoPairPending();
    expect(await pairWithDesktop()).toEqual({ success: true });
    expect(sendNativeMessage).toHaveBeenCalledWith('com.feguens.fdownly', { type: 'pair' });
    expect(await pairingStorage.get()).toBe(TOKEN);
    expect((await settingsStorage.get()).port).toBe(7900);
    expect(await pairingStorage.autoPairPending()).toBe(false);
  });

  it('reports a missing app and keeps nothing', async () => {
    sendNativeMessage.mockRejectedValue(new Error('Specified native messaging host not found.'));
    expect(await pairWithDesktop()).toEqual({ success: false, error: 'no_helper' });
    expect(await pairingStorage.get()).toBeNull();
  });

  it('passes on what the app refused, and ignores a malformed reply', async () => {
    sendNativeMessage.mockResolvedValue({ success: false, error: 'not_set_up' });
    expect(await pairWithDesktop()).toEqual({ success: false, error: 'not_set_up' });
    sendNativeMessage.mockResolvedValue({ success: true, port: 7899, token: 'short' });
    expect(await pairWithDesktop()).toEqual({ success: false, error: 'bad_reply' });
    sendNativeMessage.mockResolvedValue({ success: true, port: 70000, token: TOKEN });
    expect(await pairWithDesktop()).toEqual({ success: false, error: 'bad_reply' });
    expect(await pairingStorage.get()).toBeNull();
  });
});

describe('retrying at a browser start', () => {
  beforeEach(() => sendNativeMessage.mockResolvedValue({ success: true, port: 7899, token: TOKEN }));

  it('pairs when the extension came before the app', async () => {
    await pairingStorage.setAutoPairPending();
    await retryPairing();
    expect(await pairingStorage.get()).toBe(TOKEN);
  });

  it('leaves a forgotten or revoked pairing alone', async () => {
    await retryPairing();
    expect(sendNativeMessage).not.toHaveBeenCalled();
    await pairingStorage.set('b'.repeat(64));
    await retryPairing();
    expect(sendNativeMessage).not.toHaveBeenCalled();
  });
});
