// Share images (og:image) for the ten /hoc/ lessons, Vietnamese + English, and the one for every other English page.
//   node tools/og-images/build.mjs [slug ...]      writes site/img/og/<slug>.jpg, <slug>-en.jpg and site/img/og-en.jpg
// Needs headless Edge (EDGE = another browser path). Facebook keeps a picture by its address: when a published one
// changes, give it a new file name (here and in tools/build-pages/src/main.rs) and keep the old file.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const SITE = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', '..', 'site');
const img = f => pathToFileURL(path.join(SITE, 'img', f)).href;
const fill = (f, size, pos) => `background-image:url("${img(f)}");background-size:${size};background-position:${pos}`;

// strike by strike gamma drawn as a diagram: a real chart would carry price levels of one past day into every share
const gexDiagram = en => {
  const v = [14, 22, 30, 46, 300, 90, 64, 38, 20, -18, -34, -58, -84, -120, -290, -70, -40];
  const row = i => 22 + i * 23;
  const bars = v.map((x, i) => `<rect x="${x < 0 ? 620 + x : 620}" y="${row(i)}" width="${Math.abs(x)}" height="15" rx="2" fill="${x < 0 ? '#8b5cf6' : '#22c55e'}"/>`).join('');
  const line = (i, c, t) => `<path d="M60 ${row(i) + 7.5}H1140" stroke="${c}" stroke-width="2" stroke-dasharray="7 7" opacity=".75"/><text x="1140" y="${row(i) - 7}" fill="${c}" text-anchor="end">${t}</text>`;
  return `<svg width="1200" height="430" font-family="Segoe UI" font-size="28" font-weight="700"><path d="M620 10V420" stroke="#3a404b" stroke-width="2"/>
    ${line(4, '#22c55e', 'Call Wall')}${line(8.5, '#f5b301', 'Gamma Flip')}${line(14, '#a78bfa', 'Put Wall')}${bars}
    <text x="60" y="52" fill="#8d94a1" font-size="24" font-weight="600">${en ? 'GEX by strike (diagram)' : 'GEX theo strike (hình minh hoạ)'}</text></svg>`;
};

// slug: [title vi, title en, picture(en) -> {css} or {html}]
const pic = (vi, en, size, pos) => e => ({ css: fill(e ? en : vi, size, pos) });
const LESSONS = {
  'wyckoff': ['Wyckoff là gì?', 'What is Wyckoff?', pic('l_wyckoff2.webp', 'l_wyckoff2-en.webp', '1200px auto', '0 -80px')],
  'wyckoff-su-kien': ['Spring, SC, AR là gì?', 'What are Spring, SC and AR?', pic('l_wyckoff.webp', 'l_wyckoff-en.webp', '1200px auto', '0 -350px')],
  'volume-profile': ['Volume Profile là gì?', 'What is Volume Profile?', pic('l_vp.webp', 'l_vp-en.webp', 'cover', 'center')],
  'market-profile': ['Market Profile là gì?', 'What is Market Profile?', pic('l_tpo.svg', 'l_tpo.svg', '1200px auto', 'center 58%')],
  'footprint': ['Footprint là gì?', 'What is a footprint chart?', pic('l_footprint.webp', 'l_footprint.webp', 'cover', 'center')],
  'delta-cvd': ['Delta và CVD là gì?', 'What are Delta and CVD?', pic('l_cvd.webp', 'l_cvd-en.webp', '1200px auto', 'bottom')],
  'hap-thu-iceberg': ['Hấp thụ, Iceberg, Sweep là gì?', 'Absorption, icebergs and sweeps', pic('f_footprint.webp', 'f_footprint.webp', '1404px auto', '0 0')],
  'gex': ['Gamma Exposure (GEX) là gì?', 'What is Gamma Exposure (GEX)?', e => ({ html: gexDiagram(e) })],
  'cot': ['Báo cáo COT là gì?', 'What is the COT report?', pic('l_cot.svg', 'l_cot.svg', 'auto 410px', 'center')],
  'ket-hop': ['Kết hợp 4 phương pháp', 'Combining 4 methods', pic('f_surface.webp', 'f_surface.webp', 'cover', 'center 40%')],
};

const CSS = `*{box-sizing:border-box}body{margin:0;width:1200px;height:630px;background:#09090b;color:#fff;font-family:"Segoe UI",sans-serif;overflow:hidden;position:relative}
.t{padding:34px 54px 0;height:190px}.b{display:flex;align-items:center;gap:12px;font-size:26px;color:#b8bec8;font-weight:600}.b img{width:40px;height:40px;border-radius:8px}
h1{margin:14px 0 0;font-size:64px;line-height:1.1;font-weight:800;white-space:nowrap}
.i{position:absolute;left:0;right:0;top:200px;bottom:0;background:#0b0e11 no-repeat;border-top:1px solid #2a2e36;overflow:hidden}
.home .t{height:auto}.home h1{font-size:54px;white-space:normal;margin-top:18px}.home h1 em{font-style:normal;color:#f5b301}.home p{margin:12px 0 0;font-size:25px;color:#aab1bd}
.home .p{position:absolute;top:322px;bottom:-2px;width:538px;border:1px solid #2a2e36;border-radius:14px 14px 0 0;background:#0b0e11 no-repeat}`;
const brand = `<div class="b"><img src="${img('logo.png')}">Wyckdelta</div>`;
const doc = (cls, body) => `<!doctype html><meta charset="utf-8"><style>${CSS}</style><body class="${cls}">${body}`;
const lesson = (title, { css = '', html = '' }) => doc('', `<div class="t">${brand}<h1>${title}</h1></div><div class="i" style='${css}'>${html}</div>`);
const homeEn = () => doc('home', `<div class="t">${brand}<h1>Real order flow + <em>dealer price walls</em>,<br>on one chart</h1><p>Order book heatmap, footprint, icebergs and GEX levels, in your browser.</p></div>
  <div class="p" style='left:54px;${fill('hero_heatmap.webp', '1720px auto', '-850px -520px')}'></div><div class="p" style='right:54px;${fill('free_footprint.webp', '760px auto', '-100px -120px')}'></div>`);

const only = process.argv.slice(2);
const jobs = [];
for (const [slug, [vi, en, p]] of Object.entries(LESSONS)) {
  if (only.length && !only.includes(slug)) continue;
  jobs.push([`og/${slug}.jpg`, lesson(vi, p(false))], [`og/${slug}-en.jpg`, lesson(en, p(true))]);
}
if (!only.length || only.includes('home')) jobs.push(['og-en.jpg', homeEn()]);

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'og-images-'));
const edge = spawn(process.env.EDGE || 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${tmp}`, '--hide-scrollbars', '--allow-file-access-from-files', 'about:blank'], { stdio: ['ignore', 'ignore', 'pipe'] });
process.on('exit', () => edge.kill());     // also when a picture is missing and the script stops
const wsUrl = await new Promise((ok, no) => {
  let s = '';
  edge.stderr.on('data', d => { s += d; const m = s.match(/ws:\/\/[^\s]+/); if (m) ok(m[0]); });
  edge.on('exit', () => no(new Error('browser closed: ' + s)));
});
const port = new URL(wsUrl).port;
const tab = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find(t => t.type === 'page');
const ws = new WebSocket(tab.webSocketDebuggerUrl);
await new Promise(r => { ws.onopen = r; });
let id = 0;
const wait = new Map();
ws.onmessage = e => { const m = JSON.parse(e.data); if (m.id) { wait.get(m.id)(m.result); wait.delete(m.id); } };
const cmd = (method, params = {}) => new Promise(r => { wait.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
await cmd('Page.enable');
await cmd('Emulation.setDeviceMetricsOverride', { width: 1200, height: 630, deviceScaleFactor: 1, mobile: false });
fs.mkdirSync(path.join(SITE, 'img', 'og'), { recursive: true });
for (const [file, html] of jobs) {
  const f = path.join(tmp, 'card.html');
  fs.writeFileSync(f, html);
  await cmd('Page.navigate', { url: pathToFileURL(f).href });
  // every picture loaded, and the title on one line inside the margins
  const r = await cmd('Runtime.evaluate', { awaitPromise: true, returnByValue: true, expression: `(async()=>{await new Promise(r=>document.readyState==='complete'?r():addEventListener('load',r));
    const u=[...document.querySelectorAll('[style*="url("]')].map(e=>e.style.backgroundImage.slice(5,-2));
    for(const s of u){const i=new Image();i.src=s;await i.decode();}
    const h=document.querySelector('h1');let z=parseFloat(getComputedStyle(h).fontSize);while(h.scrollWidth>h.clientWidth&&z>40)h.style.fontSize=(z-=2)+'px';
    return z})()` });
  if (r.exceptionDetails) throw new Error(`${file}: ${JSON.stringify(r.exceptionDetails)}`);
  const s = await cmd('Page.captureScreenshot', { format: 'jpeg', quality: 88 });
  const b = Buffer.from(s.data, 'base64');
  fs.writeFileSync(path.join(SITE, 'img', file), b);
  console.log(file, `${Math.round(b.length / 1024)} KB`, `title ${r.result.value}px`);
}
ws.close();
edge.kill();
await new Promise(r => edge.on('exit', r));
try { fs.rmSync(tmp, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }); } catch { /* the browser still holds a file */ }
process.exit(0);
