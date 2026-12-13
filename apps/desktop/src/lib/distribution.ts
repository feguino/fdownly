/**
 * How this copy of FDownly was installed.
 *
 * The backend sets `window.__FDOWNLY_DISTRIBUTION__` before the page loads
 * (src-tauri/src/msix.rs). "msix" means the Microsoft Store package: the
 * Store delivers updates, and its policy forbids pointing users to another
 * download, so the GitHub update check and its buttons are hidden.
 */

declare global {
  interface Window {
    __FDOWNLY_DISTRIBUTION__?: 'msix' | 'direct';
  }
}

export const isMsixPackage: boolean =
  typeof window !== 'undefined' && window.__FDOWNLY_DISTRIBUTION__ === 'msix';

/** False when updates come from the Microsoft Store instead of GitHub. */
export const canCheckForUpdates: boolean = !isMsixPackage;
