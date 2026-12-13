import { describe, expect, it } from 'vitest';
import { matchesExclusion, normalizeSiteRule, siteRuleForUrl } from './site-rules';

const m = (url: string, ...rules: string[]) => matchesExclusion(url, rules);

describe('exact hosts', () => {
  it('matches only that host', () => {
    expect(m('https://example.com/a', 'example.com')).toBe(true);
    expect(m('https://EXAMPLE.com/a', 'Example.COM')).toBe(true);
    expect(m('https://www.example.com/a', 'example.com')).toBe(false);
  });

  it('never matches lookalikes or substrings', () => {
    expect(m('https://example.com.evil.net/', 'example.com')).toBe(false);
    expect(m('https://notexample.com/', 'example.com')).toBe(false);
    expect(m('https://evil.net/?u=example.com', 'example.com')).toBe(false);
    expect(m('https://example.co/', 'example.com')).toBe(false);
  });

  it('accepts a trailing slash or a pasted page URL', () => {
    expect(m('https://example.com/x', 'https://example.com/')).toBe(true);
    expect(m('http://example.com/x', 'https://example.com/')).toBe(false);
  });
});

describe('wildcards', () => {
  it('*.host covers subdomains but not the apex', () => {
    expect(m('https://a.example.com/', '*.example.com')).toBe(true);
    expect(m('https://a.b.example.com/', '*.example.com')).toBe(true);
    expect(m('https://example.com/', '*.example.com')).toBe(false);
    expect(m('https://badexample.com/', '*.example.com')).toBe(false);
    expect(m('https://example.com/', '*.example.com', 'example.com')).toBe(true);
  });

  it('rejects wildcards anywhere else', () => {
    expect(normalizeSiteRule('ex*ample.com')).toBeNull();
    expect(normalizeSiteRule('*example.com')).toBeNull();
    expect(normalizeSiteRule('*.com')).toBeNull();
    expect(normalizeSiteRule('example.com/a*b')).toBeNull();
  });
});

describe('scheme, port and path', () => {
  it('scheme limits the rule', () => {
    expect(m('https://example.com/', 'https://example.com/*')).toBe(true);
    expect(m('http://example.com/', 'https://example.com/*')).toBe(false);
    expect(m('http://example.com/', '*://example.com')).toBe(true);
  });

  it('port must match when given', () => {
    expect(m('http://example.com:8080/', 'example.com:8080')).toBe(true);
    expect(m('http://example.com/', 'example.com:8080')).toBe(false);
    expect(m('http://example.com:8080/', 'example.com')).toBe(true);
  });

  it('paths are prefixes on segment boundaries', () => {
    expect(m('https://example.com/videos/1', 'example.com/videos/*')).toBe(true);
    expect(m('https://example.com/videos', 'example.com/videos/*')).toBe(false);
    expect(m('https://example.com/videos', 'example.com/videos')).toBe(true);
    expect(m('https://example.com/videos/1', 'example.com/videos')).toBe(true);
    expect(m('https://example.com/videos2', 'example.com/videos')).toBe(false);
    expect(m('https://example.com/music', 'example.com/videos/*')).toBe(false);
  });
});

describe('normalization', () => {
  it('stores a canonical form', () => {
    expect(normalizeSiteRule('  HTTPS://Example.COM/ ')).toBe('https://example.com');
    expect(normalizeSiteRule('*.Example.com')).toBe('*.example.com');
    expect(normalizeSiteRule('example.com/videos/*')).toBe('example.com/videos/*');
  });

  it('converts IDNs to punycode so both spellings match', () => {
    expect(normalizeSiteRule('bücher.de')).toBe('xn--bcher-kva.de');
    expect(m('https://xn--bcher-kva.de/', 'bücher.de')).toBe(true);
    expect(m('https://bücher.de/', 'xn--bcher-kva.de')).toBe(true);
  });

  it('rejects junk', () => {
    for (const bad of ['', '   ', 'two words.com', 'ftp://example.com', 'user@example.com', 'http://', '/path']) {
      expect(normalizeSiteRule(bad), bad).toBeNull();
    }
  });

  it('ignores invalid stored rules and non-web URLs', () => {
    expect(m('https://example.com/', 'not a rule', 'example.com')).toBe(true);
    expect(m('chrome://settings', 'settings')).toBe(false);
    expect(m('not a url', 'example.com')).toBe(false);
  });

  it('builds the popup rule from the current page', () => {
    expect(siteRuleForUrl('https://www.Example.com/a?b')).toBe('www.example.com');
    expect(siteRuleForUrl('http://localhost:3000/')).toBe('localhost:3000');
    expect(siteRuleForUrl('chrome://extensions')).toBeNull();
  });
});
