"""Bài COT: mỗi báo cáo CFTC một trang tĩnh /vi-the/cot/<ngày>/ (và /en/...), sinh từ site/data/market.json.

Chạy trên GitHub Actions sau fetch_market.py, ngay trước khi đăng: trang sinh ra không nằm trong git. Khung trang (đầu, menu,
cột phải, chân) lấy từ trang /vi-the/cot/ đã build. Chỉ nêu số liệu và bối cảnh: không hướng, không mức giá, không điểm vào.

Xem thử trên máy: chép site/ ra chỗ khác rồi  py -B scripts/cot_weekly.py --site <thư mục đó>
"""
import argparse
import html
import json
import re
import sys
from datetime import date, timedelta
from pathlib import Path

BASE = "https://wyckdelta.com"
HUB = "/vi-the/cot/"
MARK = "<!-- cot-weekly -->"
NAMES = {"GC": ("Vàng", "Gold"), "ES": ("S&P 500 (ES)", "S&P 500 (ES)"), "NQ": ("Nasdaq 100 (NQ)", "Nasdaq 100 (NQ)")}


class Lang:
    def __init__(self, en):
        self.en, self.pre, self.code = en, "/en" if en else "", "en" if en else "vi"

    def t(self, vi, en):
        return en if self.en else vi

    def num(self, v, digits=0):
        s = f"{abs(v):,.{digits}f}"
        if not self.en:
            s = s.translate(str.maketrans(",.", ".,"))
        return ("−" if v < 0 else "") + s

    def chg(self, v, digits=0):
        return ("+" if v > 0 else "") + self.num(v, digits)

    def day(self, d):
        y, m, dd = d.split("-")
        months = "January February March April May June July August September October November December".split()
        return f"{int(dd)} {months[int(m) - 1]} {y}" if self.en else f"{int(dd)}/{int(m)}/{y}"


def within(year, weeks):
    """Vị thế ròng của các báo cáo trong N tuần tới báo cáo cuối (đếm theo ngày: từ 16/12/2026 mỗi tuần có hai báo cáo)."""
    start = (date.fromisoformat(year[-1][0]) - timedelta(weeks=weeks)).isoformat()
    return [x for x in year if x[0] > start]


def index(pairs):
    w = [v for _, v in pairs]
    lo, hi = min(w), max(w)
    return round(100 * (w[-1] - lo) / (hi - lo)) if hi > lo else 50


def stats(rows, i):
    """Số của báo cáo thứ i (hàng [ngày, long, short, OI], cũ -> mới), chỉ dùng dữ liệu tới báo cáo đó."""
    d, lo, sh, oi = rows[i]
    _, lo0, sh0, oi0 = rows[i - 1]
    nets = [r[1] - r[2] for r in rows[:i + 1]]
    year = list(zip((r[0] for r in rows[:i + 1]), nets))
    year = within(year, 52)
    return {"d": d, "prev": rows[i - 1][0], "long": lo, "short": sh, "oi": oi, "net": nets[-1], "dnet": nets[-1] - nets[-2],
            "dlong": lo - lo0, "dshort": sh - sh0, "doi": oi - oi0, "i26": index(within(year, 26)), "i52": index(year), "year": year,
            "hi": max(year, key=lambda x: x[1]), "lo": min(year, key=lambda x: x[1]), "pct": 100 * nets[-1] / oi}


def side(L, net):
    return L.t("mua ròng", "net long") if net > 0 else L.t("bán ròng", "net short")


def why(L, s):
    """Vị thế ròng đổi vì bên nào: chỉ mô tả phép trừ, không suy ra ý định."""
    if s["dlong"] == 0 and s["dshort"] == 0:
        return L.t("Cả hai bên gần như không đổi.", "Both sides were almost unchanged.")
    big_long = abs(s["dlong"]) >= abs(s["dshort"])
    vi = lambda name, v: f"hợp đồng {name} " + (f"{'tăng' if v > 0 else 'giảm'} {L.num(abs(v))}" if v else "không đổi")
    en = lambda name, v: f"{name} contracts " + (f"{'rose' if v > 0 else 'fell'} by {L.num(abs(v))}" if v else "were unchanged")
    a, b = ("mua", "long", s["dlong"]), ("bán", "short", s["dshort"])
    if not big_long:
        a, b = b, a
    return L.t(f"Thay đổi lớn hơn nằm ở bên {a[0]}: {vi(a[0], a[2])}, {vi(b[0], b[2])}.",
               f"The larger change is on the {a[1]} side: {en(a[1], a[2])}, {en(b[1], b[2])}.")


def zone(L, i):
    if i <= 20:
        return L.t("vùng thấp của 26 tuần gần nhất", "the low end of the last 26 weeks")
    if i >= 80:
        return L.t("vùng cao của 26 tuần gần nhất", "the high end of the last 26 weeks")
    return L.t("khoảng giữa của 26 tuần gần nhất", "the middle of the last 26 weeks")


def chart(L, s):
    """Vị thế ròng của vàng trong 52 tuần, cột cuối tô màu."""
    W, H, l, r, t, b = 900, 340, 78, 14, 18, 36
    ys = [v for _, v in s["year"]]
    top, bot = max(0, max(ys)), min(0, min(ys))
    y = lambda v: t + (top - v) * (H - t - b) / ((top - bot) or 1)
    step = (W - l - r) / len(ys)
    o = [f'<svg viewBox="0 0 {W} {H}" role="img" aria-label="{L.t("Vị thế ròng của quỹ lớn trên vàng qua", "Net position of large funds in gold over")} {len(ys)} {L.t("báo cáo", "reports")}" '
         'font-family="inherit" font-size="13">']
    unit = next(u for u in (10000, 20000, 50000, 100000, 200000, 500000) if (top - bot) / u <= 6)
    v = -(-bot // unit) * unit
    while v <= top:
        o.append(f'<path d="M{l} {y(v):.1f}H{W - r}" stroke="var(--line)"/><text x="{l - 8}" y="{y(v) + 4:.1f}" text-anchor="end" fill="var(--muted)">{L.num(v / 1000)}K</text>')
        v += unit
    last = ""
    for i, (d, v) in enumerate(s["year"]):
        x, y0, y1 = l + i * step, y(max(v, 0)), y(min(v, 0))
        o.append(f'<rect x="{x + 1.5:.1f}" y="{y0:.1f}" width="{step - 3:.1f}" height="{max(1, y1 - y0):.1f}" rx="1.5" fill="{"var(--gold)" if i == len(ys) - 1 else "var(--muted)"}"'
                 f'{"" if i == len(ys) - 1 else " opacity=\".45\""}><title>{L.day(d)}: {L.num(v)}</title></rect>')
        if d[:7] != last and int(d[5:7]) % 2 == 1 and x < W - r - 48:
            o.append(f'<text x="{x:.1f}" y="{H - 10}" fill="var(--muted)">{int(d[5:7])}/{d[:4]}</text>')
        last = d[:7]
    return "".join(o) + "</svg>"


def tonnes_at(log, d):
    """Số tấn GLD ở ngày làm việc gần nhất tới ngày d; None khi sổ chưa có tới đó."""
    old = [x for x in log if x[0] <= d]
    return old[-1][1] if old else None


def article(L, S, log, dates):
    g, d = S["GC"], S["GC"]["d"]
    t, day = L.t, L.day
    link = lambda x: f"{L.pre}{HUB}{x}/"
    a, z = tonnes_at(log, g["prev"]), tonnes_at(log, d)
    gld = ""
    if a and z:
        dt = round(z - a, 2)
        if dt == 0 or g["dnet"] == 0:
            rel = t("Quỹ gần như không đổi, nên không có gì để đối chiếu.", "The fund barely changed, so there is nothing to compare.")
        elif (dt > 0) == (g["dnet"] > 0):
            rel = t("Kỳ này hai số đi cùng chiều.", "The two moved the same way this time.")
        else:
            rel = t("Kỳ này hai số đi ngược chiều.", "The two moved opposite ways this time.")
        gld = f"""<h2>{t("Đối chiếu với quỹ vàng GLD", "Next to the GLD gold fund")}</h2>
<p>{t(f"Tới {day(d)}, quỹ GLD giữ <b>{L.num(z, 2)} tấn</b> vàng, {L.chg(dt, 2)} tấn so với ngày chốt của báo cáo trước.", f"By {day(d)} the GLD fund held <b>{L.num(z, 2)} tonnes</b> of gold, {L.chg(dt, 2)} tonnes from the cut-off day of the previous report.")} {rel}</p>
<p>{t("Hai nhóm người khác nhau: COT đếm hợp đồng futures, có đòn bẩy; GLD phản ánh vàng thật mà quỹ nắm khi nhà đầu tư mua hay rút chứng chỉ. Một kỳ cùng chiều hay ngược chiều chưa nói lên điều gì về giá.", "These are different people: COT counts leveraged futures contracts; GLD reflects the physical gold the fund holds as investors buy or redeem shares. One report moving the same or the opposite way says nothing about price yet.")} <a href="{L.pre}/vi-the/quy-vang-gld/">{t("Xem số tấn GLD theo ngày", "See GLD tonnes by day")} →</a></p>
"""
    rows = "".join(
        f"<tr><th scope=\"row\">{html.escape(NAMES[k][L.en])}</th><td>{L.num(s['net'])}</td><td>{L.chg(s['dnet'])}</td><td>{L.num(s['long'])}</td><td>{L.num(s['short'])}</td><td>{L.num(s['oi'])}</td><td>{s['i26']}</td></tr>"
        for k, s in S.items())
    idx = "".join(
        f"<li><b>{html.escape(NAMES[k][L.en])}</b>: " + t(f"{side(L, s['net'])} {L.num(abs(s['net']))} hợp đồng, {L.chg(s['dnet'])} so với báo cáo trước. {why(L, s)}",
                                                         f"{side(L, s['net'])} {L.num(abs(s['net']))} contracts, {L.chg(s['dnet'])} from the previous report. {why(L, s)}") + "</li>"
        for k, s in S.items() if k != "GC")
    faq = [
        (t(f"Báo cáo COT này chốt số ngày nào?", "Which day does this COT report cover?"),
         t(f"Số chốt ngày {day(d)}. CFTC công bố sau đó vài ngày, nên khi bạn đọc được thì vị thế thật có thể đã đổi.",
           f"Positions as of {day(d)}. The CFTC releases the report a few days later, so by the time you read it the real positions may have changed.")),
        (t("Quỹ lớn đang mua ròng hay bán ròng vàng?", "Are large funds net long or net short gold?"),
         t(f"Theo báo cáo này, nhóm Non-commercial đang {side(L, g['net'])} {L.num(abs(g['net']))} hợp đồng vàng COMEX, {L.chg(g['dnet'])} so với báo cáo trước.",
           f"In this report the Non-commercial group is {side(L, g['net'])} {L.num(abs(g['net']))} COMEX gold contracts, {L.chg(g['dnet'])} from the previous report.")),
        (t("Có dùng COT để vào lệnh được không?", "Can COT be used to enter trades?"),
         t("Trang này không dùng COT như tín hiệu. Số ra trễ vài ngày và mỗi tuần chỉ ra hai kỳ, nên hợp để biết bối cảnh: phe nào đang đông, đang thêm hay bớt.",
           "This site does not use COT as a signal. The figures come days late and only twice a week, so they suit context: which side is crowded, and whether it is adding or cutting.")),
    ]
    qa = "".join(f"<h3>{html.escape(q)}</h3><p>{html.escape(x)}</p>" for q, x in faq)
    i = dates.index(d)
    near = [(dates[j], lab) for j, lab in ((i - 1, t("Báo cáo trước", "Previous report")), (i + 1, t("Báo cáo sau", "Next report"))) if 0 <= j < len(dates)]
    arrow = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 6l6 6-6 6"/></svg>'
    rel = "".join(f'<a class="rel" href="{link(x)}"><b>{lab}</b><span>{t("Số chốt ngày", "As of")} {day(x)}</span>{arrow}</a>' for x, lab in near)
    rel += f'<a class="rel" href="{L.pre}{HUB}"><b>{t("COT hiện tại", "Current COT")}</b><span>{t("Cả 6 mã, 52 tuần", "All 6 markets, 52 weeks")}</span>{arrow}</a>'
    rel += f'<a class="rel" href="{L.pre}/hoc/cot/"><b>{t("Bài học: báo cáo COT", "Lesson: the COT report")}</b><span>{t("Cách đọc và giới hạn", "How to read it, and its limits")}</span>{arrow}</a>'
    title = t(f"Báo cáo COT vàng, ES, NQ: số chốt ngày {day(d)}", f"COT report for gold, ES and NQ as of {day(d)}")
    desc = t(f"Quỹ lớn {side(L, g['net'])} {L.num(abs(g['net']))} hợp đồng vàng ({L.chg(g['dnet'])}). Long, short, OI, vị trí trong 52 tuần, kèm ES, NQ và quỹ GLD.",
             f"Large funds are {side(L, g['net'])} {L.num(abs(g['net']))} gold contracts ({L.chg(g['dnet'])}). Longs, shorts, open interest, place in 52 weeks, plus ES, NQ and the GLD fund.")
    body = f"""<section class="article cotw">
<p>{t(f"Tới ngày {day(d)}, nhóm Non-commercial (các quỹ lớn) đang <b>{side(L, g['net'])} {L.num(abs(g['net']))} hợp đồng</b> vàng COMEX, {L.chg(g['dnet'])} so với báo cáo {day(g['prev'])}.", f"As of {day(d)}, the Non-commercial group (large funds) is <b>{side(L, g['net'])} {L.num(abs(g['net']))} COMEX gold contracts</b>, {L.chg(g['dnet'])} from the {day(g['prev'])} report.")} {why(L, g)}</p>
<figure class="lfig">{chart(L, g)}<figcaption>{t("Vị thế ròng của nhóm Non-commercial trên vàng COMEX trong 52 tuần, cột vàng là báo cáo này. K = nghìn hợp đồng. Nguồn: CFTC, báo cáo Legacy.", "Net position of the Non-commercial group in COMEX gold over 52 weeks; the gold bar is this report. K = thousand contracts. Source: CFTC, Legacy report.")}</figcaption></figure>
<h2>{t("Vàng: đang ở đâu trong 52 tuần", "Gold: where it sits in 52 weeks")}</h2>
<ul>
<li>{t(f"Long {L.num(g['long'])} ({L.chg(g['dlong'])}), short {L.num(g['short'])} ({L.chg(g['dshort'])}).", f"Longs {L.num(g['long'])} ({L.chg(g['dlong'])}), shorts {L.num(g['short'])} ({L.chg(g['dshort'])}).")}</li>
<li>{t(f"Tổng hợp đồng mở (OI) {L.num(g['oi'])} ({L.chg(g['doi'])}); vị thế ròng bằng {L.num(g['pct'], 1)}% OI.", f"Open interest (OI) {L.num(g['oi'])} ({L.chg(g['doi'])}); the net position equals {L.num(g['pct'], 1)}% of OI.")}</li>
<li>{t(f"Cao nhất 52 tuần: {L.num(g['hi'][1])} ({day(g['hi'][0])}); thấp nhất: {L.num(g['lo'][1])} ({day(g['lo'][0])}).", f"52-week high: {L.num(g['hi'][1])} ({day(g['hi'][0])}); low: {L.num(g['lo'][1])} ({day(g['lo'][0])}).")}</li>
<li>{t(f"COT Index 26: {g['i26']}/100, tức là ở {zone(L, g['i26'])}. Tính trên 52 tuần thì là {g['i52']}/100.", f"COT Index 26: {g['i26']}/100, which is {zone(L, g['i26'])}. Over 52 weeks it is {g['i52']}/100.")}</li>
</ul>
{gld}<h2>{t("Chỉ số Mỹ: ES và NQ", "US indices: ES and NQ")}</h2>
<ul>{idx}</ul>
<div class="scroll-x"><table class="ab-tb num"><thead><tr><th>{t("Mã", "Market")}</th><th>{t("Ròng", "Net")}</th><th>{t("Thay đổi", "Change")}</th><th>Long</th><th>Short</th><th>OI</th><th>{t("Index 26", "Index 26")}</th></tr></thead><tbody>{rows}</tbody></table></div>
<p>{t("Trên hợp đồng chỉ số, nhóm này bán ròng chưa chắc là đang cược giá xuống: một phần là phòng hộ hoặc đi cặp với cổ phiếu.", "In index futures, a net short in this group is not necessarily a bet on lower prices: part of it hedges or pairs with stock holdings.")}</p>
<h2>{t("Câu hỏi thường gặp", "Frequently asked questions")}</h2>
{qa}
<p class="note">{t("Số liệu: CFTC (Commitments of Traders, Legacy, chỉ futures, nhóm Non-commercial) và quỹ SPDR Gold Shares. Bài sinh tự động từ số liệu, chỉ để nắm bối cảnh, không phải lời khuyên đầu tư.", "Data: CFTC (Commitments of Traders, Legacy, futures only, Non-commercial group) and SPDR Gold Shares. Generated from the data, for context only, not investment advice.")}</p>
</section><section class="related"><h2>{t("Xem thêm", "See also")}</h2><div class="rel-grid">{rel}</div></section>"""
    return title, desc, body, faq


ORG = {"@type": "Organization", "@id": f"{BASE}/#org", "name": "Wyckdelta", "url": f"{BASE}/"}


def page(L, shell, S, log, dates, published=None):
    d = S["GC"]["d"]
    title, desc, body, faq = article(L, S, log, dates)
    url, hub = f"{BASE}{L.pre}{HUB}{d}/", f"{BASE}{L.pre}{HUB}"
    e = lambda s: html.escape(s, quote=True)
    full = f"{title} · Wyckdelta"
    s = shell
    def sub(pat, rep, flags=0):
        nonlocal s
        s, n = re.subn(pat, lambda _: rep, s, count=1, flags=flags)
        if n != 1:
            raise SystemExit(f"cot_weekly: không thấy {pat!r} trong trang {L.pre}{HUB}")
    def meta(name, text):       # bs4 đảo thứ tự thuộc tính ở bản /en/
        sub(rf'<meta [^>]*"{name}"[^>]*>', f'<meta {"property" if ":" in name else "name"}="{name}" content="{e(text)}">')
    s = re.sub(rf'(<link [^>]*href="{BASE}(?:/en)?{HUB})(")', rf"\g<1>{d}/\2", s)
    sub(r"<title>.*?</title>", f"<title>{e(full)}</title>", re.S)
    meta("description", desc); meta("og:title", full); meta("og:description", desc); meta("og:url", url); meta("og:type", "article")
    crumb = [(L.t("Trang chủ", "Home"), f"{BASE}{L.pre}/"), (L.t("Vị thế quỹ lớn (COT)", "Large fund positions (COT)"), hub), (L.day(d), url)]
    ld = {"@context": "https://schema.org", "@graph": [
        {"@type": "BreadcrumbList", "itemListElement": [{"@type": "ListItem", "position": i + 1, "name": n, "item": u} for i, (n, u) in enumerate(crumb)]},
        {"@type": "Article", "headline": title, "description": desc, "url": url, "mainEntityOfPage": url, "inLanguage": L.code, "temporalCoverage": d,
         "image": f"{BASE}/img/og{'-en' if L.pre else ''}.jpg", "author": ORG, "publisher": ORG,
         **({"datePublished": published, "dateModified": published} if published else {})},
        {"@type": "FAQPage", "inLanguage": L.code, "mainEntity": [{"@type": "Question", "name": q, "acceptedAnswer": {"@type": "Answer", "text": x}} for q, x in faq]}]}
    sub(r'<script type="application/ld\+json">.*?</script>',
        '<script type="application/ld+json">' + json.dumps(ld, ensure_ascii=False, separators=(",", ":")).replace("</", "<\\/") + "</script>", re.S)
    # số của một báo cáo không đổi sau khi đăng, nên trang chỉ ghi một ngày
    posted = f'<p class="lmeta"><span>{L.t("Đăng ngày", "Published")} <time datetime="{published}">{L.day(published[:10])}</time></span></p>' if published else ""
    sep = '<span class="sep" aria-hidden="true">›</span>'
    crumbs = "".join(f'<a href="{u[len(BASE):]}">{e(n)}</a>{sep}' for n, u in crumb[:-1]) + f'<span aria-current="page">{crumb[-1][0]}</span>'
    sub(r'(?<=<main )(.*?)<div class="main-col">.*?(?=<aside )',
        re.search(r"<main (.*?)>", s).group(1) + f""">
  <nav class="crumbs" aria-label="{L.t("Đường dẫn", "Breadcrumb")}">{crumbs}</nav>
  <div class="page-head"><div><h1>{e(title)}</h1>{posted}</div></div>
<div class="layout"><div class="main-col">{body}</div>""", re.S)
    return s


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--site", type=Path, default=Path(__file__).resolve().parent.parent / "site")
    site = ap.parse_args().site
    market = json.loads((site / "data" / "market.json").read_text(encoding="utf-8"))
    cot = market.get("cot") or {}
    rows, first = cot.get("weeks") or {}, cot.get("weeks_from")
    if not first or any(k not in rows for k in NAMES):
        print("cot_weekly: market.json chưa có số theo tuần, bỏ qua")
        return 0
    log = (market.get("gld") or {}).get("log") or []
    at = {k: {r[0]: i for i, r in enumerate(rows[k])} for k in NAMES}
    dates = [r[0] for r in rows["GC"] if r[0] >= first and all(at[k].get(r[0], 0) > 0 for k in NAMES)]
    urls = []
    for L in (Lang(False), Lang(True)):
        hub = site / (L.pre + HUB).strip("/") / "index.html"
        shell = hub.read_text(encoding="utf-8")
        if shell.count(MARK) != 1:
            raise SystemExit(f"cot_weekly: {hub} thiếu dấu {MARK}")
        for d in dates:
            f = hub.parent / d / "index.html"
            f.parent.mkdir(exist_ok=True)
            f.write_text(page(L, shell, {k: stats(rows[k], at[k][d]) for k in NAMES}, log, dates, (cot.get("published") or {}).get(d)), encoding="utf-8", newline="\n")
            urls.append(f"{BASE}{L.pre}{HUB}{d}/")
        items = "".join(f'<li><a href="{L.pre}{HUB}{d}/">{L.t("Báo cáo COT vàng, ES, NQ: số chốt ngày", "COT report for gold, ES and NQ as of")} {L.day(d)}</a></li>' for d in reversed(dates[-12:]))
        hub.write_text(shell.replace(MARK, f'<section class="article cotw"><h2>{L.t("Từng báo cáo gần đây", "Recent reports, one by one")}</h2><ul>{items}</ul></section>'), encoding="utf-8", newline="\n")
    sm = site / "sitemap.xml"
    text = sm.read_text(encoding="utf-8")
    add = "".join(f"  <url><loc>{u}</loc></url>\n" for u in urls if f"<loc>{u}</loc>" not in text)
    sm.write_text(text.replace("</urlset>", add + "</urlset>"), encoding="utf-8", newline="\n")
    print(f"cot_weekly: {len(dates)} báo cáo, {len(urls)} trang")
    return 0


if __name__ == "__main__":
    sys.exit(main())
