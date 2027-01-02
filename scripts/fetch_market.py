"""Lấy dữ liệu thị trường công khai, miễn phí, không cần API key, ghi ra site/data/market.json:

- COT (vị thế quỹ lớn) từ báo cáo Legacy của CFTC
- Vị thế theo nhóm (quỹ đầu cơ, nhà sản xuất, ngân hàng) cho Vàng và Dầu từ báo cáo Disaggregated của CFTC
- Tồn kho dầu hằng tuần từ EIA
- Lợi suất trái phiếu (danh nghĩa và thực) và đường cong lợi suất từ Bộ Tài chính Mỹ, lãi suất EFFR từ Fed New York
- Số tấn vàng quỹ SPDR Gold Shares (GLD) nắm giữ, từ file lưu trữ công khai của quỹ
- Chỉ số đô la rộng (Fed H.10) và lịch họp FOMC từ trang của Fed
- Giá vàng SJC (sjc.com.vn), tỷ giá USD Vietcombank, giá vàng / bạc thế giới (gold-api.com), quy đổi và chênh lệch
- Kịch bản quan sát mang tính giáo dục, suy ra từ các số liệu trên
Tất cả là dữ liệu công khai của cơ quan nhà nước Mỹ.
"""
import csv
import functools
import io
import json
import re
import zipfile
from datetime import date, datetime, timedelta, timezone

from common import fetch, previous_json, write_json

# ---------------------------------------------------------------- COT ----
ASSETS = {
    "GC": {"name": "Vàng", "code": "088691"},
    "ES": {"name": "S&P 500 E-mini", "code": "13874A"},
    "NQ": {"name": "Nasdaq 100 E-mini", "code": "209742"},
    "CL": {"name": "Dầu WTI", "code": "067651"},
    "BTC": {"name": "Bitcoin (CME)", "code": "133741"},
    "ETH": {"name": "Ether (CME)", "code": "146021"},
}
# Bài COT theo tuần (scripts/cot_weekly.py): mỗi báo cáo từ ngày này trở đi có một trang riêng, trang cũ giữ nguyên địa chỉ.
WEEKLY_FROM = "2026-12-14"
WEEKLY_ASSETS = ("GC", "ES", "NQ")
# Lúc bài của từng báo cáo lên trang lần đầu. Bốn bài đầu cùng lên trong lần đăng 31/12/2026; bài sau get_cot tự ghi.
WEEKLY_PUBLISHED = dict.fromkeys(("2026-12-14", "2026-12-16", "2026-12-21", "2026-12-28"), "2026-12-31T22:48:33+07:00")
COT_URL = "https://www.cftc.gov/files/dea/history/deacot{year}.zip"


def last_weeks(rows, weeks, day=lambda r: r["d"]):
    """Các báo cáo trong N tuần tính tới báo cáo cuối. Đếm theo ngày, không theo số báo cáo: từ 16/12/2026 CFTC ra hai kỳ mỗi tuần."""
    start = (date.fromisoformat(day(rows[-1])) - timedelta(weeks=weeks)).isoformat()
    return [r for r in rows if day(r) > start]


def next_report(last):
    """Lúc (UTC) sớm nhất có báo cáo sau báo cáo chốt ngày `last`: số thứ Hai ra thứ Tư, số thứ Tư ra thứ Sáu, 15:30 giờ New York.
    Thứ Hai nghỉ lễ thì số chốt dời sang thứ Ba, kỳ sau vẫn là thứ Sáu tuần đó.
    Ngày lễ làm lịch lùi 1–2 ngày: khi đó cứ mỗi lần chạy lại thử tới khi có."""
    d = date.fromisoformat(last)
    return datetime(d.year, d.month, d.day, 19, 30, tzinfo=timezone.utc) + timedelta(days={1: 3, 2: 7, 3: 6, 4: 5}.get(d.weekday(), 4))


def cot_index(window):
    """Vị trí của giá trị cuối trong biên cao–thấp của cả đoạn (0–100)."""
    lo, hi = min(window), max(window)
    return round(100 * (window[-1] - lo) / (hi - lo)) if hi > lo else 50


def with_published(cot, prev):
    """Ghi lúc lên trang của các báo cáo mới, giữ nguyên các báo cáo cũ. Chỉ ghi khi đã có bản trước để so (mất bản trước
    thì bỏ trống, không đoán)."""
    old = ((prev or {}).get("cot") or {})
    seen = {**WEEKLY_PUBLISHED, **old.get("published", {})}
    now = datetime.now(timezone(timedelta(hours=7))).isoformat(timespec="seconds")
    for d in {r[0] for rows in cot["weeks"].values() for r in rows}:     # có thể hai kỳ cùng lúc sau ngày lễ
        if d > old.get("report_date", "9"):
            seen.setdefault(d, now)
    return {**cot, "published": seen}


def get_cot(prev):
    # Chưa tới kỳ công bố sau thì dùng lại bản cũ.
    # Danh sách mã đổi (vd. thêm BTC, ETH) thì tải lại ngay.
    if prev and prev.get("cot") and set(prev["cot"].get("assets", {})) == set(ASSETS) and prev["cot"].get("weeks_from") == WEEKLY_FROM:
        if datetime.now(timezone.utc) < next_report(prev["cot"]["report_date"]):
            return with_published(prev["cot"], prev), "giữ bản cũ (chưa có báo cáo mới)"

    rows = {k: [] for k in ASSETS}
    codes = {a["code"]: k for k, a in ASSETS.items()}
    this_year = date.today().year
    for year in (this_year - 3, this_year - 2, this_year - 1, this_year):
        try:
            z = zipfile.ZipFile(io.BytesIO(fetch(COT_URL.format(year=year), timeout=60)))
        except Exception:
            if year < this_year or date.today().month > 1:
                raise   # thiếu một năm thì 52 / 156 tuần sai: báo lỗi để giữ bản cũ
            continue  # đầu tháng Một file của năm mới chưa có; thiếu hết thì báo lỗi ở dưới
        text = z.read(z.namelist()[0]).decode("latin-1")
        for r in csv.DictReader(io.StringIO(text)):
            key = codes.get(r["CFTC Contract Market Code"].strip())
            if key:
                rows[key].append({
                    "d": r["As of Date in Form YYYY-MM-DD"].strip(),
                    "long": int(r["Noncommercial Positions-Long (All)"]),
                    "short": int(r["Noncommercial Positions-Short (All)"]),
                    "oi": int(r["Open Interest (All)"]),
                })

    newest = max((r["d"] for rs in rows.values() for r in rs), default="")
    if not all(rows.values()) or newest < (prev or {}).get("cot", {}).get("report_date", ""):
        raise RuntimeError("CFTC thiếu dữ liệu")

    out = {}
    for key, rs in rows.items():
        rs = sorted({r["d"]: r for r in rs}.values(), key=lambda r: r["d"])  # bỏ trùng, xếp theo ngày
        nets = [r["long"] - r["short"] for r in rs]
        cur, prev_w = rs[-1], rs[-2]
        out[key] = {
            "name": ASSETS[key]["name"],
            "net": nets[-1],
            "change": nets[-1] - nets[-2],
            "long": cur["long"], "short": cur["short"], "oi": cur["oi"],
            "long_change": cur["long"] - prev_w["long"], "short_change": cur["short"] - prev_w["short"],
            "net_pct_oi": round(100 * nets[-1] / cur["oi"], 1),
            "index26": cot_index([r["long"] - r["short"] for r in last_weeks(rs, 26)]),
            "index156": cot_index([r["long"] - r["short"] for r in last_weeks(rs, 156)]),
            "history": [{"d": r["d"], "net": r["long"] - r["short"]} for r in last_weeks(rs, 52)],
        }
    report = max(a["history"][-1]["d"] for a in out.values())
    weeks = {}
    for key in WEEKLY_ASSETS:       # [ngày, long, short, OI], đủ 52 báo cáo trước bài đầu tiên
        rs = sorted({r["d"]: r for r in rows[key]}.values(), key=lambda r: r["d"])
        first = next((i for i, r in enumerate(rs) if r["d"] >= WEEKLY_FROM), len(rs))
        weeks[key] = [[r["d"], r["long"], r["short"], r["oi"]] for r in rs[max(0, first - 52):]]
    return with_published({"report_date": report, "assets": out, "weeks_from": WEEKLY_FROM, "weeks": weeks}, prev), None


# ------------------------------------------ Vị thế theo nhóm (Disaggregated) ----
FLOW_ASSETS = ("GC", "CL")  # báo cáo Disaggregated chỉ có cho hàng hoá
DISAGG_URL = "https://www.cftc.gov/files/dea/history/fut_disagg_txt_{year}.zip"


def get_flows(prev):
    """Quỹ đầu cơ (Managed Money), nhà sản xuất / thương nhân, ngân hàng (Swap Dealer): vị thế ròng 52 tuần."""
    if prev and prev.get("flows"):
        if datetime.now(timezone.utc) < next_report(prev["flows"]["report_date"]):
            return prev["flows"], "giữ bản cũ (chưa có báo cáo mới)"
    codes = {ASSETS[k]["code"]: k for k in FLOW_ASSETS}
    rows = {k: {} for k in FLOW_ASSETS}
    this_year = date.today().year
    for year in range(this_year - (2 if date.today().month == 1 else 1), this_year + 1):   # tháng Một: 52 tuần còn chạm năm kia
        try:
            z = zipfile.ZipFile(io.BytesIO(fetch(DISAGG_URL.format(year=year), timeout=60)))
        except Exception:
            if year < this_year or date.today().month > 1:
                raise   # thiếu một năm thì 52 / 156 tuần sai: báo lỗi để giữ bản cũ
            continue  # đầu tháng Một file của năm mới chưa có; thiếu hết thì báo lỗi ở dưới
        for r in csv.DictReader(io.StringIO(z.read(z.namelist()[0]).decode("latin-1"))):
            key = codes.get(r["CFTC_Contract_Market_Code"].strip())
            if not key:
                continue
            n = lambda c: int(r[c].strip() or 0)
            rows[key][r["Report_Date_as_YYYY-MM-DD"].strip()] = {
                "mm": n("M_Money_Positions_Long_All") - n("M_Money_Positions_Short_All"),
                "mm_long": n("M_Money_Positions_Long_All"), "mm_short": n("M_Money_Positions_Short_All"),
                "prod": n("Prod_Merc_Positions_Long_All") - n("Prod_Merc_Positions_Short_All"),
                "swap": n("Swap_Positions_Long_All") - n("Swap__Positions_Short_All"),
            }
    out = {}
    for key, by_date in rows.items():
        ds = sorted(by_date)
        if len(ds) < 2 or ds[-1] < ((prev or {}).get("flows") or {}).get("report_date", ""):
            raise ValueError(f"Thiếu dữ liệu Disaggregated cho {key}")
        cur, old = by_date[ds[-1]], by_date[ds[-2]]
        out[key] = {
            "mm": cur["mm"], "mm_change": cur["mm"] - old["mm"], "mm_long": cur["mm_long"], "mm_short": cur["mm_short"],
            "prod": cur["prod"], "prod_change": cur["prod"] - old["prod"],
            "swap": cur["swap"], "swap_change": cur["swap"] - old["swap"],
            "history": [{"d": d, "mm": by_date[d]["mm"], "prod": by_date[d]["prod"], "swap": by_date[d]["swap"]} for d in last_weeks(ds, 52, str)],
        }
    return {"report_date": max(a["history"][-1]["d"] for a in out.values()), "assets": out}, None


# ---------------------------------------------------------------- EIA ----
# Từ 09/12/2026 EIA bỏ bảng table1.csv; đọc trang lịch sử công khai của từng chuỗi (robots.txt cho phép, không cần khoá API).
# www.eia.gov từ chối tên máy khách kiểu "Mozilla/5.0 (compatible; ...)", nên gọi bằng đúng tên thư viện Python.
EIA_URL = "https://www.eia.gov/dnav/pet/hist/LeafHandler.ashx?n=PET&s={series}&f=W"
EIA_ROWS = [  # (nhãn hiển thị, mã chuỗi của EIA, nghìn thùng)
    ("Dầu thô thương mại (không gồm SPR)", "WCESTUS1"),
    ("Kho dự trữ chiến lược (SPR)", "WCSSTUS1"),
    ("Xăng", "WGTSTUS1"),
    ("Dầu chưng cất (diesel, dầu sưởi)", "WDISTUS1"),
]


def eia_weeks(page):
    """{ngày chốt: triệu thùng}. Mỗi dòng của trang là một tháng: ô B6 "2026-Dec", rồi từng cặp B5 "12/25", B3 "428,269"."""
    out = {}
    for row in page.split("<td class='B6'>")[1:]:
        year = re.match(r"(?:&nbsp;|\s)*(\d{4})-", row)
        if year:
            for m, d, v in re.findall(r"<td class='B5'>(\d\d)/(\d\d)&nbsp;</td>\s*<td class='B3'>([\d,]+)", row.split("</tr>")[0]):
                out[date(int(year[1]), int(m), int(d))] = int(v.replace(",", "")) / 1000
    return out


def get_eia(prev=None):
    """Số chốt thứ Sáu ra thứ Tư tuần sau, 10:30 giờ New York (ngày lễ lùi 1–2 ngày): chưa tới giờ thì dùng lại bản cũ."""
    old = date.fromisoformat(prev["week"]) if prev else None
    if old and datetime.now(timezone.utc) < datetime(old.year, old.month, old.day, 14, 30, tzinfo=timezone.utc) + timedelta(days=12):
        return prev
    weeks = []
    for _, series in EIA_ROWS:
        w = eia_weeks(fetch(EIA_URL.format(series=series), ua="Python-urllib").decode("latin-1"))
        if not w:
            raise ValueError(f"Không đọc được trang EIA {series}")
        if old and max(w) <= old:   # tới giờ nhưng EIA chưa cập nhật đủ bốn chuỗi: lần chạy sau thử lại
            return prev
        weeks.append(w)
    week, out = min(max(w) for w in weeks), []   # tuần mới nhất mà cả bốn chuỗi cùng có
    for (label, _), w in zip(EIA_ROWS, weeks):
        cur, before = w[week], w[week - timedelta(weeks=1)]
        out.append({"name": label, "value": cur, "change": round(cur - before, 3),
                    "year_ago": w.get(week - timedelta(weeks=52)), "unit": "triệu thùng"})
    return {"week": week.isoformat(), "rows": out}


# -------------------------------------------------------------- Vĩ mô ----
TREASURY = ("https://home.treasury.gov/resource-center/data-chart-center/interest-rates/daily-treasury-rates.csv/"
            "{year}/all?type={kind}&field_tdr_date_value={year}&page&_format=csv")
EFFR_URL = "https://markets.newyorkfed.org/api/rates/unsecured/effr/last/30.json"


@functools.lru_cache(maxsize=None)
def treasury(kind):
    """Trả về danh sách (ngày, {kỳ hạn: lợi suất}) từ mới đến cũ: cả năm nay, thêm năm trước nếu năm nay chưa đủ 30 phiên."""
    series = []
    for year in (date.today().year, date.today().year - 1):
        try:
            text = fetch(TREASURY.format(year=year, kind=kind)).decode("utf-8-sig")
        except Exception:
            if year < date.today().year or date.today().month > 1:
                raise
            continue   # file năm mới chỉ có sau phiên giao dịch đầu tiên của tháng Một
        for r in csv.DictReader(io.StringIO(text)):
            d = datetime.strptime(r.pop("Date"), "%m/%d/%Y").date()
            series.append((d, {k.strip().upper(): float(v) for k, v in r.items() if v}))
        if len(series) > 30:
            break
    return sorted(series, key=lambda x: x[0], reverse=True)


def month_ago(series):
    target = series[0][0] - timedelta(days=30)
    return next((s for s in series if s[0] <= target), series[-1])


# Quan hệ phổ biến khi chỉ số TĂNG: +1 = thường hỗ trợ giá, -1 = thường gây áp lực. Mang tính giáo dục.
IMPACT = {
    "real10": {"GC": -1, "ES": -1, "NQ": -1, "CL": 0, "BTC": -1, "ETH": -1},
    "y10":    {"GC": -1, "ES": -1, "NQ": -1, "CL": 0, "BTC": -1, "ETH": -1},
    "y2":     {"GC": -1, "ES": -1, "NQ": -1, "CL": 0, "BTC": -1, "ETH": -1},
    "be10":   {"GC": 1, "ES": 0, "NQ": 0, "CL": 1, "BTC": 0, "ETH": 0},
    "curve":  {"GC": 0, "ES": 0, "NQ": 0, "CL": 0, "BTC": 0, "ETH": 0},
    "effr":   {"GC": -1, "ES": -1, "NQ": -1, "CL": 0, "BTC": -1, "ETH": -1},
    "usd":    {"GC": -1, "ES": 0, "NQ": 0, "CL": -1, "BTC": -1, "ETH": -1},
}
FLAT = 0.05  # thay đổi dưới 0,05 điểm % xem như đi ngang
FLAT_BY = {"usd": 0.5}  # chỉ số USD rộng (~120 điểm): dưới 0,5 điểm xem như đi ngang


SHORT = {"real10": "lợi suất thực", "y10": "lợi suất 10 năm", "y2": "lợi suất 2 năm",
         "be10": "lạm phát kỳ vọng", "curve": "chênh lệch 10–2 năm", "effr": "lãi suất EFFR", "usd": "chỉ số USD rộng"}
SHORT_EN = {"real10": "real yield", "y10": "10-year yield", "y2": "2-year yield",
            "be10": "inflation expectations", "curve": "10–2 year spread", "effr": "EFFR rate", "usd": "broad dollar index"}


def macro_item(key, name, cur, old, unit, note, series=None):
    chg = round(cur[1] - old[1], 2)
    direction = 0 if abs(chg) < FLAT_BY.get(key, FLAT) else (1 if chg > 0 else -1)
    return {
        "key": key, "name": name, "short": SHORT[key], "short_en": SHORT_EN[key], "value": round(cur[1], 2), "date": cur[0].isoformat(),
        "prev": round(old[1], 2), "prev_date": old[0].isoformat(), "change": chg, "unit": unit,
        "impact": {a: s * direction for a, s in IMPACT[key].items()}, "note": note,
        # khoảng 1 tháng gần nhất, cũ -> mới, để vẽ đường xu hướng
        "history": [[d.isoformat(), round(v, 3)] for d, v in reversed(series or []) if d >= old[0]],
    }


def get_macro():
    nom, real = treasury("daily_treasury_yield_curve"), treasury("daily_treasury_real_yield_curve")
    pick = lambda series, col: [(d, v[col]) for d, v in series if col in v]
    y10, y2, r10 = pick(nom, "10 YR"), pick(nom, "2 YR"), pick(real, "10 YR")
    real_by_date = dict(r10)
    be = [(d, v - real_by_date[d]) for d, v in y10 if d in real_by_date]
    y2_by_date = dict(y2)
    curve = [(d, v - y2_by_date[d]) for d, v in y10 if d in y2_by_date]

    items = [
        macro_item("real10", "Lợi suất thực 10 năm (TIPS)", r10[0], month_ago(r10), "%",
                   "Chi phí cơ hội của việc giữ vàng. Tăng thường gây áp lực lên vàng và cổ phiếu công nghệ.", r10),
        macro_item("y10", "Lợi suất trái phiếu 10 năm", y10[0], month_ago(y10), "%",
                   "Mức chiết khấu cho định giá cổ phiếu. Tăng nhanh thường làm Nasdaq chịu áp lực hơn S&P.", y10),
        macro_item("y2", "Lợi suất 2 năm", y2[0], month_ago(y2), "%",
                   "Phản ánh kỳ vọng lãi suất Fed trong 1–2 năm tới.", y2),
        macro_item("be10", "Lạm phát kỳ vọng 10 năm (breakeven)", be[0], month_ago(be), "%",
                   "= lợi suất danh nghĩa − lợi suất thực. Tăng thường hỗ trợ vàng và dầu.", be),
        macro_item("curve", "Chênh lệch 10 năm − 2 năm", curve[0], month_ago(curve), "điểm %",
                   "Âm (đường cong đảo ngược) từng đi trước nhiều đợt suy thoái.", curve),
    ]
    try:
        effr = json.loads(fetch(EFFR_URL))["refRates"]
        s = [(date.fromisoformat(r["effectiveDate"]), r["percentRate"]) for r in effr]
        items.append(macro_item("effr", "Lãi suất qua đêm Fed (EFFR)", s[0], s[-1], "%",
                                f"Biên mục tiêu của Fed: {effr[0]['targetRateFrom']}–{effr[0]['targetRateTo']}%.", s))
    except Exception:
        pass
    try:   # chỉ số đô la rộng của Fed (H.10), thay cho DXY
        rows = list(reversed(h10_rows()))
        items.append(macro_item("usd", "Chỉ số USD rộng (Fed)", rows[0], month_ago(rows), "",
                                "Đô la mạnh so với rổ tiền tệ của các đối tác thương mại của Mỹ. Tăng thường gây áp lực lên vàng, dầu và crypto.", rows))
    except Exception as e:
        print(f"  ! usd: {type(e).__name__}: {e}")
    return items


CURVE_COLS = [("1 MO", "1T"), ("3 MO", "3T"), ("6 MO", "6T"), ("1 YR", "1N"), ("2 YR", "2N"), ("3 YR", "3N"),
              ("5 YR", "5N"), ("7 YR", "7N"), ("10 YR", "10N"), ("20 YR", "20N"), ("30 YR", "30N")]


def get_curve():
    """Đường cong lợi suất danh nghĩa: phiên mới nhất, khoảng 1 tháng trước và phiên đầu tiên của năm."""
    nom = [(d, v) for d, v in treasury("daily_treasury_yield_curve") if all(c in v for c, _ in CURVE_COLS)]
    year_start = min((s for s in nom if s[0].year == nom[0][0].year), key=lambda s: s[0])
    pick = lambda name, s: {"name": name, "date": s[0].isoformat(), "v": [s[1][c] for c, _ in CURVE_COLS]}
    return {"labels": [l for _, l in CURVE_COLS],
            "series": [pick("Hôm nay", nom[0]), pick("1 tháng trước", month_ago(nom)), pick("Đầu năm", year_start)]}


# ----------------------------------------------------- Quỹ vàng GLD ----
# File lưu trữ chính thức của SPDR Gold Shares (xlsx), cột "Tonnes of Gold". Quỹ cập nhật mỗi ngày giao dịch sau giờ
# đóng cửa New York. Chỉ đăng số tấn và thay đổi (như báo chí vẫn đăng), không đăng lại cả file.
# Điều khoản của quỹ chỉ cho dùng cá nhân / phi thương mại và robots.txt của API chặn bot: chủ chấp nhận rủi ro
# (2026-11-19), nên tải ít nhất có thể (một lần mỗi ngày giao dịch), ghi nguồn + nhãn hiệu, quỹ yêu cầu thì gỡ ngay.
GLD_URL = "https://api.spdrgoldshares.com/api/v1/historical-archive?product=gld&exchange=NYSE&lang=en"
GLD_SHEET = "US GLD Historical Archive"
GLD_KEEP_DAYS = 183  # khoảng 6 tháng cho biểu đồ
GLD_SLOT_HOUR = 23  # giờ UTC (6:00 VN): sớm nhất có thể đã có số của phiên New York vừa đóng
GLD_RETRY = timedelta(hours=3)  # quỹ công bố muộn (00:49 UTC vẫn chưa có): thử lại cách 3 giờ
GLD_GIVE_UP = timedelta(hours=12)  # sau mốc 12 giờ vẫn chưa có (ngày nghỉ lễ Mỹ): thôi, chờ mốc sau


def gld_slot(now):
    """Mốc tải gần nhất: 23:00 UTC của ngày giao dịch gần nhất (thứ 7, chủ nhật lùi về thứ 6)."""
    s = now.replace(hour=GLD_SLOT_HOUR, minute=0, second=0, microsecond=0)
    if now < s:
        s -= timedelta(days=1)
    while s.weekday() >= 5:
        s -= timedelta(days=1)
    return s


def gld_fresh(old, now):
    """Bản cũ còn dùng được, không cần gọi máy chủ của quỹ: đã có số của phiên ứng với mốc gần nhất, hoặc vừa thử
    trong GLD_RETRY, hoặc đã quá GLD_GIVE_UP sau mốc (phiên đó không có số)."""
    slot, fetched = gld_slot(now), datetime.fromisoformat(old["fetched"])
    return (date.fromisoformat(old["date"]) >= slot.date() or now - fetched < GLD_RETRY
            or fetched >= slot + GLD_GIVE_UP)


def xlsx_rows(blob, sheet_name):
    """Đọc một sheet xlsx bằng thư viện chuẩn: danh sách hàng, mỗi hàng là {cột: giá trị chuỗi}."""
    import re
    import xml.etree.ElementTree as ET
    ns = {"m": "http://schemas.openxmlformats.org/spreadsheetml/2006/main"}
    rid = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}id"
    z = zipfile.ZipFile(io.BytesIO(blob))
    strings = ["".join(t.text or "" for t in si.iter(f"{{{ns['m']}}}t"))
               for si in ET.fromstring(z.read("xl/sharedStrings.xml")).findall("m:si", ns)]
    sheet = next(s for s in ET.fromstring(z.read("xl/workbook.xml")).find("m:sheets", ns) if s.get("name") == sheet_name)
    rels = ET.fromstring(z.read("xl/_rels/workbook.xml.rels"))
    target = next(r.get("Target") for r in rels if r.get("Id") == sheet.get(rid)).lstrip("/")
    root = ET.fromstring(z.read(target if target.startswith("xl/") else "xl/" + target))
    rows = []
    for row in root.iter(f"{{{ns['m']}}}row"):
        out = {}
        for c in row.findall("m:c", ns):
            v = c.find("m:v", ns)
            if v is None:
                continue
            col = re.match(r"[A-Z]+", c.get("r")).group()
            out[col] = strings[int(v.text)] if c.get("t") == "s" else v.text
        rows.append(out)
    return rows


def get_gld(prev):
    old = prev.get("gld")
    if old and old.get("log") and gld_fresh(old, datetime.now(timezone.utc)):
        return old
    rows = xlsx_rows(fetch(GLD_URL, timeout=60), GLD_SHEET)
    head = rows[0]
    col = {name: c for c, name in head.items()}
    dcol, tcol = col["Date"], col["Tonnes of Gold"]
    series = []
    for r in rows[1:]:
        try:
            d = datetime.strptime(r[dcol].strip(), "%d-%b-%Y").date()
            t = float(r[tcol])
        except (KeyError, ValueError):
            continue  # ngày nghỉ ghi chữ "HOLIDAY", hoặc hàng trống
        series.append((d, t))
    series.sort(key=lambda x: x[0], reverse=True)  # mới -> cũ, như các chuỗi lợi suất
    if len(series) < 30:
        raise ValueError("File GLD quá ít dòng")
    cur = series[0]
    ago = lambda days: next((s for s in series if s[0] <= cur[0] - timedelta(days=days)), series[-1])
    year_end = next(s for s in series if s[0].year < cur[0].year)
    chg = lambda old: round(cur[1] - old[1], 2)
    last_year = [t for d, t in series if d > cur[0] - timedelta(days=365)]
    return {
        "fetched": datetime.now(timezone.utc).isoformat(), "date": cur[0].isoformat(), "tonnes": round(cur[1], 2),
        "d1": chg(series[1]), "d1_date": series[1][0].isoformat(),
        "w1": chg(ago(7)), "m1": chg(ago(30)), "ytd": chg(year_end), "year_end_date": year_end[0].isoformat(),
        "high52": round(max(last_year), 2), "low52": round(min(last_year), 2),
        "history": [[d.isoformat(), round(t, 2)] for d, t in reversed(series) if d > cur[0] - timedelta(days=GLD_KEEP_DAYS)],
        # cho bài COT theo tuần: đủ từ trước báo cáo đầu tiên
        "log": [[d.isoformat(), round(t, 2)] for d, t in reversed(series) if d >= date.fromisoformat(WEEKLY_FROM) - timedelta(days=21)],
    }


# ------------------------------------------------------------- Crypto ----
# Giá: CoinGecko (API công khai, phải ghi nguồn). Tâm lý: Crypto Fear & Greed Index của alternative.me (phải ghi nguồn).
COINS = [("bitcoin", "BTC", "Bitcoin"), ("ethereum", "ETH", "Ether"), ("solana", "SOL", "Solana")]
CG_URL = ("https://api.coingecko.com/api/v3/coins/markets?vs_currency=usd&ids={ids}"
          "&sparkline=true&price_change_percentage=24h,7d,30d")
FNG_URL = "https://api.alternative.me/fng/?limit=30"
FNG_VI = {"Extreme Fear": "Sợ hãi tột độ", "Fear": "Sợ hãi", "Neutral": "Trung lập",
          "Greed": "Tham lam", "Extreme Greed": "Tham lam tột độ"}


def get_crypto():
    rows = {r["id"]: r for r in json.loads(fetch(CG_URL.format(ids=",".join(c[0] for c in COINS))))}
    coins = []
    for cid, sym, name in COINS:
        r = rows[cid]
        spark = (r.get("sparkline_in_7d") or {}).get("price") or []
        step = max(1, len(spark) // 56)  # khoảng 56 điểm là đủ cho đường 7 ngày
        pts = spark[::step]
        if spark and pts[-1] != spark[-1]:
            pts.append(spark[-1])
        coins.append({
            "sym": sym, "name": name, "price": r["current_price"],
            "ch24": r.get("price_change_percentage_24h_in_currency"),
            "ch7": r.get("price_change_percentage_7d_in_currency"),
            "ch30": r.get("price_change_percentage_30d_in_currency"),
            "high24": r.get("high_24h"), "low24": r.get("low_24h"),
            "spark": [round(v, 2) for v in pts],
        })
    fng = None
    try:
        data = json.loads(fetch(FNG_URL))["data"]  # mới -> cũ
        fng = {"value": int(data[0]["value"]), "label": FNG_VI.get(data[0]["value_classification"], data[0]["value_classification"]),
               "history": [int(d["value"]) for d in reversed(data)]}
    except Exception as e:
        print(f"  ! fear & greed: {type(e).__name__}: {e}")
    return {"time": datetime.now(timezone.utc).isoformat(), "coins": coins, "fng": fng}


# --------------------------------------- Vàng trong nước, tỷ giá USD ----
# SJC: bảng giá công khai (robots.txt Allow: /, chỉ cấm bot huấn luyện AI). Vietcombank: tỷ giá công khai (robots.txt
# Allow: /; file XML ghi "một lần mỗi 5 phút", ta gọi 30 phút một lần). Giá vàng / bạc thế giới: gold-api.com (miễn phí,
# điều khoản cho dùng trên website). Mọi con số là tham khảo, ghi nguồn trên trang.
SJC_URL = "https://sjc.com.vn/GoldPrice/Services/PriceService.ashx"
VCB_URL = "https://www.vietcombank.com.vn/api/exchangerates?date={d}"
METAL_URL = "https://api.gold-api.com/price/{sym}"
LUONG_OZ = 37.5 / 31.1034768   # 1 lượng = 37,5 g; 1 troy ounce = 31,1034768 g


def get_vn(prev):
    # SJC / Vietcombank can block data-centre IPs (GitHub Actions answered 403): name the source in the error.
    # site/app.js then fetches the same public prices from the visitor's browser (both send CORS headers).
    try:
        sjc = json.loads(fetch(SJC_URL))
    except Exception as e:
        raise RuntimeError(f"SJC: {type(e).__name__}: {e}") from e
    rows = {r["Id"]: r for r in sjc.get("data", [])}
    bar, ring = rows.get(1), rows.get(49)   # Id 1: vàng miếng SJC 1L-1KG, Id 49: nhẫn SJC 99,99 (Hồ Chí Minh)
    if not bar:
        raise ValueError("SJC: thiếu dòng vàng miếng")
    usd, last_err = None, None
    for back in range(0, 5):   # cuối tuần / ngày lễ / ngày lỗi: lấy ngày gần nhất có tỷ giá
        d = (datetime.now(timezone(timedelta(hours=7))) - timedelta(days=back)).date().isoformat()
        try:
            r = json.loads(fetch(VCB_URL.format(d=d)))
        except Exception as e:
            print(f"  ! vietcombank {d}: {type(e).__name__}: {e}")
            last_err = f"{type(e).__name__}: {e}"
            continue
        usd = next((x for x in r.get("Data", []) if x.get("currencyCode") == "USD"), None)
        if usd:
            usd = {"buy": float(usd["transfer"]), "sell": float(usd["sell"]), "date": r.get("UpdatedDate") or d}
            break
    if not usd:
        raise ValueError(f"Vietcombank: không có tỷ giá USD ({last_err or 'không có dòng USD'})")
    xau, xag = (json.loads(fetch(METAL_URL.format(sym=s))) for s in ("XAU", "XAG"))
    world = xau["price"] * LUONG_OZ * usd["sell"]          # giá vàng thế giới quy ra VNĐ / lượng, chưa thuế phí
    out = {
        "time": datetime.now(timezone.utc).isoformat(),
        "sjc": {"buy": bar["BuyValue"], "sell": bar["SellValue"], "date": sjc.get("latestDate")},
        "ring": {"buy": ring["BuyValue"], "sell": ring["SellValue"]} if ring else None,
        "usd": usd,
        "xau": round(xau["price"], 2), "xag": round(xag["price"], 3), "metal_time": xau.get("updatedAt"),
        "world": round(world, -3), "spread": round(bar["SellValue"] - world, -3),
        "ratio": round(xau["price"] / xag["price"], 2),
    }
    # một điểm mỗi ngày (giờ VN) để vẽ chênh lệch theo thời gian; giữ 120 ngày
    day = datetime.now(timezone(timedelta(hours=7))).date().isoformat()
    hist = [h for h in ((prev or {}).get("history") or []) if h[0] != day]
    hist.append([day, out["sjc"]["sell"], out["world"], usd["sell"]])
    out["history"] = hist[-120:]
    return out


# Chỉ số đô la Mỹ rộng (Nominal Broad U.S. Dollar Index) của Fed, bảng H.10: dữ liệu công khai của Chính phủ Mỹ.
H10_URL = "https://www.federalreserve.gov/releases/h10/summary/jrxwtfb_nb.htm"


@functools.lru_cache(maxsize=1)
def h10_rows():
    import re
    html = fetch(H10_URL).decode("utf-8", "replace")
    rows = []
    for d, v in re.findall(r"<th[^>]*>\s*(\d{1,2}-[A-Z]{3}-\d{2})\s*</th>\s*<td[^>]*>\s*([\d.]+)\s*</td>", html):
        rows.append((datetime.strptime(d, "%d-%b-%y").date(), float(v)))
    rows.sort()
    if len(rows) < 30:
        raise ValueError("H.10: quá ít dòng")
    return rows


# Lịch họp FOMC: trang chính thức của Fed (công khai). Quyết định lãi suất công bố 14:00 giờ New York ngày họp cuối.
FOMC_URL = "https://www.federalreserve.gov/monetarypolicy/fomccalendars.htm"
MONTHS = {m[:3]: i for i, m in enumerate(["January", "February", "March", "April", "May", "June", "July", "August",
                                          "September", "October", "November", "December"], 1)}


def get_fomc():
    import re
    html = fetch(FOMC_URL).decode("utf-8", "replace")
    heads = [(m.start(), int(m.group(1))) for m in re.finditer(r"(20\d\d) FOMC Meetings", html)]
    out = []
    for i, (pos, year) in enumerate(heads):
        seg = html[pos: heads[i + 1][0] if i + 1 < len(heads) else len(html)]
        for chunk in seg.split("fomc-meeting__month")[1:]:   # one meeting per chunk, with its notes
            m = re.search(r'^[^>]*>\s*<strong>([^<]+)</strong>.*?fomc-meeting__date[^>]*>([^<]+)<', chunk, re.S)
            if not m:
                continue
            mon, days = m.groups()
            # "December" / "Apr/May" with "30-1"; skip notation votes, unscheduled meetings and the policy-strategy
            # meetings (no 14:00 rate decision)
            note = re.sub(r"<[^>]+>", " ", chunk[m.end():])
            if re.search(r"notation|unscheduled|cancel", days, re.I) or re.search(r"Strategy Meeting", note, re.I):
                continue
            parts = [x.strip()[:3] for x in mon.split("/")]
            nums = re.findall(r"\d+", days)
            if not nums or any(x not in MONTHS for x in parts):
                continue
            m1, m2 = MONTHS[parts[0]], MONTHS[parts[-1]]
            end = date(year + (1 if m2 < m1 else 0), m2, int(nums[-1]))
            start = date(year, m1, int(nums[0]))
            out.append({"start": start.isoformat(), "end": end.isoformat(), "sep": "*" in days})
    out = sorted({m["end"]: m for m in out}.values(), key=lambda m: m["end"])
    today = date.today()
    upcoming = [m for m in out if date.fromisoformat(m["end"]) >= today - timedelta(days=1)]
    if not upcoming:
        raise ValueError("FOMC: không thấy kỳ họp sắp tới")
    return {"meetings": upcoming[:8]}


# ----------------------------------------------------------- Kịch bản ----
def scenarios(cot, macro, eia, gld=None):
    """Gợi ý những điều nên quan sát, suy ra theo quy tắc đơn giản. Không phải khuyến nghị.
    Mỗi câu viết luôn hai thứ tiếng: notes (Việt) và notes_en (Anh) cho nút VI / EN của trang."""
    out = {}
    for key in ASSETS:
        notes, notes_en = [], []

        def add(vi, en):
            notes.append(vi)
            notes_en.append(en)

        c = cot["assets"].get(key) if cot else None
        if c:
            i = c["index156"]
            if i >= 80:
                add(f"Quỹ lớn đang mua ròng gần mức cao nhất 3 năm (COT Index {i}). "
                    "Vị thế đông người dễ bị chốt lời mạnh khi có tin bất lợi.",
                    f"Large funds are net long near a 3-year high (COT Index {i}). "
                    "A crowded position can see sharp profit-taking on bad news.")
            elif i <= 20:
                add(f"Vị thế ròng của quỹ lớn gần mức thấp nhất 3 năm (COT Index {i}). "
                    "Bên bán đã đông, chú ý khả năng đảo chiều khi có tin tốt.",
                    f"Large funds' net position is near a 3-year low (COT Index {i}). "
                    "The short side is crowded; watch for a reversal on good news.")
            else:
                add(f"Vị thế quỹ lớn ở vùng giữa (COT Index {i}), chưa cực đoan.",
                    f"Large funds are mid-range (COT Index {i}), not extreme.")
            if c["change"]:
                way, way_en = ("tăng", "rose") if c["change"] > 0 else ("giảm", "fell")
                add(f"So với báo cáo trước, vị thế ròng {way} {abs(c['change']):,} hợp đồng.".replace(",", "."),
                    f"Since the previous report the net position {way_en} by {abs(c['change']):,} contracts.")
        moved = lambda sign: [m for m in macro if m["impact"].get(key) == sign]
        word = lambda m: f"{m['short']} {'tăng' if m['change'] > 0 else 'giảm'}"
        word_en = lambda m: f"{m.get('short_en', m['short'])} {'up' if m['change'] > 0 else 'down'}"
        support, pressure = moved(1), moved(-1)
        score = len(support) - len(pressure)
        if support:
            add("Vĩ mô 1 tháng qua hỗ trợ: " + ", ".join(map(word, support)) + ".",
                "Macro over the past month is supportive: " + ", ".join(map(word_en, support)) + ".")
        if pressure:
            add("Vĩ mô 1 tháng qua gây áp lực: " + ", ".join(map(word, pressure)) + ".",
                "Macro over the past month is a headwind: " + ", ".join(map(word_en, pressure)) + ".")
        if not support and not pressure:
            add("Các chỉ số vĩ mô chính gần như đi ngang trong 1 tháng qua.",
                "The main macro indicators were roughly flat over the past month.")
        if key == "CL" and eia:
            crude = eia["rows"][0]
            draw = crude["change"] < 0
            add(f"Tồn kho dầu thô thương mại tuần gần nhất {'giảm' if draw else 'tăng'} {abs(crude['change']):.1f} triệu thùng"
                + (" (thường được đọc là cầu mạnh)." if draw else " (thường được đọc là cầu yếu)."),
                f"Commercial crude inventories {'fell' if draw else 'rose'} {abs(crude['change']):.1f} million barrels last week"
                + (" (usually read as strong demand)." if draw else " (usually read as weak demand)."))
        if key == "GC" and gld and abs(gld["m1"]) >= 0.5:
            buy = gld["m1"] > 0
            vn = lambda v: f"{v:,.1f}".replace(",", " ").replace(".", ",").replace(" ", ".")  # 1.044,4
            add(f"Quỹ vàng SPDR (GLD) 1 tháng qua {'mua ròng' if buy else 'bán ròng'} {vn(abs(gld['m1']))} tấn, "
                f"đang giữ {vn(gld['tonnes'])} tấn.",
                f"The SPDR gold fund (GLD) was a net {'buyer' if buy else 'seller'} of {abs(gld['m1']):,.1f} tonnes "
                f"over the past month and holds {gld['tonnes']:,.1f} tonnes.")
        out[key] = {"bias": (score > 0) - (score < 0), "notes": notes, "notes_en": notes_en}
    return out


def main():
    prev = previous_json("market.json") or {}
    data = {"updated": datetime.now(timezone.utc).isoformat(), "errors": {}}
    for name, fn in (("cot", lambda: get_cot(prev)), ("flows", lambda: get_flows(prev)), ("eia", lambda: get_eia(prev.get("eia"))),
                     ("macro", get_macro), ("curve", get_curve), ("crypto", get_crypto), ("gld", lambda: get_gld(prev)),
                     ("vn", lambda: get_vn(prev.get("vn"))), ("fomc", get_fomc)):
        try:
            res = fn()
            if name in ("cot", "flows"):
                res, info = res
                if info:
                    print(f"{name}: {info}")
            data[name] = res
        except Exception as e:
            data["errors"][name] = f"{type(e).__name__}: {e}"
            data[name] = prev.get(name)  # nguồn lỗi thì giữ bản cũ
            print(f"  ! {name}: {data['errors'][name]}")
    # chỉ số USD rộng lấy từ nguồn riêng (Fed H.10): nguồn lỗi thì giữ bản cũ của riêng dòng đó
    if data.get("macro") and not any(m.get("key") == "usd" for m in data["macro"]):
        old = next((m for m in (prev.get("macro") or []) if m.get("key") == "usd"), None)
        if old:
            data["macro"].append(old)
    data["scenarios"] = scenarios(data.get("cot"), data.get("macro") or [], data.get("eia"), data.get("gld"))
    write_json("market.json", data)
    cot = data.get("cot") or {}
    print(f"COT {cot.get('report_date')}, nhóm {(data.get('flows') or {}).get('report_date')}, "
          f"EIA {(data.get('eia') or {}).get('week')}, vĩ mô {len(data.get('macro') or [])} chỉ số, "
          f"đường cong {((data.get('curve') or {}).get('series') or [{}])[0].get('date')}.")


if __name__ == "__main__":
    main()
