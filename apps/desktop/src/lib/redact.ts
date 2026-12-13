/**
 * Remove secrets from text that may be shown, persisted or copied
 * (design.md §10.4, §11.3): URL query strings and fragments (often tokens),
 * URL user-info, and `password=`/`token=`-style pairs.
 */
export function redact(text: string): string {
  return text
    .replace(/\b([a-z][a-z0-9+.-]*:\/\/)([^\s/@]+@)?([^\s?#]*)(\?[^\s#]*)?(#\S*)?/gi, (_m, scheme: string, user: string | undefined, rest: string, query?: string, hash?: string) =>
      `${scheme}${user ? "…@" : ""}${rest}${query ? "?…" : ""}${hash ? "#…" : ""}`
    )
    .replace(/\b(password|passwd|pwd|token|secret|api[_-]?key|auth)(\s*[=:]\s*)("[^"]*"|'[^']*'|\S+)/gi, "$1$2…");
}
