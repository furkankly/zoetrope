// What the translation tests share: the glossary, and the checks that apply to
// any Chinese text, a table's words or the README's prose.

import { readFileSync } from 'node:fs';

/**
 * A glossary entry: the English term, its Chinese word, words Chinese must not
 * use for it, and English phrases where the term means something else (`live
 * in` is the verb), which the check skips.
 */
export type Term = { en: string; zh: string; avoid?: string[]; unless?: string[]; note?: string };

/** The Chinese glossary, shared with the terminal UI's tests in src/i18n. */
export function glossaryZh(): Term[] {
  return JSON.parse(readFileSync(new URL('../../../src/i18n/glossary.zh.json', import.meta.url), 'utf8'));
}

/**
 * English as the glossary reads it: without paths (`~/.codex/sessions` names a
 * folder, not a session), placeholders, or what sits in `<b>`, `<kbd>` and
 * `<code>`, which hold names and keys.
 */
export function stripForGlossary(english: string): string {
  return english
    .replace(/<(b|kbd|code)>.*?<\/\1>/g, ' ')
    .replace(/\S*\/\S*/g, ' ')
    .replace(/\{\w+\}/g, ' ');
}

/** Whether English `text` says `term` as whole words, a plural included. */
export function says(text: string, term: string, unless: string[] = []): boolean {
  let lower = text.toLowerCase();
  for (const phrase of unless) lower = lower.replaceAll(phrase, ' ');
  const words = lower.split(/[^\p{L}\p{N}]+/u).filter(Boolean);
  const want = term.split(' ');
  return words.some((_, i) => want.every((t, j) => words[i + j] === t || words[i + j] === `${t}s`));
}

const CJK = /[㐀-䶿一-鿿]/;
const LATIN = /[A-Za-z]/;

/** Each place a Chinese character touches a Latin letter, as the two chars. */
export function cjkLatinGaps(text: string): string[] {
  const chars = [...text];
  const gaps: string[] = [];
  for (let i = 1; i < chars.length; i++) {
    const [a, b] = [chars[i - 1], chars[i]];
    if ((CJK.test(a) && LATIN.test(b)) || (LATIN.test(a) && CJK.test(b))) gaps.push(a + b);
  }
  return gaps;
}
