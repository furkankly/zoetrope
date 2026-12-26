// The prose translations: the README and the docs pages. Prose can't be paired
// sentence by sentence the way a table can, so these hold what can be checked:
// the commands and links match the English, the wording follows the glossary,
// every docs page has a translation, and a translation says which English it
// was made from, so a change to the English is noticed.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync } from 'node:fs';
import { cjkLatinGaps, glossaryZh } from './checks.ts';

const repo = new URL('../../../', import.meta.url);
const docs = new URL('../content/docs/', import.meta.url);
const read = (base: URL, name: string) => readFileSync(new URL(name, base), 'utf8');

/** A translation: the English it follows, and where both live. */
type Pair = { base: URL; english: string; translated: string; site?: boolean };

const GUIDES = readdirSync(new URL('guides/', docs)).filter((f) => f.endsWith('.md') || f.endsWith('.mdx'));
const PAIRS: Pair[] = [
  { base: repo, english: 'README.md', translated: 'README.zh-CN.md' },
  ...GUIDES.map((f) => ({ base: docs, english: `guides/${f}`, translated: `zh-cn/guides/${f}`, site: true })),
];

// Each README links to the others in its first lines; those links differ on
// purpose.
const SELF_LINKS = /^https:\/\/github\.com\/furkankly\/zoetrope\/blob\/main\/README(\.[\w-]+)?\.md$/;

const fences = (md: string) => [...md.matchAll(/^```[^\n]*\n[\s\S]*?^```/gm)].map((m) => m[0]);
const withoutFences = (md: string) => fences(md).reduce((s, f) => s.replace(f, ''), md);
const headings = (md: string) => withoutFences(md).match(/^#{1,6} .*$/gm) ?? [];

/**
 * A link as the English writes it: a translation points at the same page in
 * its own language (`/zh-cn/app/` for `/app`, the Chinese site for the site),
 * and a heading's anchor on the site is in its own words, checked on its own
 * below.
 */
function normal(url: string): string {
  let u = url.replace(/^https:\/\/zoetrope\.furkankly\.dev\/zh-cn(?=\/|$|#)/, 'https://zoetrope.furkankly.dev');
  if (u.startsWith('https://zoetrope.furkankly.dev')) u = u.replace(/#.*$/, '');
  if (u.startsWith('/')) u = u.replace(/^\/zh-cn(?=\/|$|#)/, '').replace(/#.*$/, '') || '/';
  return u.length > 1 ? u.replace(/\/$/, '') : u;
}
const rawLinks = (md: string) =>
  [...withoutFences(md).matchAll(/\]\(([^)\s]+)\)|(?:href|src)="([^"]+)"/g)].map((m) => m[1] ?? m[2]);
const links = (md: string) => rawLinks(md).filter((url) => !SELF_LINKS.test(url)).map(normal).sort();

/** A heading's anchor, the way Astro writes it (github-slugger). */
const slug = (heading: string) =>
  heading
    .replace(/^#+ /, '')
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\p{M}\s_-]/gu, '')
    .replace(/ /g, '-');

/** The prose of a Markdown file: no code, no tags, no link targets. */
function prose(md: string): string {
  return md
    .replace(/^```[\s\S]*?^```/gm, ' ')
    .replace(/`[^`\n]*`/g, ' ')
    .replace(/<!--[\s\S]*?-->/g, ' ')
    .replace(/<[^>]+>/g, ' ')
    .replace(/\]\([^)]*\)/g, ']');
}

test('every docs page has a Chinese translation', () => {
  const zh = readdirSync(new URL('zh-cn/guides/', docs));
  assert.deepEqual(zh.sort(), [...GUIDES].sort());
});

for (const { base, english: englishName, translated: name, site } of PAIRS) {
  const english = read(base, englishName);
  const translated = read(base, name);

  test(`${name} keeps every code block of the English as is`, () => {
    assert.deepEqual(fences(translated), fences(english));
  });

  test(`${name} keeps every link and image of the English`, () => {
    assert.deepEqual(links(translated), links(english));
  });

  test(`${name} keeps the English's sections`, () => {
    const levels = (md: string) => headings(md).map((h) => h.split(' ')[0]);
    assert.deepEqual(levels(translated), levels(english));
  });

  if (site) {
    test(`${name} links within the Chinese site, to anchors that exist`, () => {
      for (const url of rawLinks(translated).filter((u) => u.startsWith('/'))) {
        const english = rawLinks(read(base, englishName)).some((u) => u === url);
        // A link straight to an English page is fine where the English names
        // that language's page too (the language section's `/app`).
        assert.ok(url.startsWith('/zh-cn/') || english, `${name} links to ${url}, outside /zh-cn/`);
        const [path, anchor] = url.split('#');
        const page = path.match(/^\/zh-cn\/(guides\/[\w-]+)\/?$/)?.[1];
        if (!page || !anchor) continue;
        const target = read(docs, `zh-cn/${page}.md`);
        assert.ok(headings(target).some((h) => slug(h) === decodeURIComponent(anchor)), `${name}: no heading for #${anchor} in ${page}`);
      }
    });
  }

  test(`${name} avoids the words the glossary rules out`, () => {
    const text = prose(translated);
    for (const term of glossaryZh()) {
      for (const avoid of term.avoid ?? []) {
        assert.ok(!text.includes(avoid), `${name} uses "${avoid}"; the glossary says "${term.zh}" for "${term.en}"`);
      }
    }
  });

  test(`${name} puts a space between Chinese and a Latin word`, () => {
    const gaps = prose(translated)
      .split('\n')
      .flatMap((line, i) => cjkLatinGaps(line).map((gap) => `line ${i + 1}: ${gap}`));
    assert.deepEqual(gaps, []);
  });

  // Not a failure: an English edit shouldn't wait on a translation. In CI it
  // shows as a warning on the pull request.
  test(`${name} says which English it was made from`, () => {
    const marker = translated.match(/<!-- translated from (\S+) sha256:([0-9a-f]{12}) -->/);
    assert.ok(marker, `${name} needs a line like <!-- translated from ${englishName} sha256:<12 hex> -->`);
    assert.equal(marker[1], englishName, `${name} names the wrong English`);
    const now = createHash('sha256').update(english).digest('hex').slice(0, 12);
    if (marker[2] !== now) {
      const message = `${englishName} changed since ${name} was translated (sha256:${marker[2]}, now sha256:${now}). Bring the translation up to date, then set its marker to sha256:${now}.`;
      const file = new URL(name, base).pathname.replace(repo.pathname, '');
      console.warn(process.env.GITHUB_ACTIONS ? `::warning file=${file}::${message}` : `warning: ${message}`);
    }
  });
}
