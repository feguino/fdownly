/** Texts drawn on web pages. Kept apart and small: this loads on every page. */
import ptBR from '@/locales/pt-BR/page.json';
import de from '@/locales/de/page.json';
import hi from '@/locales/hi/page.json';
import id from '@/locales/id/page.json';
import ar from '@/locales/ar/page.json';
import en from '@/locales/en/page.json';
import es from '@/locales/es/page.json';
import fa from '@/locales/fa/page.json';
import fr from '@/locales/fr/page.json';
import ru from '@/locales/ru/page.json';
import zhCN from '@/locales/zh-CN/page.json';
import { translator } from './translator';

export const t = translator<typeof en>({ en, es, fa, fr, ru, 'zh-CN': zhCN, 'pt-BR': ptBR, de, hi, id, ar });

/** Errors the app words in English (crates/fdownly-core/src/social.rs), and ours. */
const KNOWN_ERRORS: Array<[RegExp, Parameters<typeof t>[0]]> = [
  [/no downloadable video found|no video in the page/i, 'error.noVideo'],
  [/live stream has not started yet/i, 'error.notStarted'],
  [/quality is no longer offered/i, 'error.qualityGone'],
  [/yt-dlp took too long/i, 'error.tooSlow'],
  [/yt-dlp is needed/i, 'error.needsTool'],
];

/** An error for the user. Technical ones, such as "HTTP 403", stay as they are. */
export function errorText(error: string | undefined): string {
  if (!error) return t('error.unknown');
  const known = KNOWN_ERRORS.find(([pattern]) => pattern.test(error));
  return known ? t(known[1]) : error;
}

/** A quality as the app labels it: "360p · single file" → "360p · un solo archivo". */
export function formatLabel(label: string): string {
  return label
    .replace(/· single file$/, `· ${t('format.singleFile')}`)
    .replace(/(^|· )original$/i, (_, start: string) => start + t('format.original'))
    .replace(/^Unknown$/, t('format.unknown'));
}
