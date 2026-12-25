// The site's tables of words (the app page, the landing page), held to what
// src/i18n holds the terminal's to, and the runtime the app page switches with.
// Run with `node --test` (Node 22.18+ runs TypeScript as is).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { table as app } from './app.ts';
import { table as landing } from './landing.ts';
import { ALL, LANGS, localized, type Lang } from './site.ts';
import type { Plural, Table } from './table.ts';
import { cjkLatinGaps, glossaryZh, says, stripForGlossary } from './checks.ts';

const TABLES = [app, landing] as unknown as Table<Record<string, string | Plural>>[];
const OTHERS = ALL.filter((l) => l !== 'en') as Exclude<Lang, 'en'>[];
const forms = (v: unknown): string[] => (typeof v === 'string' ? [v] : Object.values(v as object));
const placeholders = (s: string) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
/** Every tag of an HTML string, attributes included, in order. */
const tags = (s: string) => [...s.matchAll(/<\/?[a-z]+\b[^>]*>/g)].map((m) => m[0]);
const tagName = (tag: string) => tag.match(/^<\/?([a-z]+)/)![1];

// The runtime is a classic script for the page; evaluate it to test it.
const runtime = readFileSync(new URL('./runtime.js', import.meta.url), 'utf8');
const zoeI18n = new Function(`${runtime}\nreturn zoeI18n;`)() as (s: unknown, langs: typeof LANGS) => {
  fromTag(tag: string): string | null;
  format(lang: string, key: string, vars?: Record<string, unknown>): string;
  pathFor(lang: string, pathname: string): string;
};
const i18n = zoeI18n(app.strings, LANGS);

for (const t of TABLES) {
  const en = t.strings.en;
  const KEYS = Object.keys(en);
  const copy = (lang: Exclude<Lang, 'en'>) => t.strings[lang] as Record<string, unknown>;

  test(`${t.name}: every language has exactly the keys English has`, () => {
    for (const lang of OTHERS) assert.deepEqual(Object.keys(copy(lang)).sort(), [...KEYS].sort(), lang);
  });

  test(`${t.name}: a plural stays a plural, with an \`other\` form`, () => {
    for (const lang of OTHERS) {
      for (const key of KEYS) {
        const [e, x] = [en[key], copy(lang)[key]];
        assert.equal(typeof x, typeof e, `${lang}.${key}`);
        if (typeof e === 'object') {
          assert.ok('one' in e && 'other' in e, `en.${key} needs one and other`);
          assert.ok(typeof (x as { other?: string }).other === 'string', `${lang}.${key} needs other`);
        }
      }
    }
  });

  test(`${t.name}: every form keeps exactly the placeholders of English`, () => {
    for (const lang of OTHERS) {
      for (const key of KEYS) {
        const want = [...new Set(forms(en[key]).flatMap(placeholders))].sort();
        for (const form of forms(copy(lang)[key])) {
          const got = [...new Set(placeholders(form))].sort();
          // A plural form may leave out `{n}` (English's `one` says "1" in
          // words in some languages); every other placeholder must be there.
          assert.deepEqual(got.filter((p) => p !== 'n'), want.filter((p) => p !== 'n'), `${lang}.${key}: ${form}`);
        }
      }
    }
  });

  // A word not declared as HTML is set as text, so `<uuid>` in it is shown as
  // written; only a declared key's tags are tags.
  test(`${t.name}: HTML only where declared, with the same tags as English`, () => {
    for (const key of Object.keys(t.html)) {
      const allowed = t.html[key] ?? [];
      for (const tag of forms(en[key]).flatMap(tags)) {
        assert.ok(allowed.includes(tagName(tag)), `en.${key} holds ${tag}, not declared in its table's html`);
      }
      for (const lang of OTHERS) {
        for (const [i, form] of forms(copy(lang)[key]).entries()) {
          const english = forms(en[key]);
          assert.deepEqual(tags(form), tags(english[Math.min(i, english.length - 1)]), `${lang}.${key}`);
        }
      }
    }
  });

  test(`${t.name}: no word is left in English by accident`, () => {
    for (const lang of OTHERS) {
      for (const key of KEYS) {
        const english = JSON.stringify(copy(lang)[key]) === JSON.stringify(en[key]);
        const listed = t.sameAsEnglish[lang].includes(key) || t.pending[lang].includes(key);
        assert.ok(!english || listed, `${lang}.${key} is still English`);
        assert.ok(english || !t.pending[lang].includes(key), `${lang}.${key} is translated but still listed as pending`);
      }
    }
  });

  test(`${t.name}: Chinese keeps the glossary, and avoids the words it rules out`, () => {
    for (const term of glossaryZh()) {
      for (const key of KEYS) {
        const zh = forms(copy('zh')[key]);
        const pairs = forms(en[key]).map((e, i) => [e, zh[Math.min(i, zh.length - 1)]]);
        for (const [e, z] of pairs) {
          if (says(stripForGlossary(e), term.en, term.unless)) {
            assert.ok(z.includes(term.zh), `zh.${key}: the English says "${term.en}", so it should use "${term.zh}": ${z}`);
          }
          for (const avoid of term.avoid ?? []) {
            assert.ok(!z.includes(avoid), `zh.${key} uses "${avoid}"; the glossary says "${term.zh}" for "${term.en}"`);
          }
        }
      }
    }
  });

  test(`${t.name}: Chinese puts a space between Chinese and a Latin word`, () => {
    for (const key of KEYS) {
      for (const form of forms(copy('zh')[key])) {
        const text = form.replace(/<br\s*\/?>/g, '\n').replace(/<[^>]+>/g, '');
        assert.deepEqual(cjkLatinGaps(text), [], `zh.${key}: ${form}`);
      }
    }
  });
}

test('a tag reads as the language the terminal reads it as', () => {
  // The same cases as `reads_tags_from_posix_and_browsers` in src/i18n/mod.rs.
  for (const tag of ['zh', 'zh-CN', 'zh_CN.UTF-8', 'zh-Hans-CN', 'ZH_tw', 'zh_CN@pinyin']) {
    assert.equal(i18n.fromTag(tag), 'zh', tag);
  }
  for (const tag of ['en', 'en_US.UTF-8', 'en-GB']) assert.equal(i18n.fromTag(tag), 'en', tag);
  for (const tag of ['C', 'C.UTF-8', 'POSIX', 'fr_FR.UTF-8', '', '__proto__', 'constructor']) {
    assert.equal(i18n.fromTag(tag), null, tag);
  }
});

test("every language's tag reads back as that language", () => {
  for (const lang of ALL) assert.equal(i18n.fromTag(LANGS[lang].tag), lang);
});

test('a switch moves the address to the same page in the other language', () => {
  for (const path of ['/', '/app/', '/guides/usage/']) {
    for (const from of ALL) {
      for (const to of ALL) {
        assert.equal(i18n.pathFor(to, localized(from, path)), localized(to, path), `${from} → ${to}: ${path}`);
      }
    }
  }
  // A prefix only counts as a whole segment.
  assert.equal(i18n.pathFor('zh', '/zh-cnx/'), '/zh-cn/zh-cnx/');
});

test('the prefixes match the locales Starlight routes', () => {
  const config = readFileSync(new URL('../../astro.config.mjs', import.meta.url), 'utf8');
  for (const lang of ALL) {
    const { prefix, tag } = LANGS[lang];
    const key = prefix ? `'${prefix}'` : 'root';
    assert.ok(config.includes(`${key}: { label: '${LANGS[lang].name}', lang: '${tag}' }`), `astro.config.mjs lacks ${key} for ${lang}`);
  }
});

test('words fill their values, plurals by the language, English as fallback', () => {
  assert.equal(i18n.format('en', 'files', { n: 1 }), '1 file');
  assert.equal(i18n.format('en', 'files', { n: 3 }), '3 files');
  assert.equal(i18n.format('zh', 'files', { n: 1 }), '1 个文件');
  assert.equal(i18n.format('en', 'errNoSessionsIn', { name: 'repo' }), 'No sessions in repo');
  assert.equal(i18n.format('en', 'errNoSessionsIn'), 'No sessions in {name}');
  assert.equal(i18n.format('fr', 'cancel'), 'Cancel');
});
