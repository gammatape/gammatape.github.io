// node tools/tests/liqmap.test.mjs : the pure half of site/liqmap.js
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
const mod = { exports: {} };
new Function('module', readFileSync(new URL('../../site/liqmap.js', import.meta.url), 'utf8'))(mod);
const { build, niceStep, mix, shade, densest, merge } = mod.exports;
let n = 0;
const t = (name, f) => { f(); n++; console.log('ok', name); };
const P = 60000, bar = (i, h, l, c) => [i * P, c, h, l, c];
const oi = v => ({ x: { t: v.map((_, i) => i * P), v } });
const run = (k, v, o = {}) => build({ per: P, k, oi: oi(v), levs: [10], mmr: 0, step: 1, ...o });
const cell = (R, i, p) => R.heat[i * R.rows + Math.floor((p - R.lo) / R.step)];
const sum = (R, i) => R.heat.slice(i * R.rows, (i + 1) * R.rows).reduce((a, b) => a + b, 0);

t('new OI opens a long level below and a short level above', () => {
  const R = run([bar(0, 100, 100, 100), bar(1, 100, 100, 100)], [10, 15, 15]);
  assert.equal(cell(R, 0, 90), 500); assert.equal(cell(R, 0, 110.5), 500); assert.equal(R.known, 2);
});
t('price through a level empties it from that candle on', () => {
  const R = run([bar(0, 100, 100, 100), bar(1, 100, 89, 95), bar(2, 95, 95, 95)], [10, 15, 15, 15]);
  assert.equal(cell(R, 0, 90), 500); assert.equal(cell(R, 1, 90), 0); assert.equal(cell(R, 2, 90), 0); assert.equal(cell(R, 2, 110.5), 500);
});
t('OI that leaves closes older positions in proportion', () => {
  const R = run([bar(0, 100, 100, 100), bar(1, 100, 100, 100)], [10, 20, 10]);
  assert.equal(sum(R, 0), 2000); assert.equal(Math.round(sum(R, 1)), 1000);
});
t('tiers split the new OI evenly; the sum does not depend on how many', () => {
  const k = [bar(0, 100, 100, 100), bar(1, 100, 100, 100)];
  assert.equal(Math.round(sum(run(k, [10, 15, 15], { levs: [10, 25, 50] }), 0)), Math.round(sum(run(k, [10, 15, 15]), 0)));
});
t('no OI for a candle: nothing opened, not counted as known', () => assert.equal(run([bar(0, 100, 99, 100), bar(1, 100, 99, 100)], []).known, 0));
t('no tier, or one candle: null', () => {
  assert.equal(run([bar(0, 1, 1, 1), bar(1, 1, 1, 1)], [1, 2, 3], { levs: [] }), null);
  assert.equal(run([bar(0, 1, 1, 1)], [1, 2]), null);
});
t('row height is a round number near the asked share', () => {
  assert.equal(niceStep(96000, 0.1), 100); assert.equal(niceStep(0.31, 0.1) > 0.0002, true); assert.equal(niceStep(200, 0.1), 0.2);
});
t('shade: hidden under 10 %, full from 85 %', () => {
  assert.equal(shade(9, 100), -1); assert.equal(shade(0, 0), -1); assert.equal(shade(85, 100), 1); assert.equal(shade(10, 100), 0);
  assert.deepEqual(mix(0), [68, 1, 84]); assert.deepEqual(mix(1), [253, 231, 37]);
});
t('densest band per side of price, only inside the rows asked for', () => {
  const R = { n: 1, rows: 10, lo: 0, step: 1, heat: Float32Array.from([9, 0, 3, 4, 0, 0, 0, 1, 5, 1]) };
  const d = densest(R, 5.5, 1, 9);
  assert.deepEqual([d.dn.row, d.dn.usd, d.up.row, d.up.usd], [2, 7, 8, 7]);
  assert.equal(densest({ ...R, heat: new Float32Array(10) }, 5.5, 0, 9).up, null);
});
t('merge: a newer row wins, sorted, last rows kept', () => assert.deepEqual(merge([[1, 1], [2, 2]], [[3, 3], [2, 9]], 2), [[2, 9], [3, 3]]));
t('two exchanges add up, one may lack candles; the maintenance margin moves levels closer', () => {
  const k = [bar(0, 100, 100, 100), bar(1, 100, 100, 100)];
  const R = build({ per: P, k, levs: [10], mmr: 0.02, step: 1, oi: { a: { t: [0, P, 2 * P], v: [10, 15, 15] }, b: { t: [P, 2 * P], v: [4, 6] } } });
  assert.equal(cell(R, 0, 92.5), 500); assert.equal(cell(R, 0, 90.5), 0);
  assert.equal(cell(R, 1, 92.5), 700); assert.equal(R.known, 2);
});
console.log(n + ' pass');
