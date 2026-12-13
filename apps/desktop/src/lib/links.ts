/** Where the app's help, issue and release links go. */
export const GITHUB_REPO = "feguino/fdownly";
export const REPO_URL = `https://github.com/${GITHUB_REPO}`;
export const DOCS_URL = `${REPO_URL}/tree/main/docs`;
export const HELP_URL = `${REPO_URL}#readme`;
export const NEW_ISSUE_URL = `${REPO_URL}/issues/new`;
export const RELEASES_URL = `${REPO_URL}/releases/latest`;
/** FDownly sponsorship page. */
export const SPONSORS_URL = "https://ko-fi.com/feguens";

const isTauri = () =>
  typeof window !== "undefined" &&
  (window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

/** Open a web page in the user's browser. Only http(s) links are opened. */
export async function openExternal(url: string): Promise<void> {
  if (!/^https?:\/\//i.test(url)) return;
  if (isTauri()) {
    const { open } = await import("@tauri-apps/plugin-shell");
    await open(url);
  } else {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}
