// What every table of the site's words declares, so one set of tests
// (tables.test.ts) holds them all to the same rules.

import type { Lang } from './site.ts';

export type Plural = { one: string; other: string };

/** A language's copy of English: the same keys, a plural as `{ one?, other }`. */
export type Copy<E> = { [K in keyof E]: E[K] extends string ? string : { one?: string; other: string } };

export type Table<E extends Record<string, string | Plural>> = {
  /** Its name in test messages. */
  name: string;
  strings: { en: E } & { [L in Exclude<Lang, 'en'>]: Copy<E> };
  /** Keys whose text is HTML, and the tags each may hold: the same ones as its English. */
  html: Partial<Record<keyof E & string, string[]>>;
  /** Words that read the same as English on purpose, per language. */
  sameAsEnglish: Record<Exclude<Lang, 'en'>, (keyof E & string)[]>;
  /** Words waiting for a translation, written in English until then. */
  pending: Record<Exclude<Lang, 'en'>, (keyof E & string)[]>;
};
