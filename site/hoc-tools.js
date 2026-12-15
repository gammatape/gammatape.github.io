/* Interactive client-side calculators embedded inside /hoc/ lessons (wyckdelta.com).
   100% browser-only: zero network requests, zero storage, zero private logic.
   Supports VI / EN via window.WD_I18N. */

(() => {
  'use strict';

  const I18N = window.WD_I18N || { en: false, locale: 'vi-VN', t: (vi) => vi };
  const LOC = I18N.locale || (I18N.en ? 'en-US' : 'vi-VN');

  const fmt = (n, dec = 2) => {
    if (!Number.isFinite(n)) return '—';
    return new Intl.NumberFormat(LOC, {
      minimumFractionDigits: dec,
      maximumFractionDigits: dec,
    }).format(n);
  };

  const fmtSign = (n, dec = 2) => {
    if (!Number.isFinite(n)) return '—';
    const sign = n > 0 ? '+' : n < 0 ? '\u2212' : '';
    return sign + fmt(Math.abs(n), dec);
  };

  const numVal = (el) => {
    if (!el) return NaN;
    const raw = String(el.value || '').trim().replace(',', '.');
    if (!raw) return NaN;
    const v = Number(raw);
    return Number.isFinite(v) ? v : NaN;
  };

  const setText = (root, sel, val) => {
    const el = root.querySelector(sel);
    if (el) el.textContent = val;
  };

  /* ---- 1. Wyckoff Point & Figure (PnF) target calculator ---- */
  function initPnf(root) {
    const dirEl = root.querySelector('[data-f="dir"]');
    const colsEl = root.querySelector('[data-f="cols"]');
    const boxEl = root.querySelector('[data-f="box"]');
    const revEl = root.querySelector('[data-f="rev"]');
    const baseEl = root.querySelector('[data-f="base"]');
    const noteEl = root.querySelector('[data-o="note"]');

    const update = () => {
      const dir = dirEl && dirEl.value === 'down' ? -1 : 1;
      const cols = numVal(colsEl);
      const box = numVal(boxEl);
      const rev = numVal(revEl);
      const base = numVal(baseEl);

      if (!(cols > 0 && cols <= 10000 && box > 0 && box <= 1e6 && rev >= 1 && rev <= 100 && base > 0 && base <= 1e9)) {
        setText(root, '[data-o="move"]', '—');
        setText(root, '[data-o="target"]', '—');
        setText(root, '[data-o="formula"]', '—');
        if (noteEl) {
          noteEl.textContent = I18N.t("Nhập các số dương hợp lệ để tính biên độ và mốc mục tiêu.", "Enter valid positive numbers to compute the count and target level.");
          noteEl.className = 'htool-msg warn';
        }
        return;
      }

      const move = cols * box * rev;
      const target = base + dir * move;
      const dec = box < 0.1 ? 4 : 2;
      const moveEl = root.querySelector('[data-o="move"]');
      if (moveEl) {
        moveEl.textContent = fmtSign(dir * move, dec) + ' ' + I18N.t("điểm", "pts");
        moveEl.className = 'htool-val num ' + (dir > 0 ? 'up' : 'down');
      }
      setText(root, '[data-o="target"]', fmt(target, dec));
      setText(root, '[data-o="formula"]', fmt(cols, 0) + ' × ' + fmt(box, dec) + ' × ' + fmt(rev, 0) + ' = ' + fmt(move, dec));
      if (noteEl) {
        noteEl.textContent = dir > 0
          ? I18N.t("Đếm tích luỹ (hướng lên): cộng biên độ vào đáy xuất phát (hoặc điểm LPS) để lấy vùng mục tiêu tham khảo.", "Accumulation count (upward): add the projected move to the reference low (or LPS) for an estimated target zone.")
          : I18N.t("Đếm phân phối (hướng xuống): trừ biên độ từ đỉnh xuất phát (hoặc điểm LPSY) để lấy vùng mục tiêu tham khảo.", "Distribution count (downward): subtract the projected move from the reference high (or LPSY) for an estimated target zone.");
        noteEl.className = 'htool-msg';
      }
    };

    root.addEventListener('input', update);
    root.addEventListener('change', update);
    update();
  }

  /* ---- 2. Position Size & R:R calculator ---- */
  const PRESETS = {
    BTC: { tick: 1, tickVal: 1, isContract: false, unit: 'BTC', integer: false, dec: 2, entry: 95000, sl: 94500, tp: 96500 },
    ETH: { tick: 0.1, tickVal: 0.1, isContract: false, unit: 'ETH', integer: false, dec: 2, entry: 3200, sl: 3160, tp: 3320 },
    MGC: { tick: 0.1, tickVal: 1, isContract: true, unit: '', integer: true, dec: 1, entry: 2650, sl: 2642, tp: 2670 },
    GC:  { tick: 0.1, tickVal: 10, isContract: true, unit: '', integer: true, dec: 1, entry: 2650, sl: 2645, tp: 2665 },
    MES: { tick: 0.25, tickVal: 1.25, isContract: true, unit: '', integer: true, dec: 2, entry: 6050, sl: 6040, tp: 6075 },
    ES:  { tick: 0.25, tickVal: 12.5, isContract: true, unit: '', integer: true, dec: 2, entry: 6050, sl: 6045, tp: 6065 },
    MNQ: { tick: 0.25, tickVal: 0.5, isContract: true, unit: '', integer: true, dec: 2, entry: 21500, sl: 21470, tp: 21580 },
    NQ:  { tick: 0.25, tickVal: 5, isContract: true, unit: '', integer: true, dec: 2, entry: 21500, sl: 21485, tp: 21540 },
  };

  function initPosSize(root) {
    const symEl = root.querySelector('[data-f="sym"]');
    const eqEl = root.querySelector('[data-f="equity"]');
    const riskEl = root.querySelector('[data-f="risk"]');
    const entryEl = root.querySelector('[data-f="entry"]');
    const slEl = root.querySelector('[data-f="sl"]');
    const tpEl = root.querySelector('[data-f="tp"]');
    const noteEl = root.querySelector('[data-o="note"]');

    const applyPreset = () => {
      const p = PRESETS[symEl && symEl.value] || PRESETS.BTC;
      if (entryEl) entryEl.value = String(p.entry);
      if (slEl) slEl.value = String(p.sl);
      if (tpEl) tpEl.value = String(p.tp);
    };

    const update = () => {
      const p = PRESETS[symEl && symEl.value] || PRESETS.BTC;
      const equity = numVal(eqEl);
      const riskPct = numVal(riskEl);
      const entry = numVal(entryEl);
      const sl = numVal(slEl);
      const tp = numVal(tpEl);

      const clear = (msg, isWarn) => {
        for (const k of ['riskUsd', 'slDist', 'qty', 'rr', 'be', 'pnl']) setText(root, '[data-o="' + k + '"]', '—');
        if (noteEl) {
          noteEl.textContent = msg;
          noteEl.className = 'htool-msg' + (isWarn ? ' warn' : '');
        }
      };

      if (!(equity > 0 && equity <= 1e9 && riskPct > 0 && riskPct <= 100 && entry > 0 && sl > 0)) {
        clear(I18N.t("Nhập vốn, % rủi ro, giá vào và dừng lỗ hợp lệ.", "Enter valid equity, risk %, entry, and stop-loss."), true);
        return;
      }

      const slPts = Math.abs(entry - sl);
      if (!(slPts > 0)) {
        clear(I18N.t("Mức dừng lỗ phải khác giá vào.", "Stop-loss must differ from entry price."), true);
        return;
      }

      const isLong = entry > sl;
      const maxRiskUsd = equity * (riskPct / 100);
      const slTicks = slPts / p.tick;
      const riskPerUnit = slTicks * p.tickVal;
      const rawQty = maxRiskUsd / riskPerUnit;
      const qty = p.integer ? Math.floor(rawQty) : rawQty;
      const actualRisk = qty * riskPerUnit;

      setText(root, '[data-o="riskUsd"]', '$' + fmt(maxRiskUsd, 2));
      setText(
        root,
        '[data-o="slDist"]',
        p.integer
          ? fmt(slPts, p.dec) + ' (' + fmt(slTicks, 0) + ' tick)'
          : fmt(slPts, p.dec) + ' (' + fmt((slPts / entry) * 100, 2) + '%)'
      );

      const unitLabel = p.isContract ? I18N.t("hợp đồng", "contracts") : p.unit;
      const qtyEl = root.querySelector('[data-o="qty"]');
      if (qtyEl) {
        qtyEl.textContent = (p.integer ? fmt(qty, 0) : fmt(qty, 4)) + ' ' + unitLabel;
        qtyEl.className = 'htool-val num ' + (qty > 0 ? 'up' : 'down');
      }

      let rrText = '—';
      let beText = '—';
      let pnlText = '—';
      let warnMsg = '';

      if (Number.isFinite(tp) && tp > 0) {
        const tpDirOk = isLong ? tp > entry : tp < entry;
        if (tpDirOk) {
          const tpPts = Math.abs(tp - entry);
          const rr = tpPts / slPts;
          const be = (1 / (1 + rr)) * 100;
          const rewardUsd = qty * (tpPts / p.tick) * p.tickVal;
          rrText = '1 : ' + fmt(rr, 2);
          beText = fmt(be, 1) + '%';
          pnlText = qty > 0
            ? '+$' + fmt(rewardUsd, 2) + ' / \u2212$' + fmt(actualRisk, 2)
            : '$0.00';
        } else {
          warnMsg = isLong
            ? I18N.t("Lệnh mua (Entry > SL): mức mục tiêu cần cao hơn giá vào.", "Long setup (Entry > SL): target should be above entry.")
            : I18N.t("Lệnh bán (Entry < SL): mức mục tiêu cần thấp hơn giá vào.", "Short setup (Entry < SL): target should be below entry.");
        }
      }

      setText(root, '[data-o="rr"]', rrText);
      setText(root, '[data-o="be"]', beText);
      setText(root, '[data-o="pnl"]', pnlText);

      if (noteEl) {
        const unitOne = p.isContract ? I18N.t("hợp đồng", "contract") : p.unit;
        if (p.integer && qty === 0) {
          noteEl.textContent = I18N.t("1 hợp đồng đã vượt mức rủi ro tối đa", "1 contract already exceeds max risk")
            + ' ($' + fmt(riskPerUnit, 2) + ' > $' + fmt(maxRiskUsd, 2) + '). '
            + I18N.t("Cần thu hẹp dừng lỗ hoặc chuyển sang hợp đồng Micro.", "Tighten the stop or switch to a Micro contract.");
          noteEl.className = 'htool-msg warn';
        } else if (warnMsg) {
          noteEl.textContent = warnMsg;
          noteEl.className = 'htool-msg warn';
        } else {
          const sideLbl = isLong ? I18N.t("Chiều mua (Long)", "Long setup") : I18N.t("Chiều bán (Short)", "Short setup");
          noteEl.textContent = sideLbl + ' · ' + I18N.t("Rủi ro mỗi 1", "Risk per 1") + ' ' + unitOne
            + ': $' + fmt(riskPerUnit, 2) + '. '
            + I18N.t("Số liệu chưa tính phí sàn và trượt giá.", "Excludes exchange fees and slippage.");
          noteEl.className = 'htool-msg';
        }
      }
    };

    if (symEl) {
      symEl.addEventListener('change', () => {
        applyPreset();
        update();
      });
    }
    root.addEventListener('input', update);
    root.addEventListener('change', update);
    update();
  }

  for (const el of document.querySelectorAll('[data-hoc-tool]')) {
    const kind = el.getAttribute('data-hoc-tool');
    if (kind === 'pnf') initPnf(el);
    else if (kind === 'possize') initPosSize(el);
  }
})();
