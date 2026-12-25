// The browser app page's words at run time, inlined into the app page as a
// classic script (the page's own script is an inline module, which can't
// import from the site's bundle).
//
// The page is built once per language and arrives in it: `<html lang>` says
// which. This is only for switching while the app runs, without a reload that
// would drop the session on screen. `L` in the graph, or the page's language
// link through the wasm, writes the new language to `<html lang>`; the page
// follows, rewording itself and moving the address to that language's page.
//
// `zoeI18n` is pure and tested in tables.test.ts; `zoeI18nPage` wires it to
// the document. `langs` is LANGS from site.ts: each language's prefix and tag.

/* exported zoeI18n, zoeI18nPage */

function zoeI18n(strings, langs) {
  const has = (o, k) => Object.prototype.hasOwnProperty.call(o, k);
  const known = (code) => has(strings, code) && has(langs, code);

  // A language from a tag: `zh`, `zh-CN`, `zh_TW`, `zh-Hans-CN`. Only the
  // primary subtag counts. `null` for a language without a table.
  function fromTag(tag) {
    const primary = String(tag || '')
      .split(/[-_.@]/)[0]
      .trim()
      .toLowerCase();
    return primary && known(primary) ? primary : null;
  }

  // A key's text in `lang`, values filled in. A plural picks its form by the
  // language's rules from `vars.n`. A word a language lacks falls back to
  // English; a placeholder with no value stays as written.
  function format(lang, key, vars = {}) {
    const table = known(lang) ? strings[lang] : strings.en;
    let text = has(table, key) ? table[key] : strings.en[key];
    if (text && typeof text === 'object') {
      const tag = known(lang) ? langs[lang].tag : 'en';
      const form = new Intl.PluralRules(tag).select(Number(vars.n ?? 0));
      text = text[form] ?? text.other;
    }
    if (typeof text !== 'string') return key;
    return text.replace(/\{(\w+)\}/g, (whole, name) => (has(vars, name) ? String(vars[name]) : whole));
  }

  // `pathname` in `lang`: whatever language prefix it has is swapped for
  // `lang`'s, so `/app/` and `/zh-cn/app/` are the same page in two languages.
  function pathFor(lang, pathname) {
    let rest = pathname;
    for (const { prefix } of Object.values(langs)) {
      if (prefix && (rest === `/${prefix}` || rest.startsWith(`/${prefix}/`))) {
        rest = rest.slice(prefix.length + 1) || '/';
        break;
      }
    }
    const prefix = known(lang) ? langs[lang].prefix : '';
    return prefix ? `/${prefix}${rest}` : rest;
  }

  return { fromTag, format, pathFor };
}

function zoeI18nPage(strings, langs) {
  const i18n = zoeI18n(strings, langs);
  const root = document.documentElement;
  let lang = i18n.fromTag(root.lang) ?? 'en';
  const listeners = [];
  const t = (key, vars) => i18n.format(lang, key, vars);
  const known = (l) => i18n.fromTag(l) === l;

  // Every element marked with a key: `data-i18n` its text, `data-i18n-html`
  // its markup (from our own table, never from a session), `data-i18n-title`
  // its tooltip, `data-i18n-content` a meta tag's content, `data-i18n-href` a
  // link to a page of the site, in the page's language. `data-lang-next`
  // names the language a switch goes to: with two, the other one.
  function apply() {
    document.title = t('docTitle');
    for (const el of document.querySelectorAll('[data-i18n]')) el.textContent = t(el.dataset.i18n);
    for (const el of document.querySelectorAll('[data-i18n-html]')) el.innerHTML = t(el.dataset.i18nHtml);
    for (const el of document.querySelectorAll('[data-i18n-title]')) el.title = t(el.dataset.i18nTitle);
    for (const el of document.querySelectorAll('[data-i18n-content]')) el.content = t(el.dataset.i18nContent);
    for (const el of document.querySelectorAll('[data-i18n-href]')) el.href = i18n.pathFor(lang, el.dataset.i18nHref);
    const next = Object.keys(langs).find((l) => l !== lang && known(l));
    for (const el of document.querySelectorAll('[data-lang-next]')) {
      el.dataset.langNext = langs[next].tag;
      el.lang = langs[next].tag;
      el.textContent = langs[next].name;
    }
  }

  function set(next) {
    if (!next || next === lang) return;
    lang = next;
    root.lang = langs[lang].tag;
    history.replaceState(history.state, '', i18n.pathFor(lang, location.pathname) + location.search + location.hash);
    apply();
    for (const f of listeners) f(lang);
  }

  // The wasm writes the new language to `<html lang>`.
  new MutationObserver(() => set(i18n.fromTag(root.lang))).observe(root, {
    attributes: true,
    attributeFilter: ['lang'],
  });

  return { t, lang: () => lang, onChange: (f) => listeners.push(f) };
}
