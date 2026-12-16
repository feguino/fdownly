/**
 * Download buttons while the page shows something in fullscreen.
 *
 * Only the fullscreen element and what is inside it can be clicked. Chrome
 * draws a popover above it, but the clicks go to the video. So the button moves
 * into the player for as long as it is fullscreen. A <video> that is fullscreen
 * by itself (the browser's own player) can't hold it, and gets no button.
 */

/** The fullscreen element, if it can hold the button. */
function container(): Element | null {
  const full = document.fullscreenElement;
  return full && !full.matches('video, iframe, object, embed') ? full : null;
}

/** Whether a button for `video` may show now. */
export function buttonAllowed(video: Element, showInFullscreen: boolean): boolean {
  if (!document.fullscreenElement) return true;
  return showInFullscreen && (container()?.contains(video) ?? false);
}

/** Put `host` where it can be seen and clicked: in the fullscreen player, or back on the page. */
export function placeHost(host: HTMLElement): void {
  const parent = container() ?? document.documentElement;
  if (host.parentElement !== parent) parent.appendChild(host);
}

/** Keep presses on `host` from also playing, pausing or leaving the player around it. */
export function shieldPlayer(host: HTMLElement): void {
  for (const type of ['pointerdown', 'pointerup', 'mousedown', 'mouseup', 'click', 'dblclick', 'keydown', 'keyup']) {
    host.addEventListener(type, (e) => e.stopPropagation());
  }
}
