import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { HoverReveal, IDLE_MS } from './hover-reveal';

const rect = (left: number, top: number, width: number, height: number) =>
  ({ left, top, width, height, right: left + width, bottom: top + height }) as DOMRect;

/** Video at 0,0 640×360; button just below its right edge. */
const VIDEO = rect(0, 0, 640, 360);
const BUTTON = rect(500, 368, 140, 32);

let doc: EventTarget;
let pill: EventTarget & { classList: { has(c: string): boolean; add(c: string): void; remove(c: string): void }; contains(n: unknown): boolean };
let host: { style: { display: string }; getBoundingClientRect: () => DOMRect };
let busy = false;
let reveal: HoverReveal;

const shown = () => pill.classList.has('show');
const move = (x: number, y: number) => {
  doc.dispatchEvent(Object.assign(new Event('pointermove'), { clientX: x, clientY: y }));
  vi.advanceTimersByTime(16);
};

beforeEach(() => {
  vi.useFakeTimers();
  doc = new EventTarget();
  const set = new Set<string>();
  const classes = { has: (c: string) => set.has(c), add: (c: string) => void set.add(c), remove: (c: string) => void set.delete(c) };
  pill = Object.assign(new EventTarget(), { classList: classes, contains: () => false });
  host = { style: { display: 'block' }, getBoundingClientRect: () => BUTTON };
  busy = false;
  vi.stubGlobal('document', doc);
  vi.stubGlobal('window', { setTimeout });
  vi.stubGlobal('requestAnimationFrame', (fn: FrameRequestCallback) => setTimeout(fn, 16));
  vi.stubGlobal('cancelAnimationFrame', clearTimeout);
  reveal = new HoverReveal(host as unknown as HTMLElement, pill as unknown as HTMLElement, () => VIDEO, () => busy);
});

afterEach(() => {
  reveal.destroy();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

test('hidden until the mouse moves over the video', () => {
  expect(shown()).toBe(false);
  move(700, 100);
  expect(shown()).toBe(false);
  move(300, 200);
  expect(shown()).toBe(true);
});

test('hides after 5 seconds without movement, and moving brings it back', () => {
  move(300, 200);
  vi.advanceTimersByTime(IDLE_MS - 100);
  expect(shown()).toBe(true);
  move(310, 200); // restarts the timer
  vi.advanceTimersByTime(IDLE_MS - 100);
  expect(shown()).toBe(true);
  vi.advanceTimersByTime(200);
  expect(shown()).toBe(false);
  move(320, 200);
  expect(shown()).toBe(true);
});

test('hides at once when the mouse leaves the video', () => {
  move(300, 200);
  move(300, 600);
  expect(shown()).toBe(false);
});

test('hides when the mouse leaves the window', () => {
  move(300, 200);
  doc.dispatchEvent(Object.assign(new Event('mouseout'), { relatedTarget: null }));
  expect(shown()).toBe(false);
});

test('the gap and the button count as the video, but only while visible', () => {
  move(600, 300);
  move(600, 364); // the 8 px gap between video and button
  expect(shown()).toBe(true);
  move(560, 380); // on the button
  expect(shown()).toBe(true);
  vi.advanceTimersByTime(IDLE_MS * 2); // resting on the button keeps it
  expect(shown()).toBe(true);
  move(200, 600);
  expect(shown()).toBe(false);
  move(560, 380); // the hidden button's place does not reveal it
  expect(shown()).toBe(false);
});

test('stays while its menu is open, then follows the mouse again', () => {
  move(300, 200);
  busy = true;
  move(300, 600);
  vi.advanceTimersByTime(IDLE_MS * 2);
  expect(shown()).toBe(true);
  busy = false;
  reveal.check();
  expect(shown()).toBe(false);
});

test('keyboard focus shows it and keeps it; a mouse click focus does not', () => {
  // Event.target is set by dispatch, so pin it with an own property.
  const focusIn = (visible: boolean) => {
    const e = new Event('focusin');
    Object.defineProperty(e, 'target', { value: { matches: (q: string) => visible && q === ':focus-visible' } });
    pill.dispatchEvent(e);
  };
  focusIn(false); // a click
  expect(shown()).toBe(false);
  focusIn(true); // Tab
  expect(shown()).toBe(true);
  vi.advanceTimersByTime(IDLE_MS * 2);
  expect(shown()).toBe(true);
  pill.dispatchEvent(Object.assign(new Event('focusout'), { relatedTarget: null }));
  expect(shown()).toBe(false);
});

test('one check per frame however many events arrive', () => {
  const getRect = vi.spyOn(host, 'getBoundingClientRect');
  move(300, 200); // now visible, so later checks measure the button
  getRect.mockClear();
  for (let i = 0; i < 20; i++) {
    doc.dispatchEvent(Object.assign(new Event('pointermove'), { clientX: 300 + i, clientY: 200 }));
  }
  vi.advanceTimersByTime(16);
  expect(getRect).toHaveBeenCalledTimes(1);
});

test('destroy removes its listeners', () => {
  move(300, 200);
  expect(shown()).toBe(true);

  reveal.destroy();
  expect(shown()).toBe(false);
  move(300, 200);
  expect(shown()).toBe(false);
});
