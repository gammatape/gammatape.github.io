/* "Hỏi Wyckdelta": the AI help chat (owner 2026-12-09). ONE file, kept identical in two repos:
   - wyckdelta.com (mach-thi-truong site/assist.js): a round button bottom-right opens the panel; questions go to
     https://fchart.wyckdelta.com/s/ask (the free server, src/free_ask.rs in Tuong-Chart-rust).
   - fchart (Tuong-Chart js/free/assist.js): no button of its own; js/free/engage.js opens it from the quick-setups
     popover (window.WDAssist.open()); questions go to /s/ask on the same server.
   The server answers only from wyckdelta.com's public pages, proves each quoted source word for word, never gives a
   price (hands off to the Telegram channel) and stores no text. The chat lives in this page's memory only: closing
   the tab forgets it. All text is set with textContent (answers come from a model: never parsed as HTML). */
(() => {
'use strict';
if (window.WDAssist) return;

const HOST = location.hostname;
const ON_SITE = /(^|\.)wyckdelta\.com$/.test(HOST) && !/^fchart\./.test(HOST);
const ENDPOINT = ON_SITE ? 'https://fchart.wyckdelta.com/s/ask' : '/s/ask';
const TELEGRAM = 'https://t.me/wyckdeltachart';
const VIP_BOT = 'https://t.me/wyckdelta_vip_bot'; // buy / renew VIP (payment bot)
const Q_MAX = 500;

function isEn() {
  try {
    if (window.WD_I18N) return !!window.WD_I18N.en;
    if (window.TC_I18N && window.TC_I18N.lang) return window.TC_I18N.lang === 'EN';
  } catch (e) { /* fall through */ }
  return /^en/i.test(document.documentElement.lang || '');
}
// I18N.t("vi", "en"): the pair form wyckdelta.com's scripts/i18n_build.py accepts without a dictionary entry
const I18N = { t: (vi, en) => (isEn() ? en : vi) };

const CSS = `
.wda-root{--wda-bg:var(--panel,#131722);--wda-bg2:var(--panel2,#1e222d);--wda-line:var(--line2,#363a45);--wda-text:var(--text,#d1d4dc);--wda-muted:var(--muted,#9aa1ad);--wda-acc:${ON_SITE ? 'var(--gold,#f5b301)' : '#2962ff'};--wda-on-acc:${ON_SITE ? 'var(--on-gold,#090d16)' : '#fff'};font:14px/1.5 ${ON_SITE ? 'var(--sans,system-ui,sans-serif)' : '-apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,sans-serif'};color:var(--wda-text)}
.wda-fab{position:fixed;right:18px;bottom:18px;z-index:2147483300;display:inline-flex;align-items:center;gap:8px;height:48px;padding:0 16px 0 13px;border-radius:24px;border:1px solid var(--wda-line);background:var(--wda-acc);color:var(--wda-on-acc);font:700 14px/1 inherit;cursor:pointer;box-shadow:0 10px 28px rgba(0,0,0,.45)}
.wda-fab svg{width:21px;height:21px;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
.wda-fab:focus-visible,.wda-root button:focus-visible,.wda-root a:focus-visible,.wda-root textarea:focus-visible{outline:2px solid var(--wda-acc);outline-offset:2px}
@media (max-width:899px){.wda-fab{right:12px;bottom:calc(84px + env(safe-area-inset-bottom,0px));height:44px;padding:0 13px 0 11px}}
/* phones: icon only, just above the tab bar, so it stays off the chart picture; the label is still read aloud */
@media (max-width:640px){.wda-fab{bottom:calc(66px + env(safe-area-inset-bottom,0px));width:44px;padding:0;justify-content:center}
.wda-fab span{position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%);white-space:nowrap}}
.wda-fab.wda-hide{display:none}
.wda-panel{position:fixed;right:18px;bottom:18px;z-index:2147483400;width:min(400px,calc(100vw - 24px));height:min(600px,calc(100vh - 36px));display:flex;flex-direction:column;background:var(--wda-bg);border:1px solid var(--wda-line);border-radius:14px;box-shadow:0 18px 48px rgba(0,0,0,.55);overflow:hidden}
.wda-panel[hidden]{display:none}
@media (max-width:600px){.wda-panel{inset:0;width:auto;height:auto;border-radius:0;border:0;padding-top:env(safe-area-inset-top,0px);padding-bottom:env(safe-area-inset-bottom,0px)}}
.wda-hd{display:flex;align-items:center;gap:10px;padding:12px 12px 10px 16px;border-bottom:1px solid var(--wda-line);background:var(--wda-bg2)}
.wda-hd b{font-size:15px}
.wda-badge{font:700 10.5px/1 inherit;letter-spacing:.04em;padding:3px 6px;border-radius:5px;background:var(--wda-acc);color:var(--wda-on-acc)}
.wda-x{margin-left:auto;width:36px;height:36px;border:0;border-radius:8px;background:transparent;color:var(--wda-muted);font-size:22px;line-height:1;cursor:pointer}
.wda-x:hover{background:rgba(127,127,127,.14);color:var(--wda-text)}
.wda-note{padding:8px 16px;font-size:12px;color:var(--wda-muted);border-bottom:1px solid var(--wda-line)}
.wda-log{flex:1;overflow-y:auto;padding:14px 14px 6px;display:flex;flex-direction:column;gap:10px;overscroll-behavior:contain}
.wda-msg{max-width:88%;padding:9px 12px;border-radius:12px;white-space:pre-wrap;overflow-wrap:anywhere}
.wda-me{align-self:flex-end;background:var(--wda-acc);color:var(--wda-on-acc);border-bottom-right-radius:4px}
.wda-ai{align-self:flex-start;background:var(--wda-bg2);border:1px solid var(--wda-line);border-bottom-left-radius:4px}
.wda-src{margin-top:8px;padding-top:7px;border-top:1px solid var(--wda-line);font-size:12px;color:var(--wda-muted);white-space:normal}
.wda-src a{display:block;margin-top:4px;color:var(--wda-text);text-decoration:underline;text-underline-offset:2px}
.wda-src q{display:block;font-style:italic;color:var(--wda-muted)}
.wda-tg{display:inline-flex;align-items:center;gap:6px;margin-top:9px;padding:7px 12px;border-radius:8px;background:var(--wda-acc);color:var(--wda-on-acc);font-weight:700;text-decoration:none;white-space:nowrap}
.wda-chips[hidden]{display:none}
.wda-chips{display:flex;flex-wrap:wrap;gap:6px;padding:0 14px 8px}
.wda-chip{border:1px solid var(--wda-line);background:transparent;color:var(--wda-text);border-radius:16px;padding:6px 11px;font:inherit;font-size:12.5px;cursor:pointer;text-align:left}
.wda-chip:hover{border-color:var(--wda-acc)}
.wda-wait{color:var(--wda-muted);font-style:italic}
.wda-form{display:flex;gap:8px;align-items:flex-end;padding:10px 12px;border-top:1px solid var(--wda-line);background:var(--wda-bg2)}
.wda-form textarea{flex:1;resize:none;min-height:40px;max-height:120px;padding:9px 11px;border-radius:10px;border:1px solid var(--wda-line);background:var(--wda-bg);color:var(--wda-text);font:inherit;font-size:16px;line-height:1.35}
@media (min-width:601px){.wda-form textarea{font-size:14px}}
.wda-send{height:40px;min-width:44px;padding:0 12px;border:0;border-radius:10px;background:var(--wda-acc);color:var(--wda-on-acc);font:700 14px/1 inherit;cursor:pointer}
.wda-send:disabled{opacity:.5;cursor:default}
.wda-ft{padding:0 12px 9px;background:var(--wda-bg2);font-size:11.5px;color:var(--wda-muted);text-align:center}
.wda-ft a{color:inherit}
`;

const ICON = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M21 12a8 8 0 0 1-11.6 7.1L4 20l1-4.6A8 8 0 1 1 21 12z"/><path d="M8.5 10.5h7M8.5 13.5h4"/></svg>';

let root = null, panel = null, log = null, input = null, send = null, chips = null, fab = null;
let builtEn = null, busy = false, lastFocus = null;
const turns = [];   // [question, answer] pairs of this page view only

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text != null) e.textContent = text;
  return e;
}

function vipBotBtn() {
  const a = el('a', 'wda-tg', I18N.t("Mua / gia hạn VIP qua bot Telegram", "Buy / renew VIP via the Telegram bot"));
  a.href = VIP_BOT; a.target = '_blank'; a.rel = 'noopener noreferrer';
  return a;
}

function telegramBtn() {
  const a = el('a', 'wda-tg', I18N.t("Hỏi trên Telegram Wyckdelta Chart", "Ask on Telegram: Wyckdelta Chart"));
  a.href = TELEGRAM; a.target = '_blank'; a.rel = 'noopener noreferrer';
  return a;
}

function addMsg(who, text) {
  const m = el('div', 'wda-msg ' + (who === 'me' ? 'wda-me' : 'wda-ai'), text);
  log.appendChild(m);
  log.scrollTop = log.scrollHeight;
  return m;
}

function showAnswer(m, v) {
  m.classList.remove('wda-wait');
  m.textContent = (v && v.answer) || I18N.t("Chưa trả lời được, bạn thử lại sau.", "No answer right now, please try again later.");
  const src = Array.isArray(v && v.sources) ? v.sources.filter(s => s && typeof s.url === 'string' && /^https:\/\/wyckdelta\.com\//.test(s.url)) : [];
  if (src.length) {
    const box = el('div', 'wda-src', I18N.t("Nguồn:", "Sources:"));
    for (const s of src) {
      const a = el('a', null, s.title || s.url);
      a.href = s.url; a.target = ON_SITE ? '_self' : '_blank'; a.rel = 'noopener';
      box.appendChild(a);
      if (s.quote) box.appendChild(el('q', null, s.quote));
    }
    m.appendChild(box);
  }
  if (v && v.handoff === 'vip') m.appendChild(vipBotBtn());
  else if (v && (v.handoff === 'human' || v.off)) m.appendChild(telegramBtn());
  log.scrollTop = log.scrollHeight;
}

async function ask(q) {
  q = (q || '').trim().slice(0, Q_MAX);
  if (q.length < 2 || busy) return;
  busy = true; send.disabled = true; chips.hidden = true;
  addMsg('me', q);
  const wait = addMsg('ai', I18N.t("Đang tìm trong tài liệu Wyckdelta…", "Searching Wyckdelta's documents…"));
  wait.classList.add('wda-wait');
  let v = null;
  try {
    const r = await fetch(ENDPOINT, {
      method: 'POST',
      headers: { 'Content-Type': 'text/plain;charset=UTF-8' },
      body: JSON.stringify({ q, lang: isEn() ? 'en' : 'vi', h: turns.slice(-2) }),
      credentials: 'omit',
    });
    if (r.status === 429) v = { answer: I18N.t("Bạn hỏi hơi nhanh, đợi một phút rồi hỏi tiếp nhé.", "Too many questions at once, please wait a minute.") };
    else if (r.ok) v = await r.json();
  } catch (e) { /* offline: the fixed text below */ }
  if (!v) v = { answer: I18N.t("Không kết nối được tới trợ lý. Bạn thử lại sau hoặc hỏi trên Telegram.", "Could not reach the assistant. Try again later or ask on Telegram."), off: true };
  showAnswer(wait, v);
  if (v.answer && !v.off) turns.push([q, String(v.answer).slice(0, 1500)]);
  busy = false; send.disabled = false;
  input.focus();
}

function build() {
  const en = isEn();
  if (panel && builtEn === en) return;
  if (panel) panel.remove();
  builtEn = en;
  turns.length = 0;
  panel = el('div', 'wda-panel');
  panel.hidden = true;
  panel.setAttribute('role', 'dialog');
  panel.setAttribute('aria-label', I18N.t("Hỏi Wyckdelta, trợ lý AI", "Ask Wyckdelta, AI assistant"));
  const hd = el('div', 'wda-hd');
  hd.appendChild(el('b', null, I18N.t("Hỏi Wyckdelta", "Ask Wyckdelta")));
  hd.appendChild(el('span', 'wda-badge', 'AI'));
  const x = el('button', 'wda-x', '×');
  x.type = 'button';
  x.setAttribute('aria-label', I18N.t("Đóng", "Close"));
  x.onclick = close;
  hd.appendChild(x);
  panel.appendChild(hd);
  panel.appendChild(el('div', 'wda-note', I18N.t("Trợ lý AI trả lời theo tài liệu công khai của Wyckdelta, có thể sai; không phải tư vấn đầu tư. Không gửi thông tin cá nhân.", "An AI assistant that answers from Wyckdelta's public documents and can be wrong; not investment advice. Do not share personal data.")));
  log = el('div', 'wda-log');
  log.setAttribute('aria-live', 'polite');
  panel.appendChild(log);
  addMsg('ai', I18N.t("Chào bạn! Mình trả lời các câu hỏi về Wyckdelta Chart, cách dùng và các bài học trên wyckdelta.com. Mỗi câu trả lời kèm nguồn để bạn tự kiểm.", "Hi! I answer questions about Wyckdelta Chart, how to use it and the lessons on wyckdelta.com. Every answer comes with its source so you can check it."));
  chips = el('div', 'wda-chips');
  const starters = [
    I18N.t("Wyckdelta Chart là gì?", "What is Wyckdelta Chart?"),
    I18N.t("Bản Free có những gì?", "What does the free version include?"),
    I18N.t("Nên bắt đầu học từ bài nào?", "Where should I start learning?"),
  ];
  for (const s of starters) {
    const c = el('button', 'wda-chip', s);
    c.type = 'button';
    c.onclick = () => ask(s);
    chips.appendChild(c);
  }
  panel.appendChild(chips);
  const form = el('form', 'wda-form');
  input = el('textarea');
  input.rows = 1;
  input.maxLength = Q_MAX;
  input.placeholder = I18N.t("Nhập câu hỏi…", "Type your question…");
  input.setAttribute('aria-label', I18N.t("Câu hỏi", "Question"));
  input.addEventListener('input', () => { input.style.height = 'auto'; input.style.height = Math.min(120, input.scrollHeight) + 'px'; });
  input.addEventListener('keydown', e => {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); form.requestSubmit(); }
  });
  send = el('button', 'wda-send', I18N.t("Gửi", "Send"));
  send.type = 'submit';
  form.appendChild(input);
  form.appendChild(send);
  form.onsubmit = e => {
    e.preventDefault();
    const q = input.value;
    input.value = '';
    input.style.height = 'auto';
    ask(q);
  };
  panel.appendChild(form);
  const ft = el('div', 'wda-ft');
  ft.appendChild(document.createTextNode(I18N.t("Cần người thật? ", "Need a person? ")));
  const tg = el('a', null, 'Telegram Wyckdelta Chart');
  tg.href = TELEGRAM; tg.target = '_blank'; tg.rel = 'noopener noreferrer';
  ft.appendChild(tg);
  panel.appendChild(ft);
  panel.addEventListener('keydown', e => { if (e.key === 'Escape') close(); });
  root.appendChild(panel);
}

function mount() {
  if (root) return;
  const st = document.createElement('style');
  st.textContent = CSS;
  (document.head || document.documentElement).appendChild(st);
  root = el('div', 'wda-root');
  root.setAttribute('data-i18n-skip', '1');
  document.body.appendChild(root);
  if (ON_SITE) {
    fab = el('button', 'wda-fab');
    fab.type = 'button';
    fab.innerHTML = ICON;
    fab.appendChild(el('span', null, I18N.t("Hỏi Wyckdelta", "Ask Wyckdelta")));
    fab.setAttribute('aria-haspopup', 'dialog');
    fab.onclick = open;
    root.appendChild(fab);
  }
}

function open() {
  mount();
  build();
  lastFocus = document.activeElement;
  panel.hidden = false;
  if (fab) fab.classList.add('wda-hide');
  setTimeout(() => input && input.focus(), 30);
}

function close() {
  if (!panel) return;
  panel.hidden = true;
  if (fab) { fab.classList.remove('wda-hide'); fab.focus(); }
  else if (lastFocus && lastFocus.focus) lastFocus.focus();
}

window.WDAssist = { open, close };
if (ON_SITE) {
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', mount);
  else mount();
}
})();
