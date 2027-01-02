/* Wyckdelta site VI / EN (2026-11-20). The page is written in Vietnamese; when the language is EN this layer
   translates what reaches the screen: DOM text and the title / placeholder / aria-label / alt attributes (a
   MutationObserver catches later renders) and document.title. The dictionary (window.WD_I18N_EN, i18n_en.js, built by
   scripts/i18n_build.py) maps every Vietnamese fragment found in the pages and scripts to English; dynamic strings are
   translated fragment by fragment, longest first. Same design as the Tuong Chart app (js/i18n.js there).
   Language: ?lang=en / ?lang=vi in the URL wins and is remembered; otherwise localStorage "wd-lang"; default VI.
   Switching reloads the page. Elements with data-i18n-skip are never translated (news text, language names). */

// DOM_NULL_GUARD: append / prepend / replaceChildren / before / after / replaceWith turn null, undefined and false into
// the text "null" / "undefined" / "false" (`cond ? node : null` printed "null" on every phone page of wyckdelta.com).
// Drop them, as el() in app.js already does. This file is the first script on every page; tools/build-pages fails
// the build if this guard is missing or a page loads app.js without loading this file first.
(() => {
  const wrap = (proto, names) => {
    for (const n of names) {
      const f = proto && proto[n];
      if (f) proto[n] = function (...kids) { return f.apply(this, kids.filter(k => k != null && k !== false)); };
    }
  };
  for (const p of [Element.prototype, Document.prototype, DocumentFragment.prototype]) wrap(p, ['append', 'prepend', 'replaceChildren']);
  for (const p of [Element.prototype, CharacterData.prototype]) wrap(p, ['before', 'after', 'replaceWith']);
})();

(() => {
'use strict';
const KEY = 'wd-lang';
const DICT_V = 'a59718da03';  // i18n_en.js version, written by scripts/i18n_build.py
// Pages under /en/ are the static English twins (scripts/i18n_build.py): the address decides the language there.
const IN_EN = /^\/en(\/|$)/.test(location.pathname);
function readLang() {
  let q = null;
  try {
    q = new URLSearchParams(location.search).get('lang');
    if (q) { const l = q.toLowerCase() === 'en' ? 'EN' : 'VI'; localStorage.setItem(KEY, l); return l; }
  } catch (e) { /* no storage */ }
  if (q) return q.toLowerCase() === 'en' ? 'EN' : 'VI';
  if (IN_EN) return 'EN';
  try {
    const saved = localStorage.getItem(KEY);
    if (saved === 'EN' || saved === 'VI') return saved;
  } catch (e) { /* no storage */ }
  // No browser-language guess: an en-US browser still opens in Vietnamese (owner 2026-12-31). EN only via ?lang=en
  // or the VI / EN switch (remembered in localStorage).
  return 'VI';
}
const LANG = readLang();
// The same page in the other language: /x/ <-> /en/x/. Null when it has no twin (no hreflang link) or this is it.
function twin(l) {
  if ((l === 'EN') === IN_EN || !document.querySelector('link[rel="alternate"][hreflang="en"]')) return null;
  const u = new URL(location.href);
  u.pathname = l === 'EN' ? '/en' + u.pathname : u.pathname.replace(/^\/en/, '') || '/';
  u.searchParams.delete('lang');
  return u.href;
}
{ const to = twin(LANG); if (to) location.replace(to); }
const VI_RE = /[ăâđêôơưĂÂĐÊÔƠƯàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵÀÁẢÃẠẰẮẲẴẶẦẤẨẪẬÈÉẺẼẸỀẾỂỄỆÌÍỈĨỊÒÓỎÕỌỒỐỔỖỘỜỚỞỠỢÙÚỦŨỤỪỨỬỮỰỲÝỶỸỴ]/;
const FLAG = {
  VI: '<svg class="wd-flag" viewBox="0 0 30 20" width="18" height="12" aria-hidden="true"><rect width="30" height="20" fill="#da251d"/>' +
      '<polygon fill="#ffdf00" points="15,4.4 16.39,8.68 20.9,8.68 17.25,11.33 18.64,15.62 15,12.97 11.36,15.62 12.75,11.33 9.1,8.68 13.61,8.68"/></svg>',
  EN: '<svg class="wd-flag" viewBox="0 0 38 20" width="18" height="12" aria-hidden="true"><rect width="38" height="20" fill="#b22234"/>' +
      '<path stroke="#fff" stroke-width="1.54" fill="none" d="M0 2.31h38M0 5.38h38M0 8.46h38M0 11.54h38M0 14.62h38M0 17.69h38"/>' +
      '<rect width="15.2" height="10.77" fill="#3c3b6e"/>' +
      '<g fill="#fff">' + [...Array(9)].map((_, r) => [...Array(r % 2 ? 5 : 6)].map((__, c) =>
        `<circle cx="${(r % 2 ? 2.53 : 1.27) + c * 2.53}" cy="${1.08 + r * 1.08}" r=".42"/>`).join('')).join('') + '</g></svg>',
};
const NAMES = { VI: 'Tiếng Việt', EN: 'English' };
const HAS_POPOVER = typeof HTMLElement !== 'undefined' && Object.hasOwn(HTMLElement.prototype, 'popover');
const API = window.WD_I18N = {
  lang: LANG, en: LANG === 'EN', locale: LANG === 'EN' ? 'en-US' : 'vi-VN', missing: new Set(),
  flag: l => FLAG[l] || '', t: (vi, en) => (LANG === 'EN' ? en : vi), tr: s => s,
};
document.documentElement.lang = LANG === 'EN' ? 'en' : 'vi';

API.setLang = l => {
  l = l === 'EN' ? 'EN' : 'VI';
  try { localStorage.setItem(KEY, l); } catch (e) { /* blocked */ }
  const to = twin(l);
  if (to) { location.href = to; return; }
  const u = new URL(location.href);
  if (u.searchParams.has('lang')) u.searchParams.set('lang', l.toLowerCase());
  if (u.href !== location.href) location.href = u.href; else location.reload();
};

const LANG_CSS = `
.wd-flag{display:inline-block;flex:none;border-radius:2px;box-shadow:0 0 0 1px rgba(128,128,128,.28);vertical-align:middle}
[data-lang-switch] button{display:inline-flex;align-items:center;justify-content:center;gap:5px;padding:0 8px;white-space:nowrap}
.wd-lang-caret{display:none;width:11px;height:11px;flex:none;opacity:.75;stroke:currentColor;fill:none;stroke-width:2.2;stroke-linecap:round;stroke-linejoin:round}
.wd-lang-menu{position:fixed;inset:auto;margin:0;padding:5px;min-width:164px;background:var(--panel,#161b26);color:var(--text,#e8edf5);border:1px solid var(--line2,#2a3346);border-radius:10px;box-shadow:0 12px 30px rgba(0,0,0,.45);z-index:2147483500;font:600 13.5px/1.3 inherit}
.wd-lang-menu:not(.open):not(:popover-open){display:none}
.wd-lang-item{display:flex;align-items:center;gap:9px;width:100%;min-height:40px;padding:0 10px;border:0;border-radius:7px;background:transparent;color:inherit;font:inherit;cursor:pointer;text-align:left}
.wd-lang-item:hover,.wd-lang-item:focus-visible{background:var(--panel2,#21293a)}
.wd-lang-item:focus-visible{outline:2px solid var(--gold,#f5c451);outline-offset:-2px}
.wd-lang-item.on{color:var(--gold,#f5c451)}
.wd-lang-chk{margin-left:auto;font-size:14px}
@media (max-width:899px){
  .topbar .tools .langsw{display:inline-flex!important;padding:2px}
  .topbar .tools .langsw button[aria-pressed="false"]{display:none}
  .topbar .tools .langsw button[aria-pressed="true"]{min-width:0;padding:0 7px;gap:4px;background:transparent;box-shadow:none;color:var(--text)}
  .topbar .tools .langsw .wd-lang-caret{display:inline-block}
}
@media (max-width:440px){
  .topbar .tools .langsw button[aria-pressed="true"]{padding:0 6px;gap:3px}
  .topbar .tools .langsw button[aria-pressed="true"]>span{display:none}
  .topbar .tools .langsw .wd-flag{width:20px;height:14px}
}
`;

let menuEl = null, menuAnchor = null;
function isMenuOpen() {
  if (!menuEl) return false;
  if (HAS_POPOVER) { try { return menuEl.matches(':popover-open'); } catch (e) {} }
  return menuEl.classList.contains('open');
}
function closeMenu() {
  if (!menuEl || !isMenuOpen()) return;
  if (HAS_POPOVER) { try { menuEl.hidePopover(); } catch (e) {} }
  menuEl.classList.remove('open');
  if (menuAnchor) menuAnchor.setAttribute('aria-expanded', 'false');
}
function toggleMenu(anchor) {
  if (menuEl && isMenuOpen() && menuAnchor === anchor) { closeMenu(); return; }
  if (!menuEl) {
    menuEl = document.createElement('div');
    menuEl.className = 'wd-lang-menu';
    menuEl.setAttribute('data-i18n-skip', '');
    menuEl.setAttribute('role', 'menu');
    menuEl.setAttribute('aria-label', 'Language');
    if (HAS_POPOVER) menuEl.setAttribute('popover', 'auto');
    for (const l of ['VI', 'EN']) {
      const it = document.createElement('button');
      it.type = 'button';
      it.setAttribute('role', 'menuitemradio');
      it.setAttribute('aria-checked', String(l === LANG));
      it.className = 'wd-lang-item' + (l === LANG ? ' on' : '');
      it.innerHTML = FLAG[l] + '<span>' + NAMES[l] + '</span>' + (l === LANG ? '<span class="wd-lang-chk">✓</span>' : '');
      it.onclick = e => { e.stopPropagation(); closeMenu(); if (l !== LANG) API.setLang(l); };
      menuEl.appendChild(it);
    }
    if (HAS_POPOVER) {
      menuEl.addEventListener('toggle', e => { if (e.newState === 'closed' && menuAnchor) menuAnchor.setAttribute('aria-expanded', 'false'); });
    } else {
      document.addEventListener('pointerdown', e => {
        if (isMenuOpen() && !menuEl.contains(e.target) && (!menuAnchor || !menuAnchor.contains(e.target))) closeMenu();
      }, true);
      document.addEventListener('keydown', e => { if (e.key === 'Escape' && isMenuOpen()) closeMenu(); });
    }
    // keyboard: the arrows move between the two languages, Escape / Tab close and go back to the button (WAI-ARIA menu)
    menuEl.addEventListener('keydown', e => {
      const its = [...menuEl.children], i = its.indexOf(document.activeElement), n = its.length;
      const to = { ArrowDown: (i + 1) % n, ArrowUp: (i - 1 + n) % n, Home: 0, End: n - 1 }[e.key];
      if (to !== undefined) { e.preventDefault(); its[to].focus(); }
      else if (e.key === 'Escape' || e.key === 'Tab') {
        if (e.key === 'Escape') e.preventDefault();
        const b = menuAnchor && menuAnchor.querySelector('[aria-pressed="true"]');
        closeMenu();
        if (b) b.focus();
      }
    });
    document.body.appendChild(menuEl);
  }
  menuAnchor = anchor;
  if (HAS_POPOVER) { try { menuEl.showPopover(); } catch (e) { menuEl.classList.add('open'); } }
  else menuEl.classList.add('open');
  anchor.setAttribute('aria-expanded', 'true');
  const r = anchor.getBoundingClientRect(), w = menuEl.offsetWidth || 164;
  menuEl.style.top = Math.round(r.bottom + 6) + 'px';
  menuEl.style.left = Math.round(Math.max(8, Math.min(window.innerWidth - w - 8, r.right - w))) + 'px';
  const on = menuEl.querySelector('.on');
  if (on) on.focus({ preventScroll: true });
}

// every element with [data-lang-switch] gets national flags + VI | EN toggle (compact dropdown on phone topbar)
function wire() {
  if (!document.getElementById('wd-i18n-css')) {
    const st = document.createElement('style');
    st.id = 'wd-i18n-css';
    st.textContent = LANG_CSS;
    (document.head || document.documentElement).appendChild(st);
  }
  const CARET = '<svg class="wd-lang-caret" viewBox="0 0 12 12" aria-hidden="true"><path d="M3 4.5l3 3 3-3"/></svg>';
  for (const b of document.querySelectorAll('[data-lang-switch]')) {
    b.setAttribute('data-i18n-skip', '');
    const inTopbar = !!b.closest('.topbar .tools');
    for (const o of b.querySelectorAll('[data-l]')) {
      const l = o.dataset.l === 'EN' ? 'EN' : 'VI';
      const active = l === LANG;
      o.setAttribute('aria-pressed', String(active));
      o.title = NAMES[l];
      o.innerHTML = (FLAG[l] || '') + '<span>' + l + '</span>' + (inTopbar && active ? CARET : '');
      o.onclick = e => {
        if (inTopbar && active && window.matchMedia('(max-width: 899px)').matches) {
          e.stopPropagation();
          toggleMenu(b);
          return;
        }
        if (!active) API.setLang(l);
      };
    }
  }
}
if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', wire); else wire();

if (LANG !== 'EN') return;
// The dictionary is loaded only for English readers; i18n_en.js calls WD_I18N.setup() once it has run.
let ready = false;
API.setup = () => { if (!ready && window.WD_I18N_EN) { ready = true; setup(); } };
if (window.WD_I18N_EN) API.setup(); else document.write('<script src="/i18n_en.js?v=' + DICT_V + '"><\/script>');

function setup() {
const DICT = new Map();
for (const [k, v] of Object.entries(window.WD_I18N_EN || {})) {
  if (typeof v !== 'string' || !v) continue;
  DICT.set(k, v);
  const t = k.trim();
  if (t && t !== k && !DICT.has(t)) DICT.set(t, v.trim());
  const up = k.toUpperCase();
  if (up !== k && !DICT.has(up)) DICT.set(up, v.toUpperCase());
}
// Fragments are looked up by their first two characters, longest first. One regex with every fragment as an alternative
// gave the same text but tried the whole dictionary at every character: 6 s of script on a slow phone (2026-12-23).
const LN = /[\p{L}\p{N}]/u;
const FRAG = new Map();   // first two characters -> [fragment, starts with a letter / digit, ends with one], longest first
for (const k of [...new Set([...DICT.keys()].map(k => k.trim()))].filter(k => k && VI_RE.test(k)).sort((a, b) => b.length - a.length)) {
  const h = k.slice(0, 2), e = [k, LN.test(k[0]), LN.test(k[k.length - 1])];
  if (FRAG.has(h)) FRAG.get(h).push(e); else FRAG.set(h, [e]);
}
// a fragment never starts or ends inside a word; fragments that start / end with punctuation (": chi tiết") may touch one
function frags(s) {
  let out = '', from = 0, i = 0;
  while (i < s.length) {
    // a one-character fragment sits under its own key, after the longer ones
    const two = FRAG.get(s.slice(i, i + 2)), one = i + 1 < s.length ? FRAG.get(s[i]) : undefined;
    let hit = null;
    if (two || one) {
      const inWord = i > 0 && LN.test(s[i - 1]);
      for (const list of [two, one]) {
        if (list && !hit) hit = list.find(([k, a, z]) => !(a && inWord) && s.startsWith(k, i) && !(z && i + k.length < s.length && LN.test(s[i + k.length])));
      }
    }
    if (!hit) { i++; continue; }
    const v = DICT.get(hit[0]);
    out += s.slice(from, i) + (v !== undefined ? v : hit[0]);
    i += hit[0].length; from = i;
  }
  return from ? out + s.slice(from) : s;
}
const cache = new Map();
function tr(s) {
  if (typeof s !== 'string' || !s || !VI_RE.test(s)) return s;
  let r = cache.get(s);
  if (r !== undefined) return r;
  r = DICT.get(s);
  if (r === undefined) {
    // HTML source text carries line breaks and indentation: look it up with whitespace collapsed, keep the edges
    const t = s.replace(/\s+/g, ' ').trim(), d = DICT.get(t);
    if (d !== undefined) r = (/^\s/.test(s) ? ' ' : '') + d + (/\s$/.test(s) ? ' ' : '');
  }
  if (r === undefined && FRAG.size) r = frags(s.replace(/\s+/g, ' '));
  if (r === undefined) r = s;
  if (VI_RE.test(r)) API.missing.add(s.length > 200 ? s.slice(0, 200) : s);
  if (cache.size > 20000) cache.clear();
  cache.set(s, r);
  return r;
}
API.tr = tr;

// ---- units: a whole block whose children are only inline elements, translated as one sentence.
// Key = text with each inline element as a marker ({0}…{/0}, void ones {1/}); must match scripts/i18n_build.py.
const UNITS = window.WD_I18N_UNITS || {};
const INLINE = new Set(['A', 'B', 'STRONG', 'I', 'EM', 'SPAN', 'SMALL', 'CODE', 'KBD', 'SUP', 'SUB', 'MARK', 'U', 'S', 'TIME', 'ABBR', 'Q']);
const ATOMIC = new Set(['BR', 'IMG', 'SVG', 'WBR', 'svg']);
const SKIP_TAGS_U = new Set(['SCRIPT', 'STYLE', 'TEXTAREA', 'PRE', 'TEMPLATE', 'NOSCRIPT']);
const isSkip = n => SKIP_TAGS_U.has(n.tagName) || n.hasAttribute('data-i18n-skip') || n.getAttribute('translate') === 'no';
function onlyInline(el) {
  for (const c of el.children) {
    if (isSkip(c)) return false;
    if (ATOMIC.has(c.tagName)) continue;          // <br>, <img>, <svg>: kept whole
    if (!INLINE.has(c.tagName) || !onlyInline(c)) return false;
  }
  return true;
}
function unitKey(el, nodes) {
  const rec = node => {
    let s = '';
    for (const c of node.childNodes) {
      if (c.nodeType === 3) s += c.nodeValue;
      else if (c.nodeType === 1) {
        const i = nodes.length; nodes.push(c);
        s += ATOMIC.has(c.tagName) ? `{${i}/}` : `{${i}}${rec(c)}{/${i}}`;
      }
    }
    return s;
  };
  return rec(el).replace(/\s+/g, ' ').trim();
}
// rebuild the children from the English template, moving the original inline elements (ids, listeners kept)
function applyUnit(el, en, nodes) {
  const parts = en.split(/(\{\/?\d+\/?\})/);
  const stack = [document.createDocumentFragment()];
  for (const p of parts) {
    let m;
    if (!p) continue;
    if ((m = p.match(/^\{(\d+)\/\}$/))) stack[stack.length - 1].append(nodes[+m[1]]);
    else if ((m = p.match(/^\{(\d+)\}$/))) { const n = nodes[+m[1]]; n.replaceChildren(); stack[stack.length - 1].append(n); stack.push(n); }
    else if (/^\{\/\d+\}$/.test(p)) { if (stack.length > 1) stack.pop(); }
    else stack[stack.length - 1].append(document.createTextNode(p));
  }
  el.replaceChildren(stack[0]);
}
function tryUnit(el) {
  if (el.tagName === 'HTML' || el.tagName === 'HEAD' || el.tagName === 'BODY' || ATOMIC.has(el.tagName)) return false;
  if (!VI_RE.test(el.textContent) || !onlyInline(el)) return false;
  const nodes = [], k = unitKey(el, nodes), en = UNITS[k];
  if (en === undefined) return false;
  applyUnit(el, en, nodes);
  return true;
}

const ATTRS = ['title', 'placeholder', 'aria-label', 'alt', 'content'];
const SKIP_TAGS = new Set(['SCRIPT', 'STYLE', 'TEXTAREA', 'CODE', 'PRE']);
function skip(el) {
  for (let e = el; e && e.nodeType === 1; e = e.parentElement) {
    if (SKIP_TAGS.has(e.tagName) || e.hasAttribute('data-i18n-skip') || e.getAttribute('translate') === 'no') return true;
  }
  return false;
}
function doText(n) {
  const v = n.nodeValue;
  if (!v || !VI_RE.test(v)) return;
  if (n.parentElement && skip(n.parentElement)) return;
  const t = tr(v);
  if (t !== v) n.nodeValue = t;
}
function doAttrs(el) {
  if (el.closest && el.closest('[data-i18n-skip]')) return;
  // screenshots with an English version: <img data-src-en="…" data-height-en="…"> (height keeps the aspect ratio)
  if (el.tagName === 'IMG' && el.dataset.srcEn && el.getAttribute('src') !== el.dataset.srcEn) {
    if (el.dataset.heightEn) el.setAttribute('height', el.dataset.heightEn);
    el.setAttribute('src', el.dataset.srcEn);
  }
  // marks placed on those screenshots: <span class="pin" data-style-en="left:…;top:…">
  if (el.dataset && el.dataset.styleEn && el.getAttribute('style') !== el.dataset.styleEn) el.setAttribute('style', el.dataset.styleEn);
  for (const a of ATTRS) {
    if (a === 'content' && el.tagName !== 'META') continue;
    const v = el.getAttribute(a);
    if (v && VI_RE.test(v)) { const t = tr(v); if (t !== v) el.setAttribute(a, t); }
  }
}
// whole-sentence units first; what is left goes fragment by fragment
function visit(el) {
  if (SKIP_TAGS.has(el.tagName) || el.hasAttribute('data-i18n-skip') || el.getAttribute('translate') === 'no') return;
  doAttrs(el);
  if (tryUnit(el)) { for (const d of el.querySelectorAll('*')) doAttrs(d); return; }
  for (const c of [...el.childNodes]) {
    if (c.nodeType === 3) doText(c);
    else if (c.nodeType === 1) visit(c);
  }
}
function walk(root) {
  if (root.nodeType === 3) { doText(root); return; }
  if (root.nodeType === 9) root = root.documentElement;
  if (root.nodeType !== 1 || (root.parentElement && skip(root.parentElement))) return;
  visit(root);
}
new MutationObserver(list => {
  for (const m of list) {
    if (m.type === 'childList') { for (const n of m.addedNodes) walk(n); }
    else if (m.type === 'characterData') doText(m.target);
    else if (m.type === 'attributes' && m.target.nodeType === 1) doAttrs(m.target);
  }
}).observe(document.documentElement, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ATTRS });
const first = () => { walk(document.documentElement); if (VI_RE.test(document.title)) document.title = tr(document.title); };
if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', first); else first();
}
})();

// SITE_VISITS (2026-12-09): Cloudflare Web Analytics (below every page) counts visits, pages and referrers but not
// who comes back, how long a visit lasts, clicks to Telegram, nor the owner's own checks. This beacon sends those to
// the free chart server (POST https://fchart.wyckdelta.com/s/hit, counted cookie-less like the chart: daily salt,
// nothing kept per person; Privacy page section 1). localStorage keeps only the first-visit date ("wd-first") and the
// owner flag ("wd-owner", set once with ?owner=1 on the owner's devices, ?owner=0 clears). Only on wyckdelta.com.
(() => {
  'use strict';
  if (!/^(www\.)?wyckdelta\.com$/.test(location.hostname) || !navigator.sendBeacon) return;
  const URL_HIT = 'https://fchart.wyckdelta.com/s/hit';
  const ls = (k, v) => { try { if (v === undefined) return localStorage.getItem(k); if (v === null) localStorage.removeItem(k); else localStorage.setItem(k, v); } catch (e) {} return null; };
  const q = new URLSearchParams(location.search).get('owner');
  if (q === '1') ls('wd-owner', '1'); else if (q === '0') ls('wd-owner', null);
  const owner = ls('wd-owner') === '1' ? 1 : 0;
  const send = o => { try { navigator.sendBeacon(URL_HIT, new Blob([JSON.stringify(Object.assign({ o: owner }, o))], { type: 'text/plain' })); } catch (e) {} };
  const today = new Date().toISOString().slice(0, 10);
  const firstSeen = ls('wd-first');
  if (!firstSeen) ls('wd-first', today);
  let ref = '';
  try { const r = document.referrer && new URL(document.referrer); if (r && r.host !== location.host) ref = r.origin + '/'; } catch (e) {}
  send({ p: location.pathname, r: ref, ret: firstSeen && firstSeen < today ? 1 : 0 });
  // time actually looking at the page (tab visible), as on the chart (js/free/engage.js there)
  const MILESTONES = [[15, 'stay:15s'], [60, 'stay:60s'], [300, 'stay:5m'], [900, 'stay:15m']];
  let sec = 0, next = 0;
  const tick = setInterval(() => {
    if (document.visibilityState !== 'visible') return;
    sec += 5;
    while (next < MILESTONES.length && sec >= MILESTONES[next][0]) send({ ev: MILESTONES[next++][1] });
    if (next >= MILESTONES.length) clearInterval(tick);
  }, 5000);
  document.addEventListener('click', e => {
    const a = e.target && e.target.closest && e.target.closest('a[href*="t.me/"]');
    if (!a) return;
    const h = a.href || '';
    const ev = /t\.me\/wyckdelta_vip_bot\b/i.test(h)
      ? (/[?&]start=trial(?:&|$)/i.test(h) ? 'vip_trial' : 'vip_bot')
      : /t\.me\/wyckdeltachart\b/i.test(h) ? 'community_vip' : 'community_tg';
    send({ ev });
  }, true);
})();
