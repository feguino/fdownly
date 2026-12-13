/**
 * Site exclusion rules (upstream #17).
 *
 * One matcher for every place the extension decides whether to act on a page:
 * download interception, video overlays, stream detection and the popup.
 *
 * Rule syntax (case-insensitive, IDNs accepted):
 *
 * | Rule                      | Matches                                          |
 * |---------------------------|--------------------------------------------------|
 * | `example.com`             | exactly example.com (not www.example.com)        |
 * | `*.example.com`           | subdomains only (a.example.com, a.b.example.com) |
 * | `https://example.com`     | only https pages on example.com                  |
 * | `example.com/videos/*`    | example.com pages whose path starts /videos/     |
 * | `example.com/videos`      | /videos and anything below /videos/              |
 * | `example.com:8080`        | only that port; without a port any port matches  |
 *
 * Hosts are compared whole, never as substrings: `example.com` does not match
 * `example.com.evil.net` or `notexample.com`.
 */

export interface SiteRule {
  scheme: 'http' | 'https' | null;
  /** Punycode, lowercase, without the `*.`. */
  host: string;
  subdomainsOnly: boolean;
  port: string | null;
  /** Path prefix; `null` = any path. */
  path: string | null;
  /** `true`: path is a prefix (`/videos/*`); `false`: exact path or below it. */
  pathWildcard: boolean;
}

const SCHEME_RE = /^(https?|\*):\/\//i;

/** Parse one rule; `null` if it is not valid. */
export function parseSiteRule(raw: string): SiteRule | null {
  let text = raw.trim();
  if (!text || /\s/.test(text)) return null;

  let scheme: SiteRule['scheme'] = null;
  const schemeMatch = SCHEME_RE.exec(text);
  if (schemeMatch) {
    const s = schemeMatch[1].toLowerCase();
    scheme = s === '*' ? null : (s as 'http' | 'https');
    text = text.slice(schemeMatch[0].length);
  } else if (text.includes('://')) {
    return null; // ftp://, chrome://, …
  }

  const slash = text.indexOf('/');
  let hostPart = slash === -1 ? text : text.slice(0, slash);
  let pathPart = slash === -1 ? '' : text.slice(slash);

  let subdomainsOnly = false;
  if (hostPart.startsWith('*.')) {
    subdomainsOnly = true;
    hostPart = hostPart.slice(2);
  }
  if (!hostPart || hostPart.includes('*') || hostPart.includes('@')) return null;

  let parsed: URL;
  try {
    parsed = new URL(`http://${hostPart}/`);
  } catch {
    return null;
  }
  const host = parsed.hostname.replace(/\.$/, '');
  if (!host || (subdomainsOnly && !host.includes('.') && host !== 'localhost')) return null;

  let pathWildcard = false;
  if (pathPart.endsWith('*')) {
    pathWildcard = true;
    pathPart = pathPart.slice(0, -1);
  }
  if (pathPart.includes('*') || pathPart.includes('?') || pathPart.includes('#')) return null;
  // "/" or "/*" alone means any path.
  const path = pathPart === '' || pathPart === '/' ? null : pathPart;

  return {
    scheme,
    host,
    subdomainsOnly,
    port: parsed.port || null,
    path,
    pathWildcard: path === null ? false : pathWildcard,
  };
}

/** Canonical text for a rule, as stored; `null` if invalid. */
export function normalizeSiteRule(raw: string): string | null {
  const rule = parseSiteRule(raw);
  if (!rule) return null;
  return (
    (rule.scheme ? `${rule.scheme}://` : '') +
    (rule.subdomainsOnly ? '*.' : '') +
    rule.host +
    (rule.port ? `:${rule.port}` : '') +
    (rule.path ?? '') +
    (rule.pathWildcard ? '*' : '')
  );
}

function hostMatches(rule: SiteRule, host: string): boolean {
  if (rule.subdomainsOnly) return host.endsWith(`.${rule.host}`);
  return host === rule.host;
}

function pathMatches(rule: SiteRule, pathname: string): boolean {
  if (rule.path === null) return true;
  if (rule.pathWildcard || rule.path.endsWith('/')) return pathname.startsWith(rule.path);
  return pathname === rule.path || pathname.startsWith(`${rule.path}/`);
}

export function ruleMatchesUrl(rule: SiteRule, url: URL): boolean {
  const scheme = url.protocol.replace(':', '');
  if (scheme !== 'http' && scheme !== 'https') return false;
  if (rule.scheme && rule.scheme !== scheme) return false;
  if (!hostMatches(rule, url.hostname.replace(/\.$/, ''))) return false;
  if (rule.port && rule.port !== url.port) return false;
  return pathMatches(rule, url.pathname);
}

/** Is this page URL excluded by any rule? Invalid rules and URLs never match. */
export function matchesExclusion(url: string | undefined | null, rules: readonly string[]): boolean {
  if (!url || rules.length === 0) return false;
  let parsed: URL;
  try {
    parsed = new URL(url);
  } catch {
    return false;
  }
  return rules.some((raw) => {
    const rule = parseSiteRule(raw);
    return rule !== null && ruleMatchesUrl(rule, parsed);
  });
}

/** The rule the popup's "disable on this site" adds: the exact host. */
export function siteRuleForUrl(url: string): string | null {
  try {
    const parsed = new URL(url);
    if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') return null;
    return normalizeSiteRule(parsed.host);
  } catch {
    return null;
  }
}
