/* Liquidation heatmap page (/thi-truong/heatmap-thanh-ly/), crypto. An ESTIMATE of where leveraged positions could be
   liquidated: not resting orders, not liquidations that happened. Method: open interest x common leverage tiers; shorts are liquidated above
   price, longs below; a level is gone from the candle that trades through it; brightness is relative to the
   largest cell in view.
   The reader's browser asks the exchanges' public REST APIs; wyckdelta.com receives, stores and relays nothing:
     Binance USD-M  /fapi/v1/klines, /futures/data/openInterestHist (the latest 30 days only)
     Bybit linear   /v5/market/kline, /v5/market/open-interest (singleOpenInterest = one side, as Binance)
   The top half is pure and loads in node (tools/tests/liqmap.test.mjs). */
(() => {
'use strict';

// ---------------------------------------------------------------- the estimate (pure)
/* o = { per: ms, k: candles [[t, o, h, l, c], ...] ascending, oi: { ex: {t, v} } (coins, one side, snapshot at t),
   levs: [leverage, ...] (equal weights), mmr: maintenance margin (fraction), step: row height (price) }
   Per candle: (1) its low / high empties the levels it reached; (2) OI that left beyond that closes older positions in
   proportion; (3) OI that came in opens positions over the candle's range, a long liquidated near entry x (1 - 1/L + mmr),
   a short near entry x (1 + 1/L - mmr).
   -> null or { n, rows, lo, step, heat: Float32Array(n x rows) USD left after each candle, known: candles with OI, oiUsd } */
const PTS = 5, MAX_CELLS = 4e6;
function build(o) {
  const k = o.k, n = k.length, levs = o.levs.filter(l => 1 / l > o.mmr);
  if (n < 2 || !levs.length || !(o.step > 0)) return null;
  let pl = Infinity, ph = -Infinity;
  for (const c of k) { if (c[3] < pl) pl = c[3]; if (c[2] > ph) ph = c[2]; }
  if (!(pl > 0) || !isFinite(ph)) return null;
  const reach = Math.max(...levs.map(l => 1 / l));
  let step = o.step, lo, rows;
  for (;; step *= 2) {
    lo = Math.floor(pl * (1 - reach) / step) * step; rows = Math.ceil((ph * (1 + reach) - lo) / step) + 1;
    if (rows * n <= MAX_CELLS) break;
  }
  const heat = new Float32Array(n * rows), L = new Float64Array(rows), S = new Float64Array(rows);
  const dOi = new Float64Array(n), tot = new Float64Array(n);
  for (const ex of Object.keys(o.oi)) {   // a candle's change = snapshot at its close - at its open, per exchange
    const s = o.oi[ex], m = s.t.length, at = new Map(s.t.map((t, i) => [t, s.v[i]]));
    for (let i = 0; i < n; i++) {
      const a = at.get(k[i][0]);
      let b = at.get(k[i][0] + o.per);
      if (b === undefined && i === n - 1 && m && s.t[m - 1] > k[i][0]) b = s.v[m - 1];   // still forming
      if (a > 0 && b > 0) { dOi[i] += b - a; tot[i] += a; }
    }
  }
  const rowOf = p => Math.floor((p - lo) / step);
  let bot = rows, top = -1, known = 0;
  const add = (A, r, q) => { A[r] += q; if (r < bot) bot = r; if (r > top) top = r; };
  for (let i = 0; i < n; i++) {
    const c = k[i], h = c[2], l = c[3], mid = (h + l + c[4]) / 3;
    let a = 0, b = 0;
    for (let r = Math.max(0, rowOf(l)); r <= top; r++) { a += L[r]; L[r] = 0; }
    for (let r = Math.min(rowOf(h), top); r >= bot; r--) { b += S[r]; S[r] = 0; }
    if (tot[i] > 0) {
      known++;
      const usd = tot[i] * mid, d = dOi[i] * mid;
      if (d < 0) {
        const fl = Math.max(0, 1 - Math.max(0, -d - a) / usd), fs = Math.max(0, 1 - Math.max(0, -d - b) / usd);
        for (let r = bot; r <= top; r++) { L[r] *= fl; S[r] *= fs; }
      } else if (d > 0) {
        const rc = rowOf(c[4]);
        for (const lev of levs) {
          const dist = 1 / lev - o.mmr, q = d / levs.length / PTS;
          for (let j = 0; j < PTS; j++) {   // a level the close is already past would have gone inside this candle
            const e = l + (h - l) * (j + 0.5) / PTS, x = rowOf(e * (1 - dist)), y = rowOf(e * (1 + dist));
            if (x < rc) add(L, x, q);
            if (y > rc) add(S, y, q);
          }
        }
      }
    }
    for (let r = bot, base = i * rows; r <= top; r++) heat[base + r] = L[r] + S[r];
  }
  return { n, rows, lo, step, heat, known };
}
// row height: pct % of price, rounded to 1 / 2 / 2.5 / 5 x 10^k so it does not move with every tick
function niceStep(price, pct) {
  const x = price * pct / 100, p = Math.pow(10, Math.floor(Math.log10(x)));
  return [1, 2, 2.5, 5, 10].reduce((a, q) => (Math.abs(Math.log(q * p / x)) < Math.abs(Math.log(a / x)) ? q * p : a), p);
}
const VIRIDIS = [[68, 1, 84], [59, 82, 139], [33, 145, 140], [94, 201, 98], [253, 231, 37]];   // matplotlib, CC0
function mix(x) {
  const p = Math.min(1, Math.max(0, x)) * 4, i = Math.min(3, Math.floor(p)), f = p - i;
  return VIRIDIS[i].map((a, q) => Math.round(a + (VIRIDIS[i + 1][q] - a) * f));
}
/* a cell's share of the largest one in view -> -1 (not drawn) or its place 0..1 on the scale */
const CUT = 10, FULL = 85;
function shade(x, max) {
  const p = max > 0 ? 100 * x / max : 0;
  return p < CUT || p <= 0 ? -1 : Math.min(1, (p - CUT) / (FULL - CUT));
}
/* the densest band (3 rows together) of the last candle on each side of price, rows r0..r1 -> { up, dn }: {row, usd} | null */
function densest(R, price, r0, r1) {
  const b = (R.n - 1) * R.rows, rc = Math.floor((price - R.lo) / R.step), out = { up: null, dn: null };
  const at = r => (r >= 0 && r < R.rows ? R.heat[b + r] : 0);
  for (let r = Math.max(0, r0); r <= Math.min(R.rows - 1, r1); r++) {
    if (r === rc) continue;
    const side = r > rc ? 'up' : 'dn', far = q => (r > rc ? q > rc : q < rc);
    const usd = [r - 1, r, r + 1].reduce((s, q) => s + (far(q) ? at(q) : 0), 0);
    if (at(r) > 0 && (!out[side] || usd > out[side].usd)) out[side] = { row: r, usd };
  }
  return out;
}
/* rows [[t, ...], ...] merged by time, a newer row wins, ascending, at most the last keep */
function merge(old, rows, keep) {
  const m = new Map(old.map(r => [r[0], r]));
  for (const r of rows) m.set(r[0], r);
  return [...m.values()].sort((a, b) => a[0] - b[0]).slice(-keep);
}

const pure = { build, niceStep, mix, shade, densest, merge };
if (typeof module !== 'undefined' && module.exports) { module.exports = pure; return; }

// ---------------------------------------------------------------- the page
const root = document.querySelector('[data-liqmap]');
if (!root) return;
const I18N = window.WD_I18N || { en: false, locale: 'vi-VN', t: vi => vi };
const LOC = I18N.locale || (I18N.en ? 'en-US' : 'vi-VN');
const $ = s => root.querySelector(s);
const nf = (x, d) => new Intl.NumberFormat(LOC, { minimumFractionDigits: d, maximumFractionDigits: d }).format(x);
const usdT = x => {
  if (x < 1000) return nf(x, 0);
  const [d, u] = x >= 1e9 ? [1e9, I18N.t("tỷ", "B")] : x >= 1e6 ? [1e6, I18N.t("triệu", "M")] : [1e3, I18N.t("nghìn", "K")];
  return nf(x / d, x / d < 10 ? 1 : 0) + (I18N.en ? '' : ' ') + u;
};
const digits = step => Math.max(0, Math.min(8, Math.ceil(-Math.log10(step) - 1e-9)));
const rowDigits = step => (step < 10 && step / 10 ** Math.floor(Math.log10(step)) === 2.5 ? digits(step) + 1 : digits(step));
const pDigits = p => (p >= 10000 ? 1 : p >= 100 ? 2 : p >= 1 ? 3 : 5);

const COINS = ['BTC', 'ETH', 'SOL', 'XRP', 'BNB', 'DOGE'];
/* show: candles on screen, all: candles computed (the ones before the screen fill it with positions opened earlier; the
   page asks for 30 days of open interest at most, so the 30 day view has none) */
const RANGES = {
  '24h': { per: 300000, bn: '5m', by: '5', oi: '5min', show: 288, all: 576 },
  '3d': { per: 900000, bn: '15m', by: '15', oi: '15min', show: 288, all: 768 },
  '7d': { per: 1800000, bn: '30m', by: '30', oi: '30min', show: 336, all: 768 },
  '30d': { per: 3600000, bn: '1h', by: '60', oi: '1h', show: 716, all: 716 },
};
const ZOOMS = { near: 0.025, mid: 0.06, wide: 0.11 };
const LEVS = [10, 25, 50, 100], MMR = 0.005, ROW_PCT = 0.1;
const q = new URLSearchParams(location.search);
const V = {
  coin: COINS.includes((q.get('coin') || '').toUpperCase()) ? q.get('coin').toUpperCase() : 'BTC',
  range: RANGES[q.get('range')] ? q.get('range') : '3d',
  zoom: ZOOMS[q.get('zoom')] ? q.get('zoom') : 'mid',
  levs: new Set(LEVS),
};

// ---------------------------------------------------------------- data
const FAPI = 'https://fapi.binance.com', BYBIT = 'https://api.bybit.com/v5/market';
const wait = { bn: 0, by: 0 };   // an exchange that refused for rate (418 / 429 / 403 / 451) is left alone until then
async function getJson(ex, url) {
  if (Date.now() < wait[ex]) throw new Error(ex + ' paused');
  const ac = new AbortController(), timer = setTimeout(() => ac.abort(), 12000);
  try {
    const r = await fetch(url, { signal: ac.signal, credentials: 'omit' });
    if (!r.ok) {
      if ([403, 418, 429, 451].includes(r.status)) wait[ex] = Date.now() + Math.max(300, +r.headers.get('retry-after') || 0) * 1000;
      const e = new Error(ex + ' HTTP ' + r.status); e.status = r.status; throw e;
    }
    const j = await r.json();
    if (ex === 'by' && j.retCode !== 0) {
      if ([10006, 10018].includes(j.retCode)) wait.by = Date.now() + 300000;
      throw new Error('bybit ' + j.retCode);
    }
    return j;
  } finally { clearTimeout(timer); }
}
const good = r => r.every(Number.isFinite);
const SRC = {
  bn: {
    candles: async (coin, R, n) => (await getJson('bn', `${FAPI}/fapi/v1/klines?symbol=${coin}USDT&interval=${R.bn}&limit=${n}`))
      .map(r => [+r[0], +r[1], +r[2], +r[3], +r[4]]).filter(good),
    page: 500,
    oi: async (coin, R, n, end) => (await getJson('bn', `${FAPI}/futures/data/openInterestHist?symbol=${coin}USDT&period=${R.bn}&limit=${n}${end ? '&endTime=' + end : ''}`))
      .map(r => [+r.timestamp, +r.sumOpenInterest]).filter(good),
  },
  by: {
    candles: async (coin, R, n) => (await getJson('by', `${BYBIT}/kline?category=linear&symbol=${coin}USDT&interval=${R.by}&limit=${n}`)).result.list
      .map(r => [+r[0], +r[1], +r[2], +r[3], +r[4]]).filter(good),
    page: 200,
    oi: async (coin, R, n, end) => (await getJson('by', `${BYBIT}/open-interest?category=linear&symbol=${coin}USDT&intervalTime=${R.oi}&limit=${n}${end ? '&endTime=' + end : ''}`)).result.list
      .map(r => [+r.timestamp, r.singleOpenInterest != null && r.singleOpenInterest !== '' ? +r.singleOpenInterest : +r.openInterest / 2]).filter(good),
  },
};
const NAMES = { bn: 'Binance', by: 'Bybit' };
const store = new Map();   // "BTC|3d" -> { k, kx, oi: {bn, by}, full, at, ver, oiErr, ready }

async function candles(coin, R, n, first) {
  const order = first === 'by' ? ['by', 'bn'] : ['bn', 'by'];
  let err;
  for (const ex of order) {
    try { const k = merge([], await SRC[ex].candles(coin, R, n), n); if (k.length) return { k, ex }; } catch (e) { err = e; }
  }
  throw err || new Error('no candles');
}
async function oiAll(ex, coin, R, from) {
  let out = [], end = 0;
  for (let i = 0; i < 6; i++) {
    let rows;
    try { rows = await SRC[ex].oi(coin, R, SRC[ex].page, end); } catch (e) { if (out.length) break; throw e; }   // older pages missing: use what came
    const n0 = out.length;
    out = merge(out, rows, 5000);
    if (rows.length < SRC[ex].page || out.length === n0 || out[0][0] <= from) break;
    end = out[0][0] - 1;
  }
  return out;
}
const noOi = D => !D.oi.bn.length && !D.oi.by.length;
async function full(key, coin, R) {
  const D = { k: [], kx: '', oi: { bn: [], by: [] }, oiErr: 0, ready: false, at: 0, ver: 0 }, old = store.get(key), keep = old && old.ready;
  const from = Date.now() - R.all * R.per;
  const oi = ['bn', 'by'].map(ex => oiAll(ex, coin, R, from).then(r => { D.oi[ex] = r; }, () => { D.oiErr++; }));
  const c = await candles(coin, R, R.all);
  D.k = c.k; D.kx = c.ex; D.ver++;
  if (!keep) { store.set(key, D); paintIf(key); }   // the candles first, the heat when it is known; a map already there stays until then
  await Promise.all(oi);
  if (keep && noOi(D) && !noOi(old)) throw new Error('no open interest');   // the old map is worth more than an empty one
  D.ready = true; D.at = Date.now(); D.ver++; store.set(key, D);
  return D;
}
async function fresh(D, coin, R) {   // the newest rows of what is on screen
  const c = await candles(coin, R, 5, D.kx), last = D.k[D.k.length - 1][0];
  if (c.ex !== D.kx || c.k[0][0] > last) return false;   // another exchange answers, or away too long: load it all again
  D.k = merge(D.k, c.k, R.all);
  await Promise.all(['bn', 'by'].map(async ex => {
    if (!D.oi[ex].length) return;
    try { D.oi[ex] = merge(D.oi[ex], await SRC[ex].oi(coin, R, 5, 0), 5000); } catch (e) { /* the next round tries again */ }
  }));
  D.at = Date.now(); D.ver++;
  return true;
}

const busy = new Set();
let timer = 0, fails = 0, failed = false;
const keyNow = () => V.coin + '|' + V.range;
async function load() {
  clearTimeout(timer);
  const key = keyNow(), coin = V.coin, R = RANGES[V.range];
  if (busy.has(key)) return;
  busy.add(key);
  try {
    const D = store.get(key);
    // every exchange failed for OI, or one did a while ago: ask for everything again
    const again = !D || !D.ready || noOi(D) || (D.oiErr && Date.now() - D.at0 > 300000);
    if (again || !(await fresh(D, coin, R))) { const N = await full(key, coin, R); N.at0 = Date.now(); }
    if (key === keyNow()) { failed = false; fails = 0; }
  } catch (e) {
    if (key === keyNow()) { failed = true; fails++; }
  }
  busy.delete(key);
  if (key !== keyNow()) return;
  paint();
  timer = setTimeout(tick, failed ? Math.min(300000, 15000 * 2 ** (fails - 1)) : 60000);
}
const tick = () => { if (!document.hidden) load(); };
document.addEventListener('visibilitychange', () => {
  const D = store.get(keyNow());
  if (!document.hidden && (!D || Date.now() - D.at > 60000)) load();
});
const paintIf = key => { if (key === keyNow()) paint(); };

// ---------------------------------------------------------------- drawing
const box = $('.lq-plot'), cv = $('canvas'), ctx = cv.getContext('2d'), tip = $('.lq-tip');
const pic = document.createElement('canvas');
const UP = '#f1f5f9', DOWN = '#ff6b6b', FONT = '500 11px "JetBrains Mono", ui-monospace, Consolas, monospace';
let M = null, G = null, cur = null, raf = 0;   // model, geometry of the last frame, pointer

function model() {
  const D = store.get(keyNow());
  if (!D || D.k.length < 2) return null;
  const R = RANGES[V.range], key = [keyNow(), D.ver, [...V.levs].join()].join('|');
  if (M && M.D === D && M.key === key) return M;
  const oi = {};
  for (const ex of ['bn', 'by']) if (D.oi[ex].length) oi[ex] = { t: D.oi[ex].map(r => r[0]), v: D.oi[ex].map(r => r[1]) };
  const k = D.k, price = k[k.length - 1][4], src = Object.keys(oi);
  const res = src.length ? build({ per: R.per, k, oi, levs: [...V.levs], mmr: MMR, step: niceStep(price, ROW_PCT) }) : null;
  M = { D, key, k, res: res && res.known ? res : null, src, price, i0: Math.max(0, k.length - R.show),
    oiUsd: src.reduce((s, ex) => s + oi[ex].v[oi[ex].v.length - 1], 0) * price };
  return M;
}
const paint = () => { if (!raf) raf = requestAnimationFrame(() => { raf = 0; draw(); }); };

function priceTicks(a, b, n) {
  const s = (b - a) / n, p = 10 ** Math.floor(Math.log10(s)), step = [1, 2, 2.5, 5, 10].map(x => x * p).find(x => x >= s), out = [];
  for (let v = Math.ceil(a / step) * step; v <= b; v += step) out.push(v);
  return { out, d: rowDigits(step) };
}
const HOUR = 3600000;
const localDay = t => { const d = new Date(t); return t - d.getTimezoneOffset() * 60000; };
const two = x => String(x).padStart(2, '0');
const hm = t => { const d = new Date(t); return two(d.getHours()) + ':' + two(d.getMinutes()); };
const dm = t => { const d = new Date(t); return I18N.en ? new Intl.DateTimeFormat(LOC, { day: '2-digit', month: 'short' }).format(d) : two(d.getDate()) + '/' + two(d.getMonth() + 1); };

function draw() {
  const m = model(), dpr = window.devicePixelRatio || 1, W = box.clientWidth, H = box.clientHeight;
  if (!W || !H) return;
  if (cv.width !== Math.round(W * dpr) || cv.height !== Math.round(H * dpr)) { cv.width = Math.round(W * dpr); cv.height = Math.round(H * dpr); }
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.fillStyle = '#0b0f17'; ctx.fillRect(0, 0, W, H);
  ctx.font = FONT;
  status(m);
  G = null;
  if (!m) { tip.hidden = true; return; }
  const k = m.k, n = k.length, i0 = m.i0, cols = n - i0, R = m.res;
  let lo = Infinity, hi = -Infinity;
  for (let i = i0; i < n; i++) { if (k[i][3] < lo) lo = k[i][3]; if (k[i][2] > hi) hi = k[i][2]; }
  const pad = ZOOMS[V.zoom], a = lo - m.price * pad, b = hi + m.price * pad;
  const axis = Math.ceil(ctx.measureText(nf(b, pDigits(m.price))).width) + 14, side = R && W >= 700 ? Math.round(W * 0.1) : 0;
  const x1 = W - axis - side, y0 = 8, y1 = H - 24, sp = x1 / cols;
  const Y = p => y1 - (p - a) / (b - a) * (y1 - y0), X = i => (i - i0) * sp;
  let max = 0, r0 = 0, r1 = -1;
  if (R) {
    r0 = Math.max(0, Math.floor((a - R.lo) / R.step)); r1 = Math.min(R.rows - 1, Math.floor((b - R.lo) / R.step));
    for (let i = i0; i < n; i++) for (let r = r0, z = i * R.rows; r <= r1; r++) if (R.heat[z + r] > max) max = R.heat[z + r];
    const w = cols, h = r1 - r0 + 1;
    pic.width = w; pic.height = h;
    const g = pic.getContext('2d'), img = g.createImageData(w, h), px = new Uint32Array(img.data.buffer);
    for (let i = i0; i < n; i++) for (let r = r0, z = i * R.rows; r <= r1; r++) {
      const s = shade(R.heat[z + r], max);
      if (s >= 0) px[(r1 - r) * w + i - i0] = LUT[Math.round(s * 255)];
    }
    g.putImageData(img, 0, 0);
    ctx.save(); ctx.beginPath(); ctx.rect(0, y0, x1, y1 - y0); ctx.clip();
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(pic, 0, Y(R.lo + (r1 + 1) * R.step), x1, Y(R.lo + r0 * R.step) - Y(R.lo + (r1 + 1) * R.step));
    ctx.restore();
  }
  // what is left now, by price: shorts above, longs below
  if (side) {
    const z = (n - 1) * R.rows;
    let mx = 0;
    for (let r = r0; r <= r1; r++) mx = Math.max(mx, R.heat[z + r]);
    for (let r = r0; r <= r1; r++) {
      const v = R.heat[z + r];
      if (!(v > 0) || !mx) continue;
      const yt = Y(R.lo + (r + 1) * R.step), hh = Y(R.lo + r * R.step) - yt;
      ctx.fillStyle = R.lo + r * R.step > m.price ? 'rgba(239,83,80,.85)' : 'rgba(38,166,154,.9)';
      if (yt >= y0 - hh && yt < y1) ctx.fillRect(x1 + 4, yt, (side - 8) * v / mx, Math.max(1, hh - (hh > 3 ? 1 : 0)));
    }
    ctx.fillStyle = 'rgba(148,163,184,.25)'; ctx.fillRect(x1, y0, 1, y1 - y0);
  }
  // axes
  ctx.textBaseline = 'middle'; ctx.textAlign = 'left';
  const pt = priceTicks(a, b, Math.max(4, Math.floor((y1 - y0) / 56)));
  for (const p of pt.out) {
    const y = Math.round(Y(p)) + 0.5;
    if (y < y0 + 6 || y > y1 - 6) continue;
    ctx.fillStyle = 'rgba(148,163,184,.12)'; ctx.fillRect(0, y - 0.5, x1, 1);
    ctx.fillStyle = '#9aa8c0'; ctx.fillText(nf(p, pt.d), W - axis + 7, y);
  }
  const R0 = RANGES[V.range], stepT = [HOUR, 2 * HOUR, 3 * HOUR, 6 * HOUR, 12 * HOUR, 24 * HOUR, 48 * HOUR, 120 * HOUR].find(s => s / R0.per * sp >= 58) || 240 * HOUR;
  ctx.textAlign = 'center';
  for (let i = i0; i < n; i++) {
    const lt = localDay(k[i][0]), x = X(i) + sp / 2;
    if (lt % stepT >= R0.per || x < 22 || x > x1 - 18) continue;
    ctx.fillStyle = 'rgba(148,163,184,.10)'; ctx.fillRect(Math.round(x), y0, 1, y1 - y0);
    ctx.fillStyle = '#9aa8c0'; ctx.fillText(lt % (24 * HOUR) < R0.per ? dm(k[i][0]) : hm(k[i][0]), x, H - 11);
  }
  // candles
  if (sp >= 2) {
    const bw = Math.max(1, Math.floor(sp * 0.7));
    for (let i = i0; i < n; i++) {
      const c = k[i], x = X(i) + sp / 2, up = c[4] >= c[1], yo = Y(c[1]), yc = Y(c[4]);
      ctx.fillStyle = up ? UP : DOWN;
      ctx.fillRect(x - 0.5, Y(c[2]), 1, Math.max(1, Y(c[3]) - Y(c[2])));
      ctx.fillRect(x - bw / 2, Math.min(yo, yc), bw, Math.max(1, Math.abs(yo - yc)));
    }
  } else {   // too narrow for bodies: the range and the close
    ctx.fillStyle = 'rgba(241,245,249,.45)';
    for (let i = i0; i < n; i++) ctx.fillRect(X(i), Y(k[i][2]), Math.max(0.6, sp), Math.max(1, Y(k[i][3]) - Y(k[i][2])));
    ctx.strokeStyle = UP; ctx.lineWidth = 1.4; ctx.lineJoin = 'round'; ctx.beginPath();
    for (let i = i0; i < n; i++) ctx[i === i0 ? 'moveTo' : 'lineTo'](X(i) + sp / 2, Y(k[i][4]));
    ctx.stroke();
  }
  // last price
  const yp = Math.round(Y(m.price));
  ctx.setLineDash([3, 3]); ctx.strokeStyle = 'rgba(245,179,1,.8)'; ctx.lineWidth = 1;
  ctx.beginPath(); ctx.moveTo(0, yp + 0.5); ctx.lineTo(W - axis, yp + 0.5); ctx.stroke(); ctx.setLineDash([]);
  tag(W - axis, yp, axis, nf(m.price, pDigits(m.price)), '#f5b301', '#090d16');
  G = { x1, y0, y1, a, b, sp, i0, n, axis, W, H, max, r0, r1 };
  tiles(m, max);
  hover(m);
}
function tag(x, y, w, text, bg, fg) {
  ctx.fillStyle = bg; ctx.fillRect(x + 1, y - 9, w - 1, 18);
  ctx.fillStyle = fg; ctx.textAlign = 'left'; ctx.textBaseline = 'middle'; ctx.fillText(text, x + 7, y);
}
const LUT = Uint32Array.from({ length: 256 }, (_, i) => {   // little endian ABGR; faint cells more transparent
  const c = mix(i / 255), al = Math.round(255 * (0.4 + 0.5 * i / 255));
  return ((al << 24) | (c[2] << 16) | (c[1] << 8) | c[0]) >>> 0;
});

function hover(m) {
  const R = m.res;
  if (!cur || !G || cur.x < 0 || cur.x > G.x1 || cur.y < G.y0 || cur.y > G.y1) { tip.hidden = true; return; }
  const i = Math.min(G.n - 1, G.i0 + Math.floor(cur.x / G.sp)), p = G.a + (G.y1 - cur.y) / (G.y1 - G.y0) * (G.b - G.a);
  ctx.setLineDash([2, 3]); ctx.strokeStyle = 'rgba(226,232,240,.6)'; ctx.lineWidth = 1; ctx.beginPath();
  const x = Math.round((i - G.i0 + 0.5) * G.sp) + 0.5, y = Math.round(cur.y) + 0.5;
  ctx.moveTo(x, G.y0); ctx.lineTo(x, G.y1); ctx.moveTo(0, y); ctx.lineTo(G.W - G.axis, y); ctx.stroke(); ctx.setLineDash([]);
  tag(G.W - G.axis, y, G.axis, nf(p, pDigits(m.price)), '#334155', '#f8fafc');
  const c = m.k[i], rows = [[I18N.t("Lúc", "At"), dm(c[0]) + ' ' + hm(c[0])], [I18N.t("Giá đóng nến", "Candle close"), nf(c[4], pDigits(m.price))]];
  let title = '';
  if (R) {
    const r = Math.floor((p - R.lo) / R.step), v = r >= 0 && r < R.rows ? R.heat[i * R.rows + r] : 0, p0 = R.lo + r * R.step, d = rowDigits(R.step);
    title = shade(v, G.max) < 0 ? I18N.t("Không có vùng đáng kể", "No notable zone")
      : p0 > c[4] ? I18N.t("Short có thể bị thanh lý", "Shorts at risk of liquidation") : I18N.t("Long có thể bị thanh lý", "Longs at risk of liquidation");
    rows.push([I18N.t("Vùng giá", "Price zone"), nf(p0, d) + ' – ' + nf(p0 + R.step, d)]);
    if (shade(v, G.max) >= 0) rows.push([I18N.t("Ước tính", "Estimate"), '≈ ' + usdT(v) + ' USDT'],
      [I18N.t("So với ô lớn nhất", "Against the largest cell"), Math.round(100 * v / G.max) + '%']);
  }
  tip.replaceChildren(...(title ? [el('b', title)] : []), ...rows.map(([a, b]) => { const d = document.createElement('div'); d.append(el('span', a), el('span', b, 'num')); return d; }));
  tip.hidden = false;
  const tw = tip.offsetWidth, th = tip.offsetHeight, right = cur.x + 16 + tw < G.x1;
  tip.style.left = Math.max(4, right ? cur.x + 16 : cur.x - 16 - tw) + 'px';
  tip.style.top = Math.max(4, Math.min(G.H - th - 4, cur.y - th - 12 > 4 ? cur.y - th - 12 : cur.y + 16)) + 'px';
}
function el(tagName, text, cls) { const e = document.createElement(tagName); e.textContent = text; if (cls) e.className = cls; return e; }

// ---------------------------------------------------------------- text around the chart
function status(m) {
  const s = $('.lq-status'), D = store.get(keyNow()), msg = $('.lq-msg');
  let t = '', big = '';
  if (!V.levs.size) big = I18N.t("Chọn ít nhất một mức đòn bẩy.", "Pick at least one leverage tier.");
  else if (!m) big = failed ? I18N.t("Chưa lấy được dữ liệu từ Binance và Bybit. Có thể mạng của bạn chặn hai sàn này; trang sẽ tự thử lại.", "Could not get data from Binance or Bybit. Your network may block both exchanges; the page will try again.")
    : I18N.t("Đang tải dữ liệu từ sàn…", "Loading data from the exchanges…");
  else if (!m.res) big = D.ready ? I18N.t("Chưa lấy được Open Interest nên chưa vẽ được vùng thanh lý; trang sẽ tự thử lại.", "Open interest did not load, so the zones cannot be drawn yet; the page will try again.")
    : I18N.t("Đang tải Open Interest…", "Loading open interest…");
  if (m && m.src.length) t = I18N.t("Open Interest: ", "Open interest: ") + m.src.map(x => NAMES[x]).join(' + ') + I18N.t(" · Nến: ", " · Candles: ") + NAMES[m.D.kx]
    + (m.D.at ? I18N.t(" · Cập nhật ", " · Updated ") + hm(m.D.at) : '') + (failed ? I18N.t(" · Mất kết nối, đang thử lại", " · Connection lost, trying again") : '');
  if (s.textContent !== t) s.textContent = t;
  if (msg.textContent !== big) msg.textContent = big;
  msg.hidden = !big;
  if (!m || !m.res) for (const e of root.querySelectorAll('[data-o]')) e.textContent = e.tagName === 'SMALL' ? '' : '—';
}
function tiles(m, max) {
  const set = (k, a) => { const e = $(`[data-o="${k}"]`); if (e && e.textContent !== a) e.textContent = a; };
  set('price', nf(m.price, pDigits(m.price)));
  if (!m.res) return;
  set('oi', '≈ ' + usdT(m.oiUsd) + ' USDT');
  const R = m.res, d = densest(R, m.price, G.r0, G.r1);
  for (const s of ['up', 'dn']) {
    const z = d[s], p = z && R.lo + (z.row + 0.5) * R.step;
    set(s, z ? nf(p, rowDigits(R.step)) : '—');
    const pc = z ? nf(100 * Math.abs(p / m.price - 1), 1) + '%' : '', w = I18N.t("cách giá", "from price");
    set(s + 'd', z ? (I18N.en ? pc + ' ' + w : w + ' ' + pc) : '');
  }
  set('lo', usdT(max * CUT / 100)); set('hi', '≥ ' + usdT(max * FULL / 100));
  cv.setAttribute('aria-label', V.coin + 'USDT, ' + I18N.t("heatmap thanh lý ước tính", "estimated liquidation heatmap"));
}

// ---------------------------------------------------------------- controls
function press() {
  for (const b of root.querySelectorAll('button[data-k]')) {
    const { k, v } = b.dataset;
    b.setAttribute('aria-pressed', String(k === 'lev' ? V.levs.has(+v) : V[k] === v));
  }
}
root.addEventListener('click', e => {
  const b = e.target.closest('button[data-k]');
  if (!b) return;
  const { k, v } = b.dataset;
  if (k === 'lev') { if (!V.levs.delete(+v)) V.levs.add(+v); V.levs = new Set(LEVS.filter(x => V.levs.has(x))); } else V[k] = v;
  press();
  cur = null;
  if (k === 'coin' || k === 'range') {
    failed = false; fails = 0;
    const u = new URL(location.href);
    u.searchParams.set('coin', V.coin); u.searchParams.set('range', V.range);
    history.replaceState(null, '', u);
    const D = store.get(keyNow());
    if (!D || !D.ready || Date.now() - D.at > 60000) load(); else { clearTimeout(timer); timer = setTimeout(tick, 60000); }
  }
  paint();
});
const at = e => { const r = cv.getBoundingClientRect(); cur = { x: e.clientX - r.left, y: e.clientY - r.top }; paint(); };
cv.addEventListener('pointermove', at);
cv.addEventListener('pointerdown', at);
cv.addEventListener('pointercancel', () => { cur = null; paint(); });   // the finger scrolls the page
cv.addEventListener('pointerleave', e => { if (e.pointerType === 'mouse') { cur = null; paint(); } });   // a finger lifted keeps the card
document.addEventListener('pointerdown', e => { if (cur && !box.contains(e.target)) { cur = null; paint(); } });
new ResizeObserver(() => { if (raf) { cancelAnimationFrame(raf); raf = 0; } cur = null; draw(); }).observe(box);
if (document.fonts && document.fonts.ready) document.fonts.ready.then(paint);
press();
load();
})();
