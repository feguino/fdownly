import { expect, it, vi } from 'vitest';
import { getFDownlyClient } from '@/lib/api-client';

vi.mock('wxt/storage', () => ({ storage: { getItem: async () => 'token' } }));

it('takes callbacks that are added after the client was first used', async () => {
  vi.stubGlobal('browser', { runtime: { getManifest: () => ({ version: '0' }) } });
  const fetch = vi.fn(async (url: string) => new Response('', { status: url.endsWith('/ping') ? 200 : 401 }));
  vi.stubGlobal('fetch', fetch);
  const onUnauthorized = vi.fn();

  const client = getFDownlyClient({ port: 1234 });
  expect(getFDownlyClient({ onUnauthorized })).toBe(client);

  expect(await client.checkAccess()).toBe('unpaired');
  expect(onUnauthorized).toHaveBeenCalledOnce();
  expect(fetch.mock.calls[0][0]).toBe('http://localhost:1234/ping');
});
