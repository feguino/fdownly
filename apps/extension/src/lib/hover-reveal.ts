/**
 * Shows a download button only while the mouse is on its video.
 *
 * - Moving the mouse over the video (or the button) shows the button and
 *   restarts a 5 s timer; when it runs out without movement, the button hides.
 * - Leaving the video hides it at once. The button counts as part of the video,
 *   with a small margin, so the mouse can cross the gap between them.
 * - It stays while its menu is open, while the mouse rests on it, and while it
 *   has keyboard focus (Tab reaches it even when hidden).
 *
 * Positions are compared with rectangles rather than event targets: players
 * cover their <video> with controls and overlays that receive the events.
 */

export const IDLE_MS = 5000;
/** Pixels around the button that still count as on it (covers the 8 px gap to the video). */
const REACH = 12;

const inside = (r: DOMRect | null | undefined, x: number, y: number, pad = 0) =>
  !!r && r.width > 0 && r.height > 0 &&
  x >= r.left - pad && x <= r.right + pad && y >= r.top - pad && y <= r.bottom + pad;

export class HoverReveal {
  private x = -1;
  private y = -1;
  private shown = false;
  private focused = false;
  private destroyed = false;
  private timer?: number;
  private frame?: number;

  /**
   * @param host   The positioned overlay host (its box is the button's).
   * @param pill   The button; gets the `show` class while visible.
   * @param area   The video's box on screen, or null when there is none.
   * @param busy   True while the button must stay (e.g. its menu is open).
   */
  constructor(
    private host: HTMLElement,
    private pill: HTMLElement,
    private area: () => DOMRect | null,
    private busy: () => boolean,
  ) {
    document.addEventListener('pointermove', this.onPointer, { capture: true, passive: true });
    document.addEventListener('pointerdown', this.onPointer, { capture: true, passive: true });
    document.addEventListener('wheel', this.onWheel, { capture: true, passive: true });
    document.addEventListener('mouseout', this.onOut, true);
    pill.addEventListener('focusin', this.onFocusIn);
    pill.addEventListener('focusout', this.onFocusOut);
  }

  /** Decide again, e.g. after the menu closed or the video changed. */
  check(): void {
    if (this.destroyed) return;
    const onButton = this.onButton();
    if (onButton || inside(this.area(), this.x, this.y)) {
      this.show();
      this.arm();
    } else if (!this.held()) {
      this.hide();
    }
  }

  destroy(): void {
    if (this.destroyed) return;
    this.destroyed = true;
    clearTimeout(this.timer);
    this.timer = undefined;
    if (this.frame !== undefined) {
      cancelAnimationFrame(this.frame);
      this.frame = undefined;
    }
    document.removeEventListener('pointermove', this.onPointer, true);
    document.removeEventListener('pointerdown', this.onPointer, true);
    document.removeEventListener('wheel', this.onWheel, true);
    document.removeEventListener('mouseout', this.onOut, true);
    this.pill.removeEventListener('focusin', this.onFocusIn);
    this.pill.removeEventListener('focusout', this.onFocusOut);
    this.hide();
  }

  private onPointer = (e: PointerEvent) => {
    this.x = e.clientX;
    this.y = e.clientY;
    this.later();
  };

  /** Scrolling with the wheel is mouse activity too; the video may move under the pointer. */
  private onWheel = () => this.later();

  /** The pointer left the window. */
  private onOut = (e: MouseEvent) => {
    if (e.relatedTarget) return;
    this.x = this.y = -1;
    if (!this.held()) this.hide();
  };

  private onFocusIn = (e: FocusEvent) => {
    if (this.destroyed) return;
    // Only keyboard focus holds it: a click also focuses the button, and the
    // button must still hide when the mouse leaves afterwards.
    if (!(e.target as Element).matches?.(':focus-visible')) return;
    this.focused = true;
    this.show();
  };

  private onFocusOut = (e: FocusEvent) => {
    if (this.pill.contains(e.relatedTarget as Node | null)) return;
    this.focused = false;
    this.check();
  };

  /** One decision per frame, however fast the events come. */
  private later() {
    if (this.destroyed || this.frame !== undefined) return;
    this.frame = requestAnimationFrame(() => {
      this.frame = undefined;
      this.check();
    });
  }

  private arm() {
    clearTimeout(this.timer);
    this.timer = window.setTimeout(() => {
      this.timer = undefined;
      if (!this.held() && !this.onButton()) this.hide();
    }, IDLE_MS);
  }

  private held() {
    return this.focused || this.busy();
  }

  /** Only a visible button counts: the hidden one keeps its place but must not reveal itself. */
  private onButton() {
    return this.shown && this.host.style.display !== 'none' && inside(this.host.getBoundingClientRect(), this.x, this.y, REACH);
  }

  private show() {
    if (this.shown) return;
    this.shown = true;
    this.pill.classList.add('show');
  }

  private hide() {
    clearTimeout(this.timer);
    this.timer = undefined;
    if (!this.shown) return;
    this.shown = false;
    this.pill.classList.remove('show');
  }
}
