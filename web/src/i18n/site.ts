// The site's languages and how a page finds its own. Astro routes each
// language under its own prefix (English at the root, Chinese under /zh-cn/),
// set up by Starlight's `locales` in astro.config.mjs, which also passes them
// to Astro's i18n routing. A hand-built page reads its language from
// `Astro.currentLocale` and renders in it at build time.
//
// The prefixes here and in astro.config.mjs must agree; `tables.test.ts` checks
// them against runtime.js, which the app page uses to move between them.

/** Per language: the URL prefix (Starlight's locale key), `<html lang>`, and its own name. */
export const LANGS = {
  en: { prefix: '', tag: 'en', name: 'English' },
  zh: { prefix: 'zh-cn', tag: 'zh-CN', name: '简体中文' },
} as const;

export type Lang = keyof typeof LANGS;
export const ALL = Object.keys(LANGS) as Lang[];

/** The language of a page, from `Astro.currentLocale` (`en`, `zh-cn`, or none). */
export function langOf(locale: string | undefined): Lang {
  const found = ALL.find((l) => LANGS[l].prefix === locale?.toLowerCase());
  return found ?? 'en';
}

/** `path` (from the root, as English has it) in `lang`: `/app/` → `/zh-cn/app/`. */
export function localized(lang: Lang, path: string): string {
  const prefix = LANGS[lang].prefix;
  return prefix ? `/${prefix}${path}` : path;
}

/** Every other language, to link to. */
export function others(lang: Lang): Lang[] {
  return ALL.filter((l) => l !== lang);
}

type Strings = Record<string, unknown>;

/**
 * A word for the page as built: `lang`'s text for `key`, English where it has
 * none, `{name}` values filled in. Plurals are the runtime's (the page script
 * picks the form by count); a page only builds plain words.
 */
export function word<T extends Record<Lang, Strings>>(
  strings: T,
  lang: Lang,
  key: keyof T['en'] & string,
  vars: Record<string, string> = {},
): string {
  const own = strings[lang] as Strings;
  const text = (Object.prototype.hasOwnProperty.call(own, key) ? own[key] : strings.en[key]) as unknown;
  if (typeof text !== 'string') throw new Error(`${String(key)} is not a plain word`);
  return text.replace(/\{(\w+)\}/g, (whole, name) => (Object.prototype.hasOwnProperty.call(vars, name) ? vars[name] : whole));
}
