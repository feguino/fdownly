import { afterEach, expect, test, vi } from 'vitest';
import { SocialOverlay } from './social-overlay';

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

/** A page playing one YouTube video, with just enough DOM for the overlay. */
function stubPage() {
  vi.useFakeTimers();
  const video = Object.assign(new EventTarget(), {
    getBoundingClientRect: () => ({ left: 10, top: 10, right: 650, bottom: 370, width: 640, height: 360 }),
    closest: () => null,
  });
  const querySelectorAll = vi.fn(() => [video]);
  const elements: EventTarget[] = [];
  const element = () => {
    const el = Object.assign(new EventTarget(), {
      style: {}, append: vi.fn(), appendChild: vi.fn(), remove: vi.fn(), setAttribute: vi.fn(),
      classList: { toggle: vi.fn(), remove: vi.fn() }, attachShadow: () => ({ appendChild: vi.fn() }),
      offsetWidth: 120, offsetHeight: 30,
    });
    elements.push(el);
    return el;
  };
  const doc = Object.assign(new EventTarget(), {
    hidden: false, createElement: element, createElementNS: element, documentElement: element(), querySelectorAll,
  });
  const win = Object.assign(new EventTarget(), { setTimeout });
  vi.stubGlobal('window', win);
  vi.stubGlobal('document', doc);
  vi.stubGlobal('location', new URL('https://www.youtube.com/watch?v=test'));
  vi.stubGlobal('innerWidth', 1024);
  vi.stubGlobal('innerHeight', 768);
  vi.stubGlobal('getComputedStyle', () => ({ objectFit: 'fill' }));
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  vi.stubGlobal('requestAnimationFrame', (fn: FrameRequestCallback) => setTimeout(fn, 16));
  vi.stubGlobal('cancelAnimationFrame', clearTimeout);
  const pill = () => elements.find((el) => (el as HTMLElement).className === 'pill')!;
  return { doc, win, querySelectorAll, pill };
}

test('resting on the button looks the video up once, passing over it does not', () => {
  const { pill } = stubPage();
  const sendMessage = vi.fn(() => Promise.resolve({ success: true }));
  vi.stubGlobal('browser', { runtime: { sendMessage } });
  const overlay = new SocialOverlay(vi.fn(), () => false);
  vi.advanceTimersByTime(50);

  pill().dispatchEvent(new Event('pointerenter'));
  vi.advanceTimersByTime(50);
  pill().dispatchEvent(new Event('pointerleave'));
  vi.advanceTimersByTime(500);
  expect(sendMessage).not.toHaveBeenCalled();

  for (let i = 0; i < 2; i++) {
    pill().dispatchEvent(new Event('pointerenter'));
    vi.advanceTimersByTime(200);
    pill().dispatchEvent(new Event('pointerleave'));
  }
  expect(sendMessage).toHaveBeenCalledOnce();
  expect(sendMessage).toHaveBeenCalledWith({
    type: 'social-resolve', url: 'https://www.youtube.com/watch?v=test', prefetch: true,
  });
  overlay.destroy();
});

test('social overlay stays idle, refreshes on events and releases pending work', () => {
  const { doc, win, querySelectorAll } = stubPage();
  const overlay = new SocialOverlay(vi.fn(), () => false);
  vi.advanceTimersByTime(5000);
  expect(querySelectorAll).toHaveBeenCalledTimes(1);
  for (let i = 0; i < 50; i++) doc.dispatchEvent(new Event('scroll'));
  vi.advanceTimersByTime(150);
  expect(querySelectorAll).toHaveBeenCalledTimes(2);
  doc.hidden = true;
  doc.dispatchEvent(new Event('visibilitychange'));
  doc.dispatchEvent(new Event('playing'));
  overlay.refresh();
  vi.advanceTimersByTime(5000);
  expect(querySelectorAll).toHaveBeenCalledTimes(2);
  doc.hidden = false;
  doc.dispatchEvent(new Event('visibilitychange'));
  win.dispatchEvent(new Event('resize'));
  vi.advanceTimersByTime(50);
  expect(querySelectorAll).toHaveBeenCalledTimes(3);
  doc.dispatchEvent(new Event('scroll'));
  overlay.destroy();
  win.dispatchEvent(new Event('resize'));
  vi.advanceTimersByTime(500);
  expect(querySelectorAll).toHaveBeenCalledTimes(3);
});
