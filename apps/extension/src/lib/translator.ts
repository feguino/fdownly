import { LANGUAGES, language, type Language } from './language';

/** `{ section: { name: text } }`, with plural forms as `name_one`, `name_few`, … */
type Catalog = Record<string, Record<string, string>>;

type Leaf<C> = { [S in keyof C & string]: `${S}.${keyof C[S] & string}` }[keyof C & string];
type Key<C> = (Leaf<C> extends infer K ? (K extends `${infer Base}_${'one' | 'other'}` ? Base : K) : never) & string;

export type Translate<C> = (key: Key<C>, values?: Record<string, string | number>) => string;

/**
 * Keep a left-to-right value, such as "3.17 GB" or a host, in one piece inside
 * right-to-left text (Unicode FSI … PDI). Other languages need no marks.
 */
export function isolate(value: string): string {
  return LANGUAGES[language()].dir === 'rtl' ? `\u2068${value}\u2069` : value;
}

/**
 * `t()` for a set of catalogs shaped like the English one, using the app's
 * conventions: `{{name}}` placeholders, plural forms chosen by `count`, and
 * English for anything a language lacks.
 */
export function translator<C extends Catalog>(catalogs: Record<Language, Catalog>): Translate<C> {
  const find = (lang: Language, key: string, count: unknown): string | undefined => {
    const [section, name] = key.split('.');
    const texts = catalogs[lang][section] ?? {};
    if (typeof count !== 'number') return texts[name];
    return texts[`${name}_${new Intl.PluralRules(lang).select(count)}`] ?? texts[`${name}_other`];
  };
  return (key, values = {}) => {
    const text = find(language(), key, values.count) ?? find('en', key, values.count) ?? key;
    return text.replace(/\{\{(\w+)\}\}/g, (_, name: string) => isolate(String(values[name] ?? '')));
  };
}
