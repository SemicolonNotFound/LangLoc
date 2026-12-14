// LangLoc window. Plain JavaScript with no build step: the files in this folder are exactly what runs.
// Rust (app/src/lib.rs) only reads and writes files; everything you see is built here.
'use strict';

const invoke = (cmd, args) => window.__TAURI__.core.invoke(cmd, args);
const dialog = () => window.__TAURI__.dialog;

const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const esc = s => String(s ?? '').replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
const base = p => p.split(/[\\/]/).pop();
const dirOf = p => p.replace(/[\\/][^\\/]*$/, '');
const join = (dir, name) => dir + (dir.includes('\\') ? '\\' : '/') + name;
const fold = s => String(s ?? '').normalize('NFD').replace(/\p{Diacritic}/gu, '').toLowerCase();
const slug = s => String(s ?? '').normalize('NFC').replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-+|-+$/g, '') || 'project';
const store = {
  get: (k, d) => { try { return JSON.parse(localStorage.getItem(k)) ?? d; } catch { return d; } },
  set: (k, v) => localStorage.setItem(k, JSON.stringify(v)),
};
const me = () => store.get('author', '');

// ---------- interface texts: i18n/ui.langloc, a LangLoc file translated with LangLoc itself

let UI = null;
let uiLang = 'en';

function t(key, vars) {
  const e = UI?.entries[key];
  let s = e?.texts[uiLang]?.text || e?.texts.en?.text || key;
  if (vars) s = s.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? vars[k] : m));
  return s;
}

const bcp = c => String(c).replace(/_/g, '-');
function langName(code, inLang = uiLang) {
  try { return new Intl.DisplayNames([bcp(inLang)], { type: 'language' }).of(bcp(code)) || code; } catch { return code; }
}
const endonym = code => langName(code, code);
const RTL = /^(ar|he|fa|ur|yi|ps|sd|ug|ckb|dv)\b/i;

function pickUiLang() {
  const have = Object.keys(UI.languages);
  const want = [store.get('uiLang'), ...navigator.languages].filter(Boolean).map(bcp);
  for (const w of want) {
    const hit = have.find(h => bcp(h).toLowerCase() === w.toLowerCase()) || have.find(h => bcp(h).split('-')[0] === w.split('-')[0]);
    if (hit) return hit;
  }
  return 'en';
}

function applyUiLang() {
  document.documentElement.lang = bcp(uiLang);
  document.documentElement.dir = RTL.test(uiLang) ? 'rtl' : 'ltr';
  $('.skip').textContent = t('a11y.skip');
  const sel = $('#ui-lang');
  sel.setAttribute('aria-label', t('top.uiLang'));
  sel.innerHTML = Object.keys(UI.languages).map(c => `<option value="${esc(c)}" ${c === uiLang ? 'selected' : ''}>${esc(endonym(c))}</option>`).join('');
  $('#ui-lang-icon').innerHTML = icon('globe');
  $('#back').innerHTML = icon('back');
  $('#back').setAttribute('aria-label', t('top.back'));
  $('#back').title = t('top.back');
}

// ---------- icons (inline so they follow the text colour)

const ICONS = {
  back: '<path d="M15 18l-6-6 6-6"/>',
  file: '<path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5"/>',
  folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  export: '<path d="M12 3v12M7 8l5-5 5 5"/><path d="M5 15v4a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-4"/>',
  send: '<path d="M4 12l16-8-6 16-3-7z"/><path d="M11 13l9-9"/>',
  inbox: '<path d="M3 13l3-8h12l3 8v6a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z"/><path d="M3 13h5l1 3h6l1-3h5"/>',
  book: '<path d="M4 5a2 2 0 0 1 2-2h14v16H6a2 2 0 0 0-2 2z"/><path d="M4 21V5"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="M20 20l-3.5-3.5"/>',
  x: '<path d="M6 6l12 12M18 6L6 18"/>',
  copy: '<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15V5a2 2 0 0 1 2-2h8"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>',
  alert: '<path d="M12 3l10 18H2z"/><path d="M12 10v4M12 17h.01"/>',
  up: '<path d="M6 15l6-6 6 6"/>',
  down: '<path d="M6 9l6 6 6-6"/>',
  globe: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>',
  edit: '<path d="M4 20h4L19 9l-4-4L4 16z"/>',
  check: '<path d="M5 12l5 5 9-10"/>',
  bulb: '<path d="M9 18h6M10 21h4"/><path d="M12 3a6 6 0 0 0-4 10.5c.7.7 1 1.5 1 2.5h6c0-1 .3-1.8 1-2.5A6 6 0 0 0 12 3z"/>',
};
const icon = n => `<svg class="icon" viewBox="0 0 24 24" aria-hidden="true" focusable="false">${ICONS[n]}</svg>`;

// ---------- state

const S = { path: null, pack: null, view: 'home', lang: null, ref: null, filter: 'all', cat: '', q: '', cur: null, dirty: false, merged: null };
const main = () => $('#view');
/** dev: the project itself. translator / reviewer: a file someone sent to work on one language. */
const role = () => ({ translation: 'translator', review: 'reviewer' })[S.pack?.purpose] || 'dev';
const reviewing = () => role() === 'reviewer' && S.lang === S.pack.language;
const isSource = () => S.lang === S.pack.source_language;

// ---------- saving: automatic, shortly after each change

let saveTimer = null;
function changed() {
  S.dirty = true;
  setSaved('saving');
  clearTimeout(saveTimer);
  saveTimer = setTimeout(save, 700);
}
async function save() {
  clearTimeout(saveTimer);
  if (!S.dirty || !S.path) return true;
  S.dirty = false;
  try {
    await invoke('save_pack', { path: S.path, pack: S.pack });
    if (!S.dirty) setSaved('saved');
    return true;
  } catch (e) {
    S.dirty = true;
    setSaved('error');
    toast(t('save.error', { error: e }), 'error');
    return false;
  }
}
function setSaved(state) {
  const el = $('#saved');
  el.dataset.state = state || '';
  el.innerHTML = state ? (state === 'saved' ? icon('check') : '') + esc(t('save.' + state)) : '';
}

// ---------- small pieces: toasts, modals, recent files

function toast(msg, kind = 'info') {
  const el = document.createElement('div');
  el.className = 'toast ' + kind;
  el.setAttribute('role', kind === 'error' ? 'alert' : 'status');
  el.innerHTML = `<span>${esc(msg)}</span><button class="icon-btn sm" aria-label="${esc(t('common.close'))}">${icon('x')}</button>`;
  el.querySelector('button').onclick = () => el.remove();
  $('#toasts').append(el);
  setTimeout(() => el.remove(), kind === 'error' ? 10000 : 5000);
}

/** Opens a modal form. Resolves to { value, data, form } with the button pressed, or null when dismissed. */
function modal({ title, body, ok, cancel = t('common.cancel'), extra = '', onOpen, wide }) {
  const d = $('#dlg');
  d.returnValue = '';
  d.classList.toggle('wide', !!wide);
  d.innerHTML = `<form method="dialog" class="modal">
      <h2>${esc(title)}</h2>
      <div class="modal-body">${body}</div>
      <div class="modal-actions">${extra}<span class="spacer"></span>
        ${cancel ? `<button class="btn" value="cancel" formnovalidate>${esc(cancel)}</button>` : ''}
        ${ok ? `<button class="btn primary" value="ok">${esc(ok)}</button>` : ''}
      </div></form>`;
  d.showModal();
  onOpen?.(d);
  return new Promise(res => d.addEventListener('close', () => {
    const v = d.returnValue;
    const form = d.querySelector('form');
    res(v && v !== 'cancel' ? { value: v, data: new FormData(form), form } : null);
  }, { once: true }));
}

const recent = () => store.get('recent', []);
function addRecent(p) { store.set('recent', [p, ...recent().filter(x => x !== p)].slice(0, 8)); }
function forgetRecent(p) { store.set('recent', recent().filter(x => x !== p)); }

// ---------- the pack: what a text's state is, names of things

function status(e, L) {
  const tx = e.texts[L];
  if (!tx || !tx.text) return 'todo';
  if (tx.fuzzy) return 'review'; // gettext's "needs a look"
  const from = tx.from && e.texts[tx.from];
  if (L !== S.pack.source_language && from && tx.from_text != null && from.text !== tx.from_text) return 'review';
  return 'done';
}
const suggestionsOf = (e, L) => e.texts[L]?.suggestions || [];

function nameOf(code) { return S.pack?.languages[code]?.name || endonym(code); }

function catLabel(id) {
  if (!id) return t('ed.general');
  const L = S.pack.languages;
  for (const c of [S.ref, S.lang, S.pack.source_language]) {
    const n = c && L[c]?.categories?.[id];
    if (n) return n;
  }
  return id;
}

/** Keys someone working on language L sees: internal categories are only for the original. */
function keysFor(L) {
  const p = S.pack;
  if (L === p.source_language) return Object.keys(p.entries);
  const hidden = new Set(p.categories.filter(c => c.internal).map(c => c.id));
  return Object.keys(p.entries).filter(k => !hidden.has(p.entries[k].category));
}

function progress(L) {
  const r = { done: 0, review: 0, todo: 0, total: 0, suggest: 0 };
  for (const k of keysFor(L)) {
    const e = S.pack.entries[k];
    r[status(e, L)]++;
    r.total++;
    if (suggestionsOf(e, L).length) r.suggest++;
  }
  return r;
}

/** Placeholders the game fills in: {name}, {0}, %s, %1$d, $name$ (browser extensions). */
const VAR = /\{[^{}\s]+\}|%(\d+\$)?[-+ 0#]*\d*(\.\d+)?[sdifuxXeEgGc@]|\$[A-Za-z0-9_]+\$/g;
const varsIn = s => [...new Set(String(s ?? '').match(VAR) || [])];
const varName = v => v.replace(/^[{$%]|[}$]$/g, '');
const seg = 'Segmenter' in Intl ? new Intl.Segmenter() : null;
const charCount = s => (seg ? [...seg.segment(s)].length : [...s].length); // what a person counts as characters, emoji included

/** A short fingerprint of the original texts, to know whether they changed since the last version sent. */
function sourceHash(p) {
  let h = 0x811c9dc5;
  for (const [k, e] of Object.entries(p.entries)) {
    for (const ch of k + '\u0000' + (e.texts[p.source_language]?.text || '') + '\u0001') {
      h ^= ch.codePointAt(0);
      h = Math.imul(h, 0x01000193) >>> 0;
    }
  }
  return h.toString(16);
}
const bump = v => { const n = String(v || '0.1.0').split('.').map(x => parseInt(x, 10) || 0); n[2] = (n[2] || 0) + 1; return n.slice(0, 3).join('.'); };

// ---------- navigation

async function go(view) {
  if (S.view === 'editor' && view !== 'editor') await save();
  S.view = view;
  render();
  main().scrollTop = 0;
  main().focus({ preventScroll: true });
}

function setTop(title, subtitle) {
  $('#title').textContent = title || 'LangLoc';
  $('#subtitle').textContent = subtitle || '';
  $('#back').hidden = S.view === 'home';
  document.title = title ? `${title} · LangLoc` : 'LangLoc';
}

function render() {
  ({ home: viewHome, project: viewProject, editor: viewEditor, conflicts: viewConflicts, guide: viewGuide })[S.view]();
}

// ---------- home

function viewHome() {
  setTop();
  setSaved('');
  const r = recent();
  main().innerHTML = `
  <div class="home">
    <div class="hero">
      <img src="logo.svg" alt="" width="76" height="76">
      <h1>LangLoc</h1>
      <p class="lead">${esc(t('home.tagline'))}</p>
    </div>
    <div class="cards">
      <button class="card action" data-act="open">
        <span class="card-icon">${icon('file')}</span>
        <strong>${esc(t('home.open'))}</strong>
        <span class="muted">${esc(t('home.open.desc'))}</span>
        <span class="formats">.langloc · JSON · CSV · PO · XLIFF · ARB</span>
      </button>
      <button class="card action" data-act="import">
        <span class="card-icon">${icon('folder')}</span>
        <strong>${esc(t('home.import'))}</strong>
        <span class="muted">${esc(t('home.import.desc'))}</span>
      </button>
    </div>
    <button class="guide-link" data-act="guide">${icon('book')}<span><strong>${esc(t('guide.title'))}</strong><span class="muted">${esc(t('guide.teaser'))}</span></span></button>
    ${r.length ? `<section class="recent">
      <h2>${esc(t('home.recent'))}</h2>
      <ul>${r.map(p => `<li>
        <button class="row" data-act="open-recent" data-path="${esc(p)}">${icon('file')}<span><strong>${esc(base(p))}</strong><span class="path">${esc(p)}</span></span></button>
        <button class="icon-btn" data-act="forget" data-path="${esc(p)}" aria-label="${esc(t('home.forget', { name: base(p) }))}" title="${esc(t('home.forget', { name: base(p) }))}">${icon('x')}</button>
      </li>`).join('')}</ul>
    </section>` : ''}
  </div>`;
}

async function openFile(p) {
  if (!/\.langloc$/i.test(p)) return importFlow(p);
  try {
    S.pack = await invoke('open_pack', { path: p });
    S.path = p;
    S.dirty = false;
    addRecent(p);
    go('project');
  } catch (e) {
    toast(String(e), 'error');
  }
}

async function pickAndOpen() {
  const types = await invoke('file_types').catch(() => ['langloc']);
  const p = await dialog().open({ multiple: false, filters: [{ name: t('home.supported'), extensions: types }, { name: 'LangLoc', extensions: ['langloc'] }] });
  if (p) openFile(p);
}

const FORMAT_NAMES = { catalog: 'catalog.json', json: 'JSON', arb: 'ARB (Flutter)', chrome: 'messages.json', csv: 'CSV', records: 'JSON', po: 'Gettext PO', xliff: 'XLIFF' };
const langLabel = c => `${esc(endonym(c))} <span class="muted">${esc(langName(c))}</span> <code>${esc(c)}</code>`;

/** Import a game file or folder: say what it holds, let the dev confirm or correct, then save the project. */
async function importFlow(path) {
  if (!path) {
    path = await dialog().open({ directory: true, title: t('import.pick') });
    if (!path) return;
  }
  let scan;
  try { scan = await invoke('scan', { path }); } catch (e) { return toast(String(e), 'error'); }
  if (scan.kind === 'none') return toast(t('import.none'), 'error');

  const kind = scan.kind;
  const table = kind === 'csv' || kind === 'records';
  const noSourceFile = kind === 'po' || kind === 'xliff'; // the original lives inside each file
  const lone = !table && kind !== 'catalog' && !scan.languages.length; // a file whose name says no language
  const head = `<p class="format-line"><span class="badge">${esc(FORMAT_NAMES[kind] || kind)}</span> <code class="path">${esc(base(scan.file))}</code></p>`;
  let body;
  if (kind === 'catalog') {
    body = `${head}<p>${esc(t('import.catalog', { n: scan.languages.length }))}</p>
      <ul class="plain">${scan.languages.map(c => `<li>${langLabel(c)}${c === scan.source ? ` <span class="badge">${esc(t('project.original'))}</span>` : ''}</li>`).join('')}</ul>`;
  } else if (table) {
    const m = scan.mapping || { key: '', context: null, langs: {}, records: '' };
    const keyOpts = (kind === 'records' && m.key === '' ? `<option value="">${esc(t('import.objectKey'))}</option>` : '') +
      scan.fields.map(f => `<option value="${esc(f)}" ${f === m.key ? 'selected' : ''}>${esc(f)}</option>`).join('');
    body = `${head}<p>${esc(t('import.table'))}</p>
      <div class="grid2">
        <label class="field"><span>${esc(t('import.key'))}</span><select name="key">${keyOpts}</select></label>
        <label class="field"><span>${esc(t('import.context'))}</span><select name="context"><option value="">${esc(t('import.noContext'))}</option>
          ${scan.fields.map(f => `<option value="${esc(f)}" ${f === m.context ? 'selected' : ''}>${esc(f)}</option>`).join('')}</select></label>
      </div>
      <fieldset class="checks"><legend>${esc(t('import.columns'))}</legend>
        <small>${esc(t('import.columns.help'))}</small>
        <div class="map-rows">${scan.fields.map(f => `<label class="map-row"><code>${esc(f)}</code>
          <input name="lang:${esc(f)}" value="${esc(m.langs[f] || '')}" placeholder="${esc(t('import.ignore'))}" autocomplete="off" spellcheck="false" list="code-list"></label>`).join('')}</div>
      </fieldset>
      <label class="field"><span>${esc(t('import.source'))}</span><input name="source" required value="${esc(scan.source || '')}" list="code-list" autocomplete="off" spellcheck="false">
        <small>${esc(t('import.source.code'))}</small></label>
      ${codeList()}`;
  } else {
    const def = scan.source || scan.language || 'en';
    const sourceField = noSourceFile || lone
      ? `<label class="field"><span>${esc(lone && !noSourceFile ? t('import.fileLang') : t('import.source'))}</span>
          <input name="source" required value="${esc(lone ? scan.language || 'en' : def)}" list="code-list" autocomplete="off" spellcheck="false">
          <small>${esc(noSourceFile ? t('import.source.inside') : t('import.fileLang.help'))}</small></label>${codeList()}`
      : `<label class="field"><span>${esc(t('import.source'))}</span>
          <select name="source">${scan.languages.map(c => `<option value="${esc(c)}" ${c === def ? 'selected' : ''}>${esc(endonym(c))} (${esc(c)})</option>`).join('')}</select>
          <small>${esc(t('import.source.help'))}</small></label>`;
    const others = scan.languages;
    body = `${head}${lone ? '' : `<p>${esc(t('import.found', { n: others.length }))}</p>`}${sourceField}
      ${others.length ? `<fieldset class="checks"><legend>${esc(t('import.langs'))}</legend>
        ${others.map(c => `<label class="check"><input type="checkbox" name="lang" value="${esc(c)}" checked> ${langLabel(c)}</label>`).join('')}
        <small>${esc(t('import.langs.help'))}</small></fieldset>` : ''}`;
  }
  const r = await modal({ title: t('import.title'), body, ok: t('import.ok'), wide: table });
  if (!r) return;

  const d = r.data;
  const source = (d.get('source') || scan.source || '').trim();
  const options = { source, languages: d.getAll('lang').filter(c => c !== source), language: lone ? source : scan.language };
  if (table) {
    const langs = {};
    for (const f of scan.fields) { const c = (d.get('lang:' + f) || '').trim(); if (c) langs[f] = c; }
    options.mapping = { records: scan.mapping?.records || '', key: d.get('key') || '', context: d.get('context') || null, langs };
  }
  let pack;
  try { pack = await invoke('import', { path: scan.file, options }); } catch (e) { return toast(String(e), 'error'); }
  const target = await dialog().save({
    title: t('import.saveAs'),
    defaultPath: join(dirOf(scan.file), `${slug(pack.project.name)}.langloc`),
    filters: [{ name: 'LangLoc', extensions: ['langloc'] }],
  });
  if (!target) return;
  S.pack = pack;
  S.path = target;
  S.dirty = true;
  if (await save()) {
    addRecent(target);
    toast(t('import.done', { n: Object.keys(pack.entries).length }), 'success');
    go('project');
  }
}

const COMMON_LANGS = ['en', 'es', 'es-419', 'pt-BR', 'pt-PT', 'fr', 'de', 'it', 'nl', 'pl', 'ru', 'uk', 'tr', 'ar', 'he', 'fa', 'hi', 'bn',
  'id', 'ms', 'vi', 'th', 'fil', 'ja', 'ko', 'zh-Hans', 'zh-Hant', 'sv', 'nb', 'da', 'fi', 'cs', 'sk', 'hu', 'ro', 'bg', 'el', 'sr',
  'hr', 'sl', 'lt', 'lv', 'et', 'ca', 'eu', 'gl', 'sw', 'ta', 'ur', 'af', 'is', 'ga', 'cy', 'eo', 'la'];
const codeList = () => `<datalist id="code-list">${COMMON_LANGS.map(c => `<option value="${esc(c)}">${esc(endonym(c))} · ${esc(langName(c))}</option>`).join('')}</datalist>`;

// ---------- project: languages, sending and receiving files

function viewProject() {
  const p = S.pack;
  const src = p.source_language;
  const who = role();
  setTop(p.project.name, t('project.subtitle', { v: p.version, file: base(S.path) }));
  const langs = who === 'dev' ? [src, ...Object.keys(p.languages).filter(c => c !== src)] : [p.language].filter(Boolean);
  const total = Object.keys(p.entries).length;

  const card = code => {
    const isSrc = code === src;
    const g = progress(code);
    const pct = g.total ? Math.round((g.done / g.total) * 100) : 0;
    const other = langName(code);
    const label = isSrc ? t('project.editOriginal') : who === 'reviewer' ? t('project.startReview') : t('project.translate');
    return `<li class="card lang">
      <div class="lang-head">
        <div class="lang-name">
          <h3 lang="${esc(bcp(code))}">${esc(nameOf(code))}</h3>
          ${other !== nameOf(code) ? `<span class="muted">${esc(other)}</span>` : ''}
        </div>
        <code class="chip">${esc(code)}</code>
      </div>
      <div class="badges">${isSrc ? `<span class="badge">${esc(t('project.original'))}</span>` : ''}
        ${g.suggest && who === 'dev' ? `<span class="badge suggest">${esc(t('project.suggestions', { n: g.suggest }))}</span>` : ''}</div>
      <div class="bar" role="progressbar" aria-label="${esc(t('project.progressOf', { lang: nameOf(code) }))}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${pct}">
        <span class="bar-done" data-w="${pct}"></span>
        <span class="bar-review" data-w="${g.total ? (g.review / g.total) * 100 : 0}"></span>
      </div>
      <p class="stats"><strong>${pct}%</strong> · ${esc(t('project.progress', { done: g.done, total: g.total }))}
        ${g.review ? `<span class="warn-text"> · ${esc(t('project.review', { n: g.review }))}</span>` : ''}</p>
      <button class="btn ${isSrc ? '' : 'primary'} block" data-act="edit" data-lang="${esc(code)}">${isSrc ? icon('edit') : ''}${esc(label)}</button>
    </li>`;
  };

  const credits = {};
  for (const e of Object.values(p.entries))
    for (const [c, tx] of Object.entries(e.texts))
      if (tx.by && c !== src && tx.text) (credits[c] ??= new Set()).add(tx.by);
  const creditLines = Object.entries(credits).map(([c, names]) => `${nameOf(c)}: ${[...names].join(', ')}`);

  const banner = who === 'dev' ? '' : `<section class="callout info banner">${icon('info')}<div>
      <strong>${esc(t(who === 'reviewer' ? 'role.review.title' : 'role.trans.title', { project: p.project.name, lang: nameOf(p.language) }))}</strong>
      <p>${esc(t(who === 'reviewer' ? 'role.review.body' : 'role.trans.body'))}</p>
      <button class="btn primary" data-act="send-back">${icon('send')}${esc(t('role.sendBack'))}</button></div></section>`;

  main().innerHTML = `
  <div class="page">
    <div class="page-head">
      <div>
        <h1>${esc(p.project.name)} ${who === 'dev' ? `<button class="icon-btn sm" data-act="rename" aria-label="${esc(t('project.rename'))}" title="${esc(t('project.rename'))}">${icon('edit')}</button>` : ''}</h1>
        <p class="muted">${esc(t('project.summary', { n: total, langs: Object.keys(p.languages).length, v: p.version }))}</p>
      </div>
      ${who === 'dev' ? `<div class="actions">
        <button class="btn" data-act="receive" title="${esc(t('receive.help'))}">${icon('inbox')}${esc(t('project.receive'))}</button>
        <button class="btn" data-act="publish" title="${esc(t('publish.help'))}">${icon('send')}${esc(t('project.publish'))}</button>
        ${p.origin ? `<button class="btn" data-act="export">${icon('export')}${esc(t('project.export'))}</button>` : ''}
        <button class="btn primary" data-act="add-lang">${icon('plus')}${esc(t('project.addLang'))}</button>
      </div>` : ''}
    </div>
    ${banner}
    <ul class="lang-grid">${langs.map(card).join('')}</ul>
    ${creditLines.length && who === 'dev' ? `<section class="credits card">
      <div class="credits-head"><h2>${esc(t('project.credits'))}</h2>
        <button class="btn sm" data-act="copy" data-text="${esc(creditLines.join('\n'))}">${icon('copy')}${esc(t('common.copy'))}</button></div>
      <ul class="plain">${creditLines.map(l => `<li>${esc(l)}</li>`).join('')}</ul>
    </section>` : ''}
    ${who === 'dev' ? `<p class="muted small">${esc(t('project.howExport'))}</p>` : ''}
  </div>`;
  // widths set from script: Tauri's content security policy may block style="" written in the HTML
  for (const el of $$('[data-w]', main())) el.style.width = el.dataset.w + '%';
}

async function addLanguage() {
  const p = S.pack;
  const underscore = Object.keys(p.languages).some(c => c.includes('_')); // follow the project's own style: pt_BR or pt-BR
  const style = c => (underscore ? c.replace(/-/g, '_') : c);
  const options = COMMON_LANGS.map(style).filter(c => !p.languages[c]);
  const resolve = raw => {
    const v = raw.trim();
    if (!v) return null;
    const f = fold(v);
    const byName = options.find(c => fold(endonym(c)) === f || fold(langName(c)) === f || fold(c) === f);
    if (byName) return byName;
    return /^[A-Za-z]{2,3}([_-][A-Za-z0-9]{2,8})*$/.test(v) && !p.languages[v] ? v : null;
  };
  const r = await modal({
    title: t('addLang.title'),
    ok: t('addLang.ok'),
    body: `<label class="field"><span>${esc(t('addLang.label'))}</span>
      <input name="lang" list="lang-list" required autocomplete="off" placeholder="${esc(t('addLang.placeholder'))}">
      <small id="lang-preview">${esc(t('addLang.help'))}</small></label>
      <datalist id="lang-list">${options.map(c => `<option value="${esc(c)}">${esc(endonym(c))} · ${esc(langName(c))}</option>`).join('')}</datalist>`,
    onOpen: d => {
      const inp = d.querySelector('input');
      inp.addEventListener('input', () => {
        const c = resolve(inp.value);
        inp.setCustomValidity(c || !inp.value ? '' : t('addLang.invalid'));
        $('#lang-preview').textContent = c ? `${endonym(c)} · ${langName(c)} (${c})` : t('addLang.help');
      });
      inp.focus();
    },
  });
  const code = r && resolve(r.data.get('lang'));
  if (!code) return;
  p.languages[code] = { name: endonym(code), reference: p.source_language };
  changed();
  render();
  toast(t('addLang.done', { lang: endonym(code) }), 'success');
}

async function rename() {
  const r = await modal({
    title: t('project.rename'),
    ok: t('common.save'),
    body: `<label class="field"><span>${esc(t('project.name'))}</span><input name="name" required value="${esc(S.pack.project.name)}"></label>`,
    onOpen: d => d.querySelector('input').select(),
  });
  const name = r?.data.get('name').trim();
  if (!name) return;
  S.pack.project.name = name;
  changed();
  render();
}

async function exportFlow() {
  await save();
  const def = S.pack.origin?.path;
  const r = await modal({
    title: t('export.title'),
    ok: t('export.ok'),
    body: `<p>${esc(t('export.body'))}</p><p><code class="path">${esc(def)}</code></p><p class="muted">${esc(t('export.note'))}</p>`,
    extra: `<button class="btn" value="other">${icon('folder')}${esc(t('export.other'))}</button>`,
  });
  if (!r) return;
  let dir = def;
  if (r.value === 'other') {
    dir = await dialog().open({ directory: true, defaultPath: def });
    if (!dir) return;
  }
  try {
    await invoke('export_pack', { pack: S.pack, path: dir });
    toast(t('export.done', { path: dir }), 'success');
  } catch (e) {
    toast(String(e), 'error');
  }
}

/** Dev → translator or reviewer: one file with the texts of one language, some categories, and the languages to read from. */
async function publishFlow() {
  const p = S.pack;
  const src = p.source_language;
  const targets = Object.keys(p.languages).filter(c => c !== src);
  if (!targets.length) return toast(t('publish.noLang'), 'error');
  const hash = sourceHash(p);
  const changedSince = p.published?.hash && p.published.hash !== hash;
  const version = changedSince ? bump(p.version) : p.version;
  const cats = p.categories.filter(c => !c.internal && Object.values(p.entries).some(e => e.category === c.id));
  const r = await modal({
    title: t('publish.title'),
    ok: t('publish.ok'),
    wide: true,
    body: `<p>${esc(t('publish.body'))}</p>
      <div class="seg-choice" role="radiogroup">
        <label><input type="radio" name="purpose" value="translation" checked><span><strong>${esc(t('publish.translate'))}</strong><small>${esc(t('publish.translate.desc'))}</small></span></label>
        <label><input type="radio" name="purpose" value="review"><span><strong>${esc(t('publish.review'))}</strong><small>${esc(t('publish.review.desc'))}</small></span></label>
      </div>
      <div class="grid2">
        <label class="field"><span>${esc(t('publish.lang'))}</span>
          <select name="lang">${targets.map(c => `<option value="${esc(c)}">${esc(nameOf(c))} (${esc(c)})</option>`).join('')}</select></label>
        <label class="field"><span>${esc(t('publish.version'))}</span><input name="version" required value="${esc(version)}" pattern="[0-9A-Za-z.+-]+">
          <small>${esc(changedSince ? t('publish.version.changed') : t('publish.version.same'))}</small></label>
      </div>
      ${cats.length > 1 ? `<fieldset class="checks"><legend>${esc(t('publish.cats'))}</legend>
        <small>${esc(t('publish.cats.help'))}</small>
        <div class="cat-grid">${cats.map(c => `<label class="check"><input type="checkbox" name="cat" value="${esc(c.id)}" checked> ${esc(catLabel(c.id))}</label>`).join('')}</div>
      </fieldset>` : ''}`,
  });
  if (!r) return;
  const d = r.data;
  const lang = d.get('lang');
  const purpose = d.get('purpose');
  const chosen = d.getAll('cat');
  const categories = cats.length > 1 && chosen.length < cats.length ? chosen : [];
  const ref = p.languages[lang]?.reference;
  const langs = [...new Set([src, ref, lang].filter(c => c && p.languages[c]))];
  const v = d.get('version').trim();
  const sub = await invoke('subset', { pack: p, languages: langs, categories });
  Object.assign(sub, { purpose, language: lang, version: v, author: me() || undefined, created: new Date().toISOString() });
  delete sub.published;
  const target = await dialog().save({
    title: t('publish.saveAs'),
    defaultPath: join(dirOf(S.path), `${slug(p.project.name)}-${lang}-${v}${purpose === 'review' ? '-review' : ''}.langloc`),
    filters: [{ name: 'LangLoc', extensions: ['langloc'] }],
  });
  if (!target) return;
  try {
    await invoke('save_pack', { path: target, pack: sub });
    p.version = v;
    p.published = { version: v, hash, date: sub.created };
    await invoke('keep_version', { path: S.path, pack: p });
    changed();
    render();
    toast(t('publish.done', { file: base(target), n: Object.keys(sub.entries).length }), 'success');
  } catch (e) {
    toast(String(e), 'error');
  }
}

/** Translator or reviewer → dev: a copy named so the dev knows who sent what. */
async function sendBack() {
  await save();
  let name = me();
  if (!name) { await askAuthor(); name = me(); }
  const p = S.pack;
  const kind = p.purpose === 'review' ? 'rev' : 'trad';
  const target = await dialog().save({
    title: t('role.sendBack'),
    defaultPath: join(dirOf(S.path), `${slug(p.project.name)}-${p.language}-${p.version}-${kind}-${slug(name || 'anon')}.langloc`),
    filters: [{ name: 'LangLoc', extensions: ['langloc'] }],
  });
  if (!target) return;
  try {
    await invoke('save_pack', { path: target, pack: { ...p, author: name || undefined } });
    await modal({ title: t('role.sent.title'), body: `<p>${esc(t('role.sent.body'))}</p><p><code class="path">${esc(target)}</code></p>`, ok: t('common.ok'), cancel: '' });
  } catch (e) {
    toast(String(e), 'error');
  }
}

/** Dev receives files back: everything that does not clash goes in; clashes go to the conflicts screen. */
async function receiveFlow() {
  const files = await dialog().open({ multiple: true, title: t('receive.pick'), filters: [{ name: 'LangLoc', extensions: ['langloc'] }] });
  if (!files || !files.length) return;
  await save();
  let res;
  try { res = await invoke('merge', { pack: S.pack, files: [].concat(files) }); } catch (e) { return toast(String(e), 'error'); }
  const r = res.report;
  const rows = r.files.map(f => `<li class="${f.error ? 'bad' : ''}">${icon(f.error ? 'alert' : 'check')}<span><strong>${esc(f.name)}</strong>
    <span class="muted">${f.error ? esc(f.error) : esc([t('purpose.' + f.purpose), f.language && nameOf(f.language), f.author, 'v' + f.version].filter(Boolean).join(' · '))}</span></span></li>`).join('');
  const ok = r.files.some(f => !f.error);
  const answer = await modal({
    title: t('receive.title'),
    ok: ok ? (r.conflicts.length ? t('receive.resolve') : t('receive.apply')) : '',
    cancel: ok ? t('common.cancel') : t('common.close'),
    body: `<ul class="file-list">${rows}</ul>
      ${ok ? `<ul class="totals">
        <li><strong>${r.applied}</strong> ${esc(t('receive.applied'))}</li>
        <li><strong>${r.suggestions}</strong> ${esc(t('receive.suggestions'))}</li>
        <li class="${r.conflicts.length ? 'warn-text' : ''}"><strong>${r.conflicts.length}</strong> ${esc(t('receive.conflicts'))}</li>
        ${r.unknown ? `<li><strong>${r.unknown}</strong> ${esc(t('receive.unknown'))}</li>` : ''}
      </ul><p class="muted">${esc(t('receive.note'))}</p>` : ''}`,
  });
  if (!answer) return;
  if (r.conflicts.length) {
    S.merged = res;
    go('conflicts');
  } else {
    S.pack = res.pack;
    changed();
    render();
    toast(t('receive.done', { n: r.applied + r.suggestions }), 'success');
  }
}

function viewConflicts() {
  const { report } = S.merged;
  setTop(S.pack.project.name, t('conflicts.title'));
  const card = (c, i) => {
    const e = S.pack.entries[c.key];
    const opts = [...(c.current ? [{ ...c.current, _current: true }] : []), ...c.options];
    return `<li class="card conflict">
      <div class="conflict-head"><code class="key">${esc(c.key)}</code><span class="chip">${esc(nameOf(c.language))}</span></div>
      <p class="source" dir="auto">${showVars(e?.texts[S.pack.source_language]?.text || '')}</p>
      <div class="options" role="radiogroup" aria-label="${esc(t('conflicts.pick'))}">
        ${opts.map((o, j) => `<label class="option"><input type="radio" name="c${i}" value="${j}" ${j === (c.current ? 1 : 0) ? 'checked' : ''}>
          <span><span class="option-text" dir="auto">${esc(o.text)}</span>
          <span class="muted">${esc(o._current ? t('conflicts.current') : '')}${o.by ? (o._current ? ' · ' : '') + esc(o.by) : ''}</span></span></label>`).join('')}
      </div></li>`;
  };
  main().innerHTML = `
  <div class="page">
    <div class="page-head">
      <div><h1>${esc(t('conflicts.title'))}</h1><p class="muted">${esc(t('conflicts.body', { n: report.conflicts.length }))}</p></div>
      <div class="actions">
        <button class="btn" data-act="conflicts-cancel">${esc(t('common.cancel'))}</button>
        <button class="btn primary" data-act="conflicts-apply">${icon('check')}${esc(t('conflicts.apply'))}</button>
      </div>
    </div>
    <ul class="conflict-list">${report.conflicts.map(card).join('')}</ul>
  </div>`;
}

function applyConflicts() {
  const { pack, report } = S.merged;
  report.conflicts.forEach((c, i) => {
    const j = +($(`input[name="c${i}"]:checked`)?.value ?? 0);
    const opts = [...(c.current ? [c.current] : []), ...c.options];
    const chosen = { ...opts[j] };
    const keep = pack.entries[c.key].texts[c.language]?.suggestions;
    if (keep) chosen.suggestions = keep;
    pack.entries[c.key].texts[c.language] = chosen;
  });
  S.pack = pack;
  S.merged = null;
  changed();
  toast(t('receive.done', { n: report.applied + report.suggestions + report.conflicts.length }), 'success');
  go('project');
}

// ---------- guide: how to write texts that are easy to translate

function viewGuide() {
  setTop(t('guide.title'));
  const tips = ['keys', 'sentences', 'vars', 'context', 'max', 'plural', 'reuse', 'files'];
  main().innerHTML = `
  <article class="page guide">
    <header class="guide-head">
      <h1>${esc(t('guide.title'))}</h1>
      <p class="lead">${esc(t('guide.intro'))}</p>
    </header>
    <section>
      <h2>${esc(t('guide.flow.title'))}</h2>
      <ol class="steps">
        ${['1', '2', '3', '4'].map(n => `<li><strong>${esc(t('guide.flow.' + n + '.t'))}</strong><p>${esc(t('guide.flow.' + n))}</p></li>`).join('')}
      </ol>
      <p class="muted">${esc(t('guide.flow.note'))}</p>
    </section>
    <section>
      <h2>${esc(t('guide.tips.title'))}</h2>
      <div class="tips">${tips.map(k => `<div class="card tip">${icon('bulb')}<div><h3>${esc(t('guide.' + k + '.t'))}</h3><p>${esc(t('guide.' + k))}</p></div></div>`).join('')}</div>
    </section>
    <section>
      <h2>${esc(t('guide.example.title'))}</h2>
      <p>${esc(t('guide.example.body'))}</p>
      <div class="code-pair">
        <div><span class="badge bad">${esc(t('guide.example.bad'))}</span><pre><code>{
  "text1": "You have",
  "text2": "coins",
  "btn": "Play"
}</code></pre></div>
        <div><span class="badge good">${esc(t('guide.example.good'))}</span><pre><code>{
  "hud": {
    "coins": "You have {count} coins"
  },
  "menu": {
    "play": "Play"
  }
}</code></pre></div>
      </div>
      <p>${esc(t('guide.example.best'))}</p>
      <pre><code>keys,context,en,fr
menu.play,"Main menu button, max 12 letters",Play,Jouer
hud.coins,"{count} is a number",You have {count} coins,Tu as {count} pièces</code></pre>
    </section>
    <section>
      <h2>${esc(t('guide.pivot.title'))}</h2>
      <p>${esc(t('guide.pivot'))}</p>
    </section>
    <section>
      <h2>${esc(t('guide.formats.title'))}</h2>
      <table class="formats-table">
        <thead><tr><th>${esc(t('guide.formats.format'))}</th><th>${esc(t('guide.formats.who'))}</th><th>${esc(t('guide.formats.context'))}</th></tr></thead>
        <tbody>
          <tr><td>JSON <code>en.json</code></td><td>${esc(t('guide.formats.json'))}</td><td>—</td></tr>
          <tr><td>JSON ${esc(t('guide.formats.records'))}</td><td>${esc(t('guide.formats.records.who'))}</td><td>${esc(t('guide.formats.field'))}</td></tr>
          <tr><td>CSV / TSV</td><td>Godot, Unity, ${esc(t('guide.formats.sheets'))}</td><td>${esc(t('guide.formats.column'))}</td></tr>
          <tr><td>Gettext PO / POT</td><td>Godot, ${esc(t('guide.formats.opensource'))}</td><td><code>#.</code></td></tr>
          <tr><td>XLIFF 1.2 / 2.0</td><td>Xcode, Unity, ${esc(t('guide.formats.pros'))}</td><td><code>&lt;note&gt;</code></td></tr>
          <tr><td>ARB</td><td>Flutter</td><td><code>description</code></td></tr>
          <tr><td><code>messages.json</code></td><td>${esc(t('guide.formats.ext'))}</td><td><code>description</code></td></tr>
        </tbody>
      </table>
    </section>
  </article>`;
}

// ---------- editor

async function openEditor(L) {
  S.lang = L;
  const p = S.pack;
  const ref = p.languages[L]?.reference;
  S.ref = L === p.source_language ? L : ref && ref !== L && p.languages[ref] ? ref : p.source_language;
  S.filter = 'all';
  S.cat = '';
  S.q = '';
  const keys = keysFor(L);
  S.cur = keys.find(k => status(p.entries[k], L) !== 'done' || suggestionsOf(p.entries[k], L).length) || keys[0] || null;
  if (L !== p.source_language && store.get('author') == null) await askAuthor();
  go('editor');
}

async function askAuthor() {
  const r = await modal({
    title: t('author.title'),
    ok: t('common.save'),
    cancel: t('author.skip'),
    body: `<p>${esc(t('author.body'))}</p><label class="field"><span>${esc(t('author.label'))}</span><input name="name" autocomplete="name"></label>`,
    onOpen: d => d.querySelector('input').focus(),
  });
  store.set('author', r?.data.get('name').trim() || '');
}

function visibleKeys() {
  const p = S.pack;
  const q = fold(S.q);
  return keysFor(S.lang).filter(k => {
    const e = p.entries[k];
    if (S.cat && e.category !== S.cat) return false;
    if (S.filter === 'suggest') { if (!suggestionsOf(e, S.lang).length) return false; }
    else if (S.filter !== 'all' && status(e, S.lang) !== S.filter) return false;
    if (!q) return true;
    return [k, e.texts[S.ref]?.text, e.texts[S.lang]?.text, e.texts[S.lang]?.context].some(s => fold(s).includes(q));
  });
}

function viewEditor() {
  const p = S.pack;
  const L = S.lang;
  setTop(p.project.name, isSource() ? t('ed.editingOriginal', { lang: nameOf(L) }) : `${nameOf(S.ref)} → ${nameOf(L)}${reviewing() ? ' · ' + t('ed.reviewing') : ''}`);

  const keys = keysFor(L);
  const counts = {};
  for (const k of keys) counts[p.entries[k].category] = (counts[p.entries[k].category] || 0) + 1;
  const cats = p.categories.filter(c => counts[c.id]);
  for (const id of Object.keys(counts)) if (!cats.some(c => c.id === id)) cats.push({ id });
  const groups = new Map();
  for (const c of cats) { const g = c.group || ''; if (!groups.has(g)) groups.set(g, []); groups.get(g).push(c); }
  const opt = c => `<option value="${esc(c.id)}" ${S.cat === c.id ? 'selected' : ''}>${esc(catLabel(c.id))} (${counts[c.id]})</option>`;
  const catOptions = [...groups].map(([g, cs]) => (g ? `<optgroup label="${esc(catLabel(g))}">${cs.map(opt).join('')}</optgroup>` : cs.map(opt).join(''))).join('');

  const refs = Object.keys(p.languages).filter(c => c !== L);
  const g = progress(L);
  const filters = isSource() ? ['all', 'todo', 'done'] : ['all', 'todo', 'review', 'done'];
  if (g.suggest || reviewing()) filters.push('suggest');

  main().innerHTML = `
  <div class="editor">
    <aside class="side" aria-label="${esc(t('ed.list'))}">
      <div class="side-tools">
        ${isSource() || refs.length < 2 ? '' : `<label class="inline">${esc(t('ed.from'))}
          <select id="ref">${refs.map(c => `<option value="${esc(c)}" ${c === S.ref ? 'selected' : ''}>${esc(nameOf(c))}</option>`).join('')}</select></label>`}
        <div class="search">${icon('search')}
          <input id="q" type="search" value="${esc(S.q)}" placeholder="${esc(t('ed.search'))}" aria-label="${esc(t('ed.search'))}" aria-keyshortcuts="Control+F"></div>
        <div class="seg" role="radiogroup" aria-label="${esc(t('ed.filter'))}">
          ${filters.map(f => `<button type="button" role="radio" aria-checked="${S.filter === f}" data-act="filter" data-f="${f}" class="st-${f}">
            ${f === 'all' ? '' : '<span class="dot" aria-hidden="true"></span>'}${esc(t('ed.f.' + f))} <span class="n" id="n-${f}"></span></button>`).join('')}
        </div>
        <select id="cat" aria-label="${esc(t('ed.category'))}"><option value="">${esc(t('ed.allCats'))} (${keys.length})</option>${catOptions}</select>
      </div>
      <ul id="list" class="list" role="listbox" tabindex="0" aria-label="${esc(t('ed.list'))}"></ul>
    </aside>
    <section id="pane" class="pane"></section>
  </div>`;
  renderList();
  renderPane();
}

function renderCounts() {
  const g = progress(S.lang);
  for (const [f, n] of [['all', g.total], ['todo', g.todo], ['review', g.review], ['done', g.done], ['suggest', g.suggest]]) {
    const el = $('#n-' + f);
    if (el) el.textContent = n;
  }
}

function rowHtml(k, i) {
  const e = S.pack.entries[k];
  const st = status(e, S.lang);
  const top = isSource() ? k : e.texts[S.ref]?.text || k;
  const bottom = e.texts[S.lang]?.text;
  const sug = suggestionsOf(e, S.lang).length;
  return `<li role="option" id="opt-${i}" data-key="${esc(k)}" aria-selected="${k === S.cur}" class="item st-${st}">
    <span class="dot" aria-hidden="true"></span>
    <span class="item-text">
      <span class="item-top" dir="auto">${esc(top)}</span>
      <span class="item-bottom ${bottom ? '' : 'empty'}" dir="auto">${esc(bottom || t('ed.empty'))}</span>
    </span>
    ${sug ? `<span class="sug-badge" title="${esc(t('ed.f.suggest'))}">${icon('edit')}${sug}</span>` : ''}
    <span class="sr-only">${esc(t('st.' + st))}${sug ? ', ' + esc(t('ed.f.suggest')) : ''}</span>
  </li>`;
}

function renderList() {
  const keys = visibleKeys();
  const list = $('#list');
  // shortcut: renders every row; fine for a few thousand texts, switch to a virtual list for big visual novels
  list.innerHTML = keys.length
    ? keys.map(rowHtml).join('')
    : `<li class="list-empty"><p>${esc(t('ed.nothing'))}</p><button class="btn sm" data-act="clear-filters">${esc(t('ed.clear'))}</button></li>`;
  const sel = list.querySelector('[aria-selected="true"]');
  if (sel) list.setAttribute('aria-activedescendant', sel.id);
  renderCounts();
}

function updateRow(k) {
  const li = [...$('#list').children].find(x => x.dataset.key === k);
  if (li) li.outerHTML = rowHtml(k, li.id.slice(4));
  renderCounts();
}

function select(k, focusText = false) {
  if (!k) return;
  S.cur = k;
  const list = $('#list');
  for (const li of list.children) {
    const on = li.dataset.key === k;
    li.setAttribute('aria-selected', on);
    if (on) { list.setAttribute('aria-activedescendant', li.id); li.scrollIntoView({ block: 'nearest' }); }
  }
  renderPane();
  if (focusText) { const ta = $('#txt'); ta?.focus(); ta?.setSelectionRange(ta.value.length, ta.value.length); }
}

function step(dir) {
  const keys = visibleKeys();
  if (!keys.length) return;
  const i = keys.indexOf(S.cur);
  select(keys[Math.min(keys.length - 1, Math.max(0, i < 0 ? 0 : i + dir))]);
}

function nextTodo() {
  const keys = keysFor(S.lang).filter(k => !S.cat || S.pack.entries[k].category === S.cat);
  const i = keys.indexOf(S.cur);
  const order = [...keys.slice(i + 1), ...keys.slice(0, i + 1)];
  const pending = x => status(S.pack.entries[x], S.lang) !== 'done' || (role() === 'dev' && suggestionsOf(S.pack.entries[x], S.lang).length);
  const k = order.find(x => x !== S.cur && pending(x));
  if (!k) return toast(t('ed.allDone'), 'success');
  if (!visibleKeys().includes(k)) { S.filter = 'all'; S.q = ''; viewEditor(); }
  select(k, true);
}

function contextFor(e) {
  for (const c of [S.ref, S.pack.source_language, ...Object.keys(e.texts)]) {
    const x = e.texts[c]?.context;
    if (x && c !== S.lang) return { text: x, lang: c };
  }
  return null;
}

const showVars = s => esc(s).replace(new RegExp(VAR.source, 'g'), m => `<span class="var">${m}</span>`);

/** The reviewer's own suggestion on a text, created on first change. */
function mySuggestion(tx, create) {
  const who = me() || undefined;
  tx.suggestions ??= [];
  let s = tx.suggestions.find(x => (x.by || undefined) === who);
  if (!s && create) tx.suggestions.push((s = { by: who, text: tx.text || '' }));
  return s;
}

function renderPane() {
  const pane = $('#pane');
  const p = S.pack;
  const k = S.cur;
  const e = k && p.entries[k];
  if (!e) {
    pane.innerHTML = `<div class="pane-empty">${icon('file')}<p>${esc(t('ed.pick'))}</p></div>`;
    return;
  }
  const L = S.lang;
  const src = isSource();
  const rev = reviewing();
  const st = status(e, L);
  const tx = e.texts[L] || {};
  const own = rev ? mySuggestion(tx, false) : null;
  const value = rev ? own?.text ?? tx.text ?? '' : tx.text || '';
  const refText = e.texts[S.ref]?.text ?? '';
  const ctx = src ? null : contextFor(e);
  const sugs = role() === 'dev' ? suggestionsOf(e, L) : [];

  pane.innerHTML = `
  <div class="pane-head">
    <div class="crumb"><span>${esc(catLabel(e.category))}</span><span class="sep" aria-hidden="true">/</span>
      <code class="key">${esc(k)}</code>
      <button class="icon-btn sm" data-act="copy" data-text="${esc(k)}" aria-label="${esc(t('ed.copyKey'))}" title="${esc(t('ed.copyKey'))}">${icon('copy')}</button></div>
    <span class="status st-${st}"><span class="dot" aria-hidden="true"></span>${esc(t('st.' + st))}</span>
  </div>
  ${src ? '' : `<section class="block">
    <h2 class="label">${esc(t('ed.original', { lang: nameOf(S.ref) }))}</h2>
    <div class="source" lang="${esc(bcp(S.ref))}" dir="auto">${refText ? showVars(refText) : `<em class="muted">${esc(t('ed.noRef'))}</em>`}</div>
    ${ctx ? `<div class="context">${icon('info')}<div><strong>${esc(t('ed.context'))}${ctx.lang !== S.ref ? ` · ${esc(nameOf(ctx.lang))}` : ''}</strong>
      <p lang="${esc(bcp(ctx.lang))}" dir="auto">${esc(ctx.text)}</p></div></div>` : ''}
  </section>`}
  ${st === 'review' && !rev ? `<div class="callout warn">${icon('alert')}<div>
    <strong>${esc(tx.fuzzy ? t('ed.fuzzy') : t('ed.changed'))}</strong>
    ${tx.fuzzy ? '' : `<p>${esc(t('ed.changed.was'))} <del dir="auto">${esc(tx.from_text)}</del></p>`}
    <button class="btn sm" data-act="still-ok">${icon('check')}${esc(t('ed.stillOk'))}</button></div></div>` : ''}
  ${sugs.length ? `<section class="block"><h2 class="label">${esc(t('ed.suggestions'))}</h2>
    ${sugs.map((s, i) => `<div class="suggestion">
      <div class="suggestion-text" dir="auto">${showVars(s.text)}</div>
      ${s.reason ? `<p class="muted">“${esc(s.reason)}”</p>` : ''}
      <div class="suggestion-foot"><span class="muted">${esc(s.by || t('ed.anon'))}</span><span class="spacer"></span>
        <button class="btn sm" data-act="reject" data-i="${i}">${icon('x')}${esc(t('ed.reject'))}</button>
        <button class="btn sm primary" data-act="accept" data-i="${i}">${icon('check')}${esc(t('ed.accept'))}</button></div>
    </div>`).join('')}</section>` : ''}
  ${rev ? `<section class="block"><h2 class="label">${esc(t('ed.currentTranslation', { lang: nameOf(L) }))}</h2>
    <div class="source current" dir="auto">${tx.text ? showVars(tx.text) : `<em class="muted">${esc(t('ed.empty'))}</em>`}</div></section>` : ''}
  <section class="block">
    <label class="label" for="txt">${esc(src ? t('ed.originalText') : rev ? t('ed.yourSuggestion') : t('ed.translation', { lang: nameOf(L) }))}</label>
    <textarea id="txt" lang="${esc(bcp(L))}" dir="auto" rows="3">${esc(value)}</textarea>
    <div class="meta-row"><div id="vars" class="vars"></div><span id="count" class="count" aria-live="polite"></span></div>
    <div id="checks"></div>
    ${e.markup ? `<p class="hint">${icon('info')}${esc(t('ed.markup'))}</p>` : ''}
  </section>
  ${rev ? `<section class="block"><label class="label" for="reason">${esc(t('ed.reason'))}</label>
    <textarea id="reason" dir="auto" rows="2" placeholder="${esc(t('ed.reason.placeholder'))}">${esc(own?.reason || '')}</textarea></section>`
    : `<details class="block" ${tx.context ? 'open' : ''}>
    <summary>${esc(src ? t('ed.ctxOriginal') : t('ed.ctxOwn'))}</summary>
    <textarea id="ctx" lang="${esc(bcp(L))}" dir="auto" rows="2" placeholder="${esc(t('ed.ctx.placeholder'))}" aria-label="${esc(src ? t('ed.ctxOriginal') : t('ed.ctxOwn'))}">${esc(tx.context || '')}</textarea>
  </details>`}
  <div class="pane-foot">
    <button class="btn" data-act="prev" aria-keyshortcuts="Alt+ArrowUp" title="Alt+↑">${icon('up')}${esc(t('ed.prev'))}</button>
    <button class="btn" data-act="next" aria-keyshortcuts="Alt+ArrowDown" title="Alt+↓">${icon('down')}${esc(t('ed.next'))}</button>
    <span class="spacer"></span>
    <button class="btn primary" data-act="next-todo" aria-keyshortcuts="Control+Enter">${esc(t('ed.nextTodo'))} <kbd>Ctrl ↵</kbd></button>
  </div>`;
  renderMeta();
}

/** Counter, placeholders and warnings under the text box. */
function renderMeta() {
  const e = S.pack.entries[S.cur];
  const text = $('#txt').value;
  const src = isSource();
  const want = varsIn(src ? text : e.texts[S.ref]?.text);
  const examples = e.vars && typeof e.vars === 'object' ? e.vars : {};
  const have = varsIn(text);
  const missing = text ? want.filter(v => !have.includes(v)) : [];
  const unknown = src ? [] : have.filter(v => !want.includes(v));

  $('#vars').innerHTML = want.length
    ? `<span class="muted">${esc(t('ed.vars'))}</span>` + want.map(v => {
        const ex = examples[varName(v)];
        return `<button type="button" class="var-chip ${missing.includes(v) ? 'missing' : ''}" data-act="insert" data-v="${esc(v)}"
          title="${esc(ex != null && ex !== '' ? t('ed.varExample', { v: ex }) : t('ed.varInsert'))}">${esc(v)}</button>`;
      }).join('')
    : '';

  const n = charCount(text);
  const max = e.max;
  const c = $('#count');
  c.textContent = max ? `${n} / ${max}` : String(n);
  c.classList.toggle('over', !!max && n > max);
  c.title = max ? t('ed.max', { max }) : '';

  const warn = [];
  if (missing.length) warn.push(t('ed.missingVars', { vars: missing.join(' ') }));
  if (unknown.length) warn.push(t('ed.unknownVars', { vars: unknown.join(' ') }));
  if (max && n > max) warn.push(t('ed.tooLong', { n: n - max }));
  $('#checks').innerHTML = warn.map(w => `<p class="check-warn">${icon('alert')}${esc(w)}</p>`).join('');
}

/** Writes a field of the current text, remembering which original it was translated from. */
function setField(field, value) {
  const e = S.pack.entries[S.cur];
  const tx = (e.texts[S.lang] ??= { text: '' });
  if (reviewing()) {
    const s = mySuggestion(tx, true);
    s[field === 'text' ? 'text' : 'reason'] = value || undefined;
    if (field === 'text') s.text = value;
    // a suggestion equal to the current text with no reason is no suggestion
    if (s.text === (tx.text || '') && !s.reason) tx.suggestions = tx.suggestions.filter(x => x !== s);
    if (!tx.suggestions.length) delete tx.suggestions;
  } else {
    tx[field] = value;
    delete tx.fuzzy;
    if (!isSource()) stamp(e, tx);
  }
  changed();
  updateRow(S.cur);
}

function stamp(e, tx) {
  const r = e.texts[S.ref];
  tx.from = S.ref;
  tx.from_text = r?.text ?? '';
  tx.from_context = r?.context || undefined;
  if (me()) tx.by = me();
}

function resolveSuggestion(i, accept) {
  const e = S.pack.entries[S.cur];
  const tx = e.texts[S.lang];
  const s = tx.suggestions[i];
  if (accept) {
    tx.text = s.text;
    if (s.context) tx.context = s.context;
    stamp(e, tx);
    tx.by = s.by || tx.by;
    delete tx.fuzzy;
  }
  tx.suggestions.splice(i, 1);
  if (!tx.suggestions.length) delete tx.suggestions;
  changed();
  updateRow(S.cur);
  renderPane();
}

// ---------- events

const ACT = {
  open: pickAndOpen,
  import: () => importFlow(),
  guide: () => { S.from = S.view; go('guide'); },
  'open-recent': el => openFile(el.dataset.path),
  forget: el => { forgetRecent(el.dataset.path); render(); },
  back: () => go(S.view === 'editor' || S.view === 'conflicts' ? 'project' : S.view === 'guide' ? S.from || 'home' : 'home'),
  edit: el => openEditor(el.dataset.lang),
  'add-lang': addLanguage,
  rename,
  export: exportFlow,
  publish: publishFlow,
  receive: receiveFlow,
  'send-back': sendBack,
  'conflicts-apply': applyConflicts,
  'conflicts-cancel': () => { S.merged = null; go('project'); },
  copy: async el => { await navigator.clipboard.writeText(el.dataset.text); toast(t('common.copied'), 'success'); },
  filter: el => { S.filter = el.dataset.f; viewEditor(); },
  'clear-filters': () => { S.filter = 'all'; S.cat = ''; S.q = ''; viewEditor(); },
  prev: () => step(-1),
  next: () => step(1),
  'next-todo': nextTodo,
  'still-ok': () => { const e = S.pack.entries[S.cur]; const tx = e.texts[S.lang]; delete tx.fuzzy; stamp(e, tx); changed(); updateRow(S.cur); renderPane(); },
  accept: el => resolveSuggestion(+el.dataset.i, true),
  reject: el => resolveSuggestion(+el.dataset.i, false),
  insert: el => {
    const ta = $('#txt');
    ta.focus();
    ta.setRangeText(el.dataset.v, ta.selectionStart, ta.selectionEnd, 'end');
    ta.dispatchEvent(new Event('input', { bubbles: true }));
  },
};

document.addEventListener('click', ev => {
  const item = ev.target.closest('#list .item');
  if (item) return select(item.dataset.key);
  const el = ev.target.closest('[data-act]');
  if (el && ACT[el.dataset.act]) {
    ev.preventDefault();
    ACT[el.dataset.act](el);
  }
});

let searchTimer = null;
document.addEventListener('input', ev => {
  const id = ev.target.id;
  if (id === 'txt') { setField('text', ev.target.value); renderMeta(); }
  else if (id === 'ctx') setField('context', ev.target.value);
  else if (id === 'reason') setField('reason', ev.target.value);
  else if (id === 'q') {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => { S.q = ev.target.value; renderList(); }, 120);
  }
});

document.addEventListener('change', ev => {
  const id = ev.target.id;
  if (id === 'cat') { S.cat = ev.target.value; renderList(); }
  else if (id === 'ref') {
    S.ref = ev.target.value;
    S.pack.languages[S.lang].reference = S.ref;
    changed();
    viewEditor();
  } else if (id === 'ui-lang') {
    uiLang = ev.target.value;
    store.set('uiLang', uiLang);
    applyUiLang();
    render();
  }
});

document.addEventListener('keydown', ev => {
  const mod = ev.ctrlKey || ev.metaKey;
  if (mod && ev.key.toLowerCase() === 's') { ev.preventDefault(); save(); return; }
  if (S.view !== 'editor' || $('#dlg').open) return;
  if (mod && ev.key === 'Enter') { ev.preventDefault(); nextTodo(); }
  else if (mod && ev.key.toLowerCase() === 'f') { ev.preventDefault(); $('#q').focus(); $('#q').select(); }
  else if (ev.altKey && ev.key === 'ArrowDown') { ev.preventDefault(); step(1); }
  else if (ev.altKey && ev.key === 'ArrowUp') { ev.preventDefault(); step(-1); }
  else if (ev.target.id === 'list' && (ev.key === 'ArrowDown' || ev.key === 'ArrowUp')) { ev.preventDefault(); step(ev.key === 'ArrowDown' ? 1 : -1); }
  else if (ev.target.id === 'list' && ev.key === 'Enter') { ev.preventDefault(); $('#txt')?.focus(); }
  else if (ev.target.id === 'q' && ev.key === 'Escape') { ev.target.value = ''; S.q = ''; renderList(); }
});

// ---------- start

(async function start() {
  try {
    UI = await (await fetch('i18n/ui.langloc')).json();
  } catch {
    UI = { languages: { en: {} }, entries: {} };
  }
  uiLang = pickUiLang();
  applyUiLang();
  render();
  // finish saving before the window closes
  window.__TAURI__?.window.getCurrentWindow().onCloseRequested(async () => { await save(); });
  const f = await invoke('startup_file').catch(() => null);
  if (f) openFile(f);
})();
