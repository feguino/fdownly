import { useLayoutEffect, useSyncExternalStore } from 'react';
import { LANGUAGES, language, onLanguageChange } from '@/lib/language';

/**
 * Draws the page in the app's language and again when it changes: call it in the
 * page's top component, whose children then read `t()` anew. Also sets the
 * page's language, direction and font.
 */
export function usePageLanguage() {
  const current = useSyncExternalStore(onLanguageChange, language);
  useLayoutEffect(() => {
    const root = document.documentElement;
    const { dir, font } = LANGUAGES[current];
    root.lang = current;
    root.dir = dir;
    if (font) root.style.setProperty('--font-sans', font);
    else root.style.removeProperty('--font-sans');
  }, [current]);
  return current;
}
