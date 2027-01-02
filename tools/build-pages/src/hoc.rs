//! The /hoc/ knowledge library: Wyckoff, Volume / Market Profile, order flow, GEX, COT and how they fit together.
//!
//! Public site = the basic theory only (RULES.md section 6, owner 2026-12-07: "Lý thuyết công khai, phần sâu VIP").
//! The full lessons (application, real chart examples, exercises) live in the private Tuong-Chart repo (hoc/vi,
//! hoc/en) and are served to members inside Wyckdelta Chart; this repo is a public GitHub Pages repo, so those parts
//! must never be written here. A source file holding a member-only part stops the build.
//!
//! One source file per lesson, scripts/site_src/hoc/<slug>.html, in this shape (parsed with regexes, so a missing tag
//! stops the build with the file name):
//!
//! ```text
//! <lesson slug="wyckoff" group="wyckoff" level="1">
//! <title>...</title>
//! <lead>...</lead>
//! <answer>the question answered in 1-3 sentences, shown first</answer>
//! <part name="ly-thuyet">HTML (its <h3> headings become the table of contents)</part>
//! <evidence><has><li>backed by a cited study</li></has><lacks><li>not proven yet</li></lacks></evidence>
//! <limits><li>...</li></limits>
//! <faq><fq>question</fq><fa>answer</fa>...</faq>
//! <locked><li>a member-only section title</li></locked>
//! <sources><li><a href="...">...</a></li></sources>
//! </lesson>
//! ```
//!
//! Article shape (owner 2026-12-12 "Có làm đi", after a competitor's library clip): quick answer, contents, theory,
//! "how far the evidence goes" (studies vs. not proven), limits and risks, the members' note naming what is locked,
//! FAQ, sources. Public evidence cites published studies only: Wyckdelta's own measurements stay in the members' part.

use super::{json_str, org_ref, p, read, related, svg, telegram_line, Page, BASE, DISCLAIMER, VIP as VIP_URL};
use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

/// Curriculum order (also prev / next order).
pub const ORDER: &[&str] = &[
    "wyckoff",
    "wyckoff-su-kien",
    "volume-profile",
    "market-profile",
    "footprint",
    "delta-cvd",
    "hap-thu-iceberg",
    "gex",
    "cot",
    "ket-hop",
];

/// (group key, heading, one-line description) in display order.
pub const GROUPS: &[(&str, &str, &str)] = &[
    ("wyckoff", "Wyckoff", "Bối cảnh: thị trường đang tích luỹ, phân phối hay đang chạy xu hướng"),
    ("profile", "Volume Profile và Market Profile", "Vị trí: giá được chấp nhận ở đâu, vùng nào giá đi nhanh"),
    ("orderflow", "Order flow", "Xác nhận: ai đang chủ động mua bán, ai đang đỡ giá"),
    ("gex", "GEX (gamma exposure)", "Chế độ biến động do vị thế quyền chọn của nhà tạo lập"),
    ("cot", "Vị thế quỹ lớn (COT)", "Bức tranh tuần: quỹ lớn nghiêng về phía nào"),
    ("tonghop", "Kết hợp", "Ghép các phương pháp thành một cách đọc chart"),
];

/// Parts that exist only in the members' version (Tuong-Chart hoc/); one of them in a public source stops the build.
const MEMBER_PARTS: &[&str] = &["van-dung", "vi-du", "bai-tap"];


/// Reading speed used for the "phút đọc" figure (words per minute; Vietnamese counted per syllable).
const WPM: usize = 220;

#[derive(Debug, Clone)]
pub struct Lesson {
    pub slug: String,
    pub group: String,
    pub level: u8,
    pub minutes: u32,
    pub title: String,
    pub lead: String,
    pub answer: String,
    /// Optional <fig>: the picture under the quick answer (img + figcaption).
    pub fig: String,
    pub theory: String,
    pub has: String,
    pub lacks: String,
    pub limits: String,
    pub faq: Vec<(String, String)>,
    pub locked: String,
    pub sources: String,
    pub dates: Dates,
}

/// When a lesson first went live and when its text last changed (ISO 8601, +07:00), with the SHA-1 of that text.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dates {
    pub published: String,
    pub modified: String,
    pub sha: String,
}

/// Kept next to the lessons and written by the build: an edited source gets a new `modified` by itself, a rebuild does not.
pub const DATES_FILE: &str = "hoc/dates.json";

fn parse_dates(json: &str) -> HashMap<String, Dates> {
    let m: HashMap<String, Dates> = re(r#""([a-z0-9-]+)"\s*:\s*\[\s*"([^"]+)"\s*,\s*"([^"]+)"\s*,\s*"([0-9a-f]{40})"\s*\]"#)
        .captures_iter(json)
        .map(|c| (c[1].to_string(), Dates { published: c[2].into(), modified: c[3].into(), sha: c[4].into() }))
        .collect();
    // an unreadable row would silently make an old lesson "published today"
    assert_eq!(m.len(), json.matches('[').count(), "{DATES_FILE}: a row is not [published, modified, sha1]");
    m
}

/// The stored dates when the text is unchanged; a changed text was modified now, an unknown lesson is published now.
fn dates_for(old: Option<&Dates>, src: &str, now: &str) -> Dates {
    let sha = sha1_smol::Sha1::from(src).digest().to_string();
    match old {
        Some(d) if d.sha == sha => d.clone(),
        Some(d) => Dates { published: d.published.clone(), modified: now.into(), sha },
        None => Dates { published: now.into(), modified: now.into(), sha },
    }
}

pub fn dates_json() -> String {
    let rows: Vec<String> = all()
        .iter()
        .map(|l| format!(r#"  "{}": ["{}", "{}", "{}"]"#, l.slug, l.dates.published, l.dates.modified, l.dates.sha))
        .collect();
    format!("{{\n{}\n}}\n", rows.join(",\n"))
}

/// Seconds since 1970 as Vietnam time, "2027-01-02T18:05:00+07:00" (civil-from-days, no date crate needed).
fn iso_vn(unix: u64) -> String {
    let t = unix as i64 + 7 * 3600;
    let (days, s) = (t.div_euclid(86400), t.rem_euclid(86400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}+07:00", s / 3600, s / 60 % 60, s % 60)
}

/// `<time>` with the day as readers write it; the English text travels in data-en, so a new date needs no translation.
fn time_tag(iso: &str) -> String {
    const MONTHS: [&str; 12] =
        ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let n = |r: std::ops::Range<usize>| iso[r].parse::<usize>().unwrap_or_else(|_| panic!("bad date {iso}"));
    let (y, m, d) = (n(0..4), n(5..7), n(8..10));
    format!(r#"<time datetime="{iso}" data-i18n-skip data-en="{d} {} {y}">{d}/{m}/{y}</time>"#, MONTHS[m - 1])
}

fn re(s: &str) -> Regex {
    Regex::new(s).unwrap()
}

fn cap(src: &str, file: &str, pat: &str) -> String {
    re(pat).captures(src).unwrap_or_else(|| panic!("{file}: no match for {pat}"))[1].trim().to_string()
}

fn strip_tags(s: &str) -> String {
    re(r"<[^>]*>").replace_all(s, " ").into_owned()
}

pub(crate) fn strip_plain(s: &str) -> String {
    strip_tags(s)
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Minutes to read the lead + theory, at least 1.
fn reading_minutes(html: &str) -> u32 {
    let words = strip_tags(html).split_whitespace().count();
    words.div_ceil(WPM).max(1) as u32
}

pub fn parse(src: &str, file: &str) -> Lesson {
    let head = re(r#"<lesson\s+([^>]*)>"#).captures(src).unwrap_or_else(|| panic!("{file}: no <lesson ...>"))[1].to_string();
    let attr = |k: &str| cap(&head, file, &format!(r#"\b{k}="([^"]*)""#));
    let group = attr("group");
    assert!(GROUPS.iter().any(|g| g.0 == group), "{file}: unknown group {group}");
    let level: u8 = attr("level").parse().unwrap_or_else(|_| panic!("{file}: level must be 1-3"));
    assert!((1..=3).contains(&level), "{file}: level must be 1-3");
    for m in MEMBER_PARTS {
        assert!(
            !re(&format!(r#"<part\s+name="{m}""#)).is_match(src),
            "{file}: member-only part \"{m}\" in a public source (it belongs in Tuong-Chart hoc/)"
        );
    }
    let lead = cap(src, file, r"(?s)<lead>(.*?)</lead>");
    let answer = cap(src, file, r"(?s)<answer>(.*?)</answer>");
    let theory = cap(src, file, r#"(?s)<part\s+name="ly-thuyet"\s*>(.*?)</part>"#);
    let evidence = cap(src, file, r"(?s)<evidence>(.*?)</evidence>");
    let has = cap(&evidence, file, r"(?s)<has>(.*?)</has>");
    let lacks = cap(&evidence, file, r"(?s)<lacks>(.*?)</lacks>");
    let limits = cap(src, file, r"(?s)<limits>(.*?)</limits>");
    let faq_src = cap(src, file, r"(?s)<faq>(.*?)</faq>");
    let faq: Vec<(String, String)> = re(r"(?s)<fq>(.*?)</fq>\s*<fa>(.*?)</fa>")
        .captures_iter(&faq_src)
        .map(|c| (c[1].trim().to_string(), c[2].trim().to_string()))
        .collect();
    assert!(faq.len() >= 2, "{file}: <faq> needs at least 2 <fq>/<fa> pairs");
    assert_eq!(faq.len(), re("<fq>").find_iter(&faq_src).count(), "{file}: every <fq> needs its <fa>");
    for (k, v) in [("has", &has), ("lacks", &lacks), ("limits", &limits)] {
        assert!(v.contains("<li>"), "{file}: <{k}> needs at least one <li>");
    }
    let locked = cap(src, file, r"(?s)<locked>(.*?)</locked>");
    assert!(locked.contains("<li>"), "{file}: <locked> needs at least one <li>");
    let faq_text: String = faq.iter().map(|(q, a)| format!("{q} {a} ")).collect();
    Lesson {
        slug: attr("slug"),
        group,
        level,
        minutes: reading_minutes(&format!("{lead} {answer} {theory} {has} {lacks} {limits} {faq_text}")),
        title: cap(src, file, r"(?s)<title>(.*?)</title>"),
        lead,
        answer,
        fig: re(r"(?s)<fig>(.*?)</fig>").captures(src).map(|c| format!(r#"<figure class="lfig">{}</figure>"#, c[1].trim())).unwrap_or_default(),
        theory,
        has,
        lacks,
        limits,
        faq,
        locked,
        sources: cap(src, file, r"(?s)<sources>(.*?)</sources>"),
        dates: Dates::default(),
    }
}

pub fn all() -> &'static Vec<Lesson> {
    static L: OnceLock<Vec<Lesson>> = OnceLock::new();
    L.get_or_init(|| {
        let stored = parse_dates(&read(DATES_FILE));
        let now = iso_vn(SystemTime::now().duration_since(UNIX_EPOCH).expect("clock before 1970").as_secs());
        ORDER
            .iter()
            .map(|slug| {
                let file = format!("hoc/{slug}.html");
                let src = read(&file);
                let mut l = parse(&src, &file);
                l.dates = dates_for(stored.get(*slug), &src, &now);
                assert_eq!(l.slug, *slug, "{file}: slug attribute differs from the file name");
                l
            })
            .collect()
    })
}

pub fn level_name(level: u8) -> &'static str {
    match level {
        1 => "Cơ bản",
        2 => "Trung cấp",
        _ => "Nâng cao",
    }
}

fn group_name(key: &str) -> &'static str {
    GROUPS.iter().find(|g| g.0 == key).map(|g| g.1).unwrap()
}

fn meta(l: &Lesson) -> String {
    format!(
        r#"<span class="lv lv{lvn}">{lv}</span><span>{min} phút đọc</span><span>{grp}</span>"#,
        lvn = l.level,
        lv = level_name(l.level),
        min = l.minutes,
        grp = group_name(&l.group)
    )
}

/// The note under the theory: the rest of the lesson is for members (RULES.md section 6 wording), naming each locked
/// section so the reader knows what is there (no price, no button besides the members' channel).
fn vip_note(locked: &str) -> String {
    format!(
        r#"<aside class="lvip" id="thanh-vien"><p><b>Bản đầy đủ cho thành viên trong Wyckdelta Chart</b></p><p>Phần dưới đây chỉ có trong bản thành viên:</p><ul class="llock">{locked}</ul><p><a href="{VIP_URL}" target="_blank" rel="noopener">Thành viên VIP</a></p></aside>"#
    )
}

/// Gives every theory <h3> an id (m1, m2...) and returns the headings for the table of contents.
fn number_headings(theory: &str) -> (String, Vec<(String, String)>) {
    let mut toc = Vec::new();
    let out = re(r"(?s)<h3>(.*?)</h3>")
        .replace_all(theory, |c: &regex::Captures| {
            let id = format!("m{}", toc.len() + 1);
            toc.push((id.clone(), strip_tags(&c[1]).split_whitespace().collect::<Vec<_>>().join(" ")));
            format!(r#"<h3 id="{id}">{}</h3>"#, &c[1])
        })
        .into_owned();
    (out, toc)
}

fn tool_html(slug: &str) -> &'static str {
    match slug {
        "wyckoff" => concat!(
            r#"<section class="lpart htool" id="cong-cu" data-hoc-tool="pnf">"#,
            r#"<div class="htool-head"><h2>Công cụ tính mục tiêu giá PnF (Wyckoff)</h2><span class="htool-tag">Chạy trên trình duyệt</span></div>"#,
            r#"<p class="htool-lead">Thực hành quy luật Nguyên nhân và Kết quả theo công thức Point &amp; Figure chuẩn Wyckoff: biên độ = số cột × cỡ ô × số ô đảo chiều.</p>"#,
            r#"<div class="htool-grid">"#,
            r#"<div class="htool-field htool-wide"><label for="pnf-dir">Chiều đếm</label><select id="pnf-dir" data-f="dir"><option value="up">Tích luỹ (hướng lên)</option><option value="down">Phân phối (hướng xuống)</option></select></div>"#,
            r#"<div class="htool-field"><label for="pnf-base">Mốc giá xuất phát</label><input id="pnf-base" data-f="base" type="number" inputmode="decimal" min="0.0001" step="any" value="2650"></div>"#,
            r#"<div class="htool-field"><label for="pnf-cols">Số cột ngang</label><input id="pnf-cols" data-f="cols" type="number" inputmode="decimal" min="1" max="10000" step="1" value="10"></div>"#,
            r#"<div class="htool-field"><label for="pnf-box">Cỡ mỗi ô (Box)</label><input id="pnf-box" data-f="box" type="number" inputmode="decimal" min="0.0001" step="any" value="1"></div>"#,
            r#"<div class="htool-field"><label for="pnf-rev">Đảo chiều (Reversal)</label><input id="pnf-rev" data-f="rev" type="number" inputmode="decimal" min="1" max="100" step="1" value="3"></div>"#,
            r#"</div>"#,
            r#"<div class="htool-out" aria-live="polite">"#,
            r#"<div class="htool-kpi"><span>Biên độ mục tiêu</span><b class="htool-val num" data-o="move" data-i18n-skip>—</b></div>"#,
            r#"<div class="htool-kpi pri"><span>Mốc giá ước lượng</span><b class="htool-val num" data-o="target" data-i18n-skip>—</b></div>"#,
            r#"<div class="htool-kpi"><span>Phép tính</span><b class="htool-val num" data-o="formula" data-i18n-skip>—</b></div>"#,
            r#"</div>"#,
            r#"<p class="htool-msg" data-o="note" data-i18n-skip aria-live="polite"></p>"#,
            r#"<div class="htool-foot"><small>Công cụ minh hoạ học tập chạy ngay trên trình duyệt, không lưu dữ liệu; không phải lời khuyên đầu tư.</small>"#,
            r#"<a class="btn green sm" href="https://fchart.wyckdelta.com/" target="_blank" rel="noopener">Mở Wyckdelta Chart Free</a></div>"#,
            r#"</section>"#
        ),
        "footprint" | "volume-profile" => concat!(
            r#"<section class="lpart htool" id="cong-cu" data-hoc-tool="possize">"#,
            r#"<div class="htool-head"><h2>Công cụ tính khối lượng lệnh và tỷ lệ R:R</h2><span class="htool-tag">Chạy trên trình duyệt</span></div>"#,
            r#"<p class="htool-lead">Đặt dừng lỗ ở biên vùng Volume Profile hoặc vùng mất cân bằng Footprint, rồi tính ngay khối lượng tối đa đúng mức rủi ro cho phép.</p>"#,
            r#"<div class="htool-grid">"#,
            r#"<div class="htool-field"><label for="ps-sym">Loại tài sản</label><select id="ps-sym" data-f="sym">"#,
            r#"<option value="BTC">BTC/USDT (Crypto)</option>"#,
            r#"<option value="ETH">ETH/USDT (Crypto)</option>"#,
            r#"<option value="MGC">Vàng Micro (MGC)</option>"#,
            r#"<option value="GC">Vàng Tiêu chuẩn (GC)</option>"#,
            r#"<option value="MES">S&amp;P 500 Micro (MES)</option>"#,
            r#"<option value="ES">S&amp;P 500 E-mini (ES)</option>"#,
            r#"<option value="MNQ">Nasdaq 100 Micro (MNQ)</option>"#,
            r#"<option value="NQ">Nasdaq 100 E-mini (NQ)</option>"#,
            r#"</select></div>"#,
            r#"<div class="htool-field"><label for="ps-eq">Vốn tài khoản (USD)</label><input id="ps-eq" data-f="equity" type="number" inputmode="decimal" min="1" step="any" value="10000"></div>"#,
            r#"<div class="htool-field"><label for="ps-risk">Rủi ro tối đa (%)</label><input id="ps-risk" data-f="risk" type="number" inputmode="decimal" min="0.05" max="100" step="0.1" value="1"></div>"#,
            r#"<div class="htool-field"><label for="ps-entry">Giá vào dự kiến</label><input id="ps-entry" data-f="entry" type="number" inputmode="decimal" min="0.0001" step="any" value="95000"></div>"#,
            r#"<div class="htool-field"><label for="ps-sl">Mức dừng lỗ (SL)</label><input id="ps-sl" data-f="sl" type="number" inputmode="decimal" min="0.0001" step="any" value="94500"></div>"#,
            r#"<div class="htool-field"><label for="ps-tp">Mức mục tiêu (TP)</label><input id="ps-tp" data-f="tp" type="number" inputmode="decimal" min="0.0001" step="any" value="96500"></div>"#,
            r#"</div>"#,
            r#"<div class="htool-out" aria-live="polite">"#,
            r#"<div class="htool-kpi"><span>Tiền rủi ro tối đa</span><b class="htool-val num" data-o="riskUsd" data-i18n-skip>—</b></div>"#,
            r#"<div class="htool-kpi"><span>Khoảng dừng lỗ</span><b class="htool-val num" data-o="slDist" data-i18n-skip>—</b></div>"#,
            r#"<div class="htool-kpi pri"><span>Khối lượng tối đa</span><b class="htool-val num" data-o="qty" data-i18n-skip>—</b></div>"#,
            r#"<div class="htool-kpi"><span>Tỷ lệ R:R</span><b class="htool-val num" data-o="rr" data-i18n-skip>—</b></div>"#,
            r#"<div class="htool-kpi"><span>Hoà vốn (Win rate)</span><b class="htool-val num" data-o="be" data-i18n-skip>—</b></div>"#,
            r#"<div class="htool-kpi"><span>Lãi / Lỗ dự kiến</span><b class="htool-val num" data-o="pnl" data-i18n-skip>—</b></div>"#,
            r#"</div>"#,
            r#"<p class="htool-msg" data-o="note" data-i18n-skip aria-live="polite"></p>"#,
            r#"<div class="htool-foot"><small>Công cụ minh hoạ học tập chạy ngay trên trình duyệt, chưa tính phí sàn và trượt giá; không phải lời khuyên đầu tư.</small>"#,
            r#"<a class="btn green sm" href="https://fchart.wyckdelta.com/" target="_blank" rel="noopener">Mở Wyckdelta Chart Free</a></div>"#,
            r#"</section>"#
        ),
        _ => "",
    }
}

fn body(l: &Lesson) -> String {
    let (theory, heads) = number_headings(&l.theory);
    let tool = tool_html(&l.slug);
    let sub: String = heads.iter().map(|(id, t)| format!(r##"<li><a href="#{id}">{t}</a></li>"##)).collect();
    let mut toc_html = format!(r##"<li><a href="#ly-thuyet">Lý thuyết</a><ul>{sub}</ul></li>"##);
    if !tool.is_empty() {
        toc_html += r##"<li><a href="#cong-cu">Công cụ thực hành</a></li>"##;
    }
    for (id, t) in [
        ("bang-chung", "Bằng chứng tới đâu"),
        ("gioi-han", "Giới hạn và rủi ro"),
        ("thanh-vien", "Phần cho thành viên"),
        ("hoi-dap", "Câu hỏi thường gặp"),
        ("nguon", "Nguồn gốc"),
    ] {
        toc_html += &format!(r##"<li><a href="#{id}">{t}</a></li>"##);
    }
    let faq: String = l
        .faq
        .iter()
        .map(|(q, a)| format!(r#"<details class="lfaq"><summary>{q}</summary><p>{a}</p></details>"#))
        .collect();
    format!(
        concat!(
            r#"<section class="article lesson-body"><p class="lead">{lead}</p><p class="lmeta">{meta}</p><p class="lmeta"><span>Wyckdelta biên soạn</span><a href="/ve-wyckdelta/#ab-bai">Cách làm bài</a>{dates}</p>"#,
            r#"<div class="lans"><b>Trả lời nhanh</b><p>{answer}</p></div>{fig}"#,
            r#"<nav class="ltoc" aria-label="Mục lục"><b>Mục lục</b><ol>{toc}</ol></nav>"#,
            r#"<section class="lpart" id="ly-thuyet"><h2>Lý thuyết</h2>{theory}</section>"#,
            r#"{tool}"#,
            r#"<section class="lpart" id="bang-chung"><h2>Bằng chứng tới đâu</h2>"#,
            r#"<div class="lev lev-has"><h3>Có nghiên cứu ủng hộ</h3><ul>{has}</ul></div>"#,
            r#"<div class="lev lev-lacks"><h3>Chưa đủ bằng chứng</h3><ul>{lacks}</ul></div></section>"#,
            r#"<section class="lpart" id="gioi-han"><h2>Giới hạn và rủi ro</h2><ul>{limits}</ul></section>"#,
            r#"{vip}"#,
            r#"<section class="lpart" id="hoi-dap"><h2>Câu hỏi thường gặp</h2>{faq}</section>"#,
            r#"<section class="lsrc" id="nguon"><h2>Nguồn gốc</h2><ul>{src}</ul></section>{tg}{disc}</section>"#
        ),
        lead = l.lead,
        meta = meta(l),
        dates = if l.dates.published.is_empty() {
            String::new()
        } else {
            format!(
                r#"<span>Đăng ngày {}</span><span>Cập nhật ngày {}</span>"#,
                time_tag(&l.dates.published),
                time_tag(&l.dates.modified)
            )
        },
        answer = l.answer,
        fig = l.fig,
        toc = toc_html,
        theory = theory,
        tool = tool,
        has = l.has,
        lacks = l.lacks,
        limits = l.limits,
        vip = vip_note(&l.locked),
        faq = faq,
        src = l.sources,
        tg = telegram_line(),
        disc = DISCLAIMER
    )
}

fn lesson_schemas(l: &Lesson) -> Vec<String> {
    let page_url = format!("{BASE}{}", url(&l.slug));
    let article = format!(
        r#"{{"@type":"Article","headline":{h},"description":{d},"inLanguage":"vi","url":{u},"mainEntityOfPage":{u},"image":{img},"datePublished":{pd},"dateModified":{md},"timeRequired":"PT{m}M","author":{org},"publisher":{org}}}"#,
        h = json_str(&strip_plain(&l.title)),
        d = json_str(&strip_plain(&l.lead)),
        u = json_str(&page_url),
        img = json_str(&format!("{BASE}{}", og_img(&l.slug))),
        pd = json_str(&l.dates.published),
        md = json_str(&l.dates.modified),
        org = org_ref(),
        m = l.minutes,
    );
    let qas: Vec<String> = l
        .faq
        .iter()
        .map(|(q, a)| {
            format!(
                r#"{{"@type":"Question","name":{q},"acceptedAnswer":{{"@type":"Answer","text":{a}}}}}"#,
                q = json_str(&strip_plain(q)),
                a = json_str(&strip_plain(a)),
            )
        })
        .collect();
    let faq = format!(
        r#"{{"@type":"FAQPage","mainEntity":[{}]}}"#,
        qas.join(",")
    );
    vec![article, faq]
}

/// The lesson's own share image (tools/og-images); the English twin swaps in the -en one.
fn og_img(slug: &str) -> String {
    format!("/img/og/{slug}.jpg")
}

fn url(slug: &str) -> String {
    format!("/hoc/{slug}/")
}

/// All lesson pages, prev / next in curriculum order.
pub fn pages() -> Vec<Page> {
    let ls = all();
    ls.iter()
        .enumerate()
        .map(|(i, l)| {
            let mut rel: Vec<(String, String, String)> = Vec::new();
            if let Some(n) = ls.get(i + 1) {
                rel.push((n.title.clone(), url(&n.slug), "Bài tiếp theo".into()));
            }
            if i > 0 {
                let pv = &ls[i - 1];
                rel.push((pv.title.clone(), url(&pv.slug), "Bài trước".into()));
            }
            rel.push(("Tất cả bài học".into(), "/hoc/".into(), "Thư viện kiến thức".into()));
            let rel_ref: Vec<(&str, &str, &str)> = rel.iter().map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str())).collect();
            let mut pg = p(&url(&l.slug), "hoc", &l.title, &l.title, &l.lead, body(l) + &related(&rel_ref))
                .kicker("Học")
                .no_data();
            pg.schemas = lesson_schemas(l);
            pg.og_img = og_img(&l.slug);
            pg.og_alt = og_alt(l);
            pg
        })
        .collect()
}

/// What the lesson's share image shows: the picture under the quick answer, except /hoc/gex/ (a diagram there, so that
/// no old price level travels with every share).
fn og_alt(l: &Lesson) -> String {
    if l.slug == "gex" {
        return "Hình minh hoạ GEX theo strike với Call Wall, Gamma Flip và Put Wall".into();
    }
    re(r#"<img [^>]*\balt="([^"]*)""#).captures(&l.fig).map_or_else(|| strip_plain(&l.title), |c| c[1].to_string())
}

/// The /hoc/ hub: one block per group, a tile per lesson with level and reading time.
pub fn hub() -> Page {
    let ls = all();
    let mut html = String::new();
    for (k, name, desc) in GROUPS {
        let tiles: String = ls
            .iter()
            .filter(|l| l.group == *k)
            .map(|l| {
                format!(
                    r#"<a class="lesson-tile" href="{u}"><b>{t}</b><span>{lead}</span><span class="lmeta">{meta}</span>{chev}</a>"#,
                    u = url(&l.slug),
                    t = l.title,
                    lead = l.lead,
                    meta = meta(l),
                    chev = svg("chev")
                )
            })
            .collect();
        if tiles.is_empty() {
            continue;
        }
        html += &format!(r#"<section class="lgroup"><h2>{name}</h2><p class="lgroup-d">{desc}</p><div class="learn-grid">{tiles}</div></section>"#);
    }
    let n = ls.len();
    let intro = format!(
        "{n} bài lý thuyết theo lộ trình: bối cảnh (Wyckoff), vị trí (profile), xác nhận (order flow), chế độ biến động (GEX). Bản đầy đủ có vận dụng, ví dụ trên chart thật và bài tập cho thành viên trong Wyckdelta Chart."
    );
    let parts: Vec<String> = ls
        .iter()
        .map(|l| {
            format!(
                r#"{{"@type":"Article","name":{t},"url":{u}}}"#,
                t = json_str(&strip_plain(&l.title)),
                u = json_str(&format!("{BASE}{}", url(&l.slug))),
            )
        })
        .collect();
    let hub_schema = format!(
        r#"{{"@type":"CollectionPage","name":{n},"description":{d},"inLanguage":"vi","url":"{BASE}/hoc/","hasPart":[{p}]}}"#,
        n = json_str("Thư viện kiến thức order flow, Wyckoff, Volume Profile, GEX"),
        d = json_str("Lý thuyết cơ bản về Wyckoff, Volume Profile, Market Profile, order flow, GEX và COT, viết lại dễ hiểu kèm nguồn gốc."),
        p = parts.join(","),
    );
    let mut pg = p("/hoc/", "hoc", "Thư viện kiến thức order flow, Wyckoff, Volume Profile, GEX", "Thư viện kiến thức",
        "Lý thuyết cơ bản về Wyckoff, Volume Profile, Market Profile, order flow, GEX và COT, viết lại dễ hiểu kèm nguồn gốc.",
        html)
        .intro(&intro)
        .kicker("Học")
        .no_data();
    pg.schemas = vec![hub_schema];
    pg
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r#"<lesson slug="x" group="gex" level="2">
<title>T</title><lead>L</lead>
<answer>A</answer>
<part name="ly-thuyet"><p>a b c</p><h3>H <b>one</b></h3><p>d</p><h3>Two</h3></part>
<evidence><has><li>E1</li></has><lacks><li>N1</li></lacks></evidence>
<limits><li>R1</li></limits>
<faq><fq>Q1</fq><fa>A1</fa><fq>Q2</fq><fa>A2</fa></faq>
<locked><li>K1</li></locked>
<sources><li><a href="https://e.x/a">S</a></li></sources>
</lesson>"#;

    #[test]
    fn parses_all_fields() {
        let l = parse(SRC, "t");
        assert_eq!((l.slug.as_str(), l.group.as_str(), l.level, l.minutes), ("x", "gex", 2, 1));
        assert!(l.theory.starts_with("<p>a b c</p>"));
        assert_eq!((l.answer.as_str(), l.has.as_str(), l.lacks.as_str()), ("A", "<li>E1</li>", "<li>N1</li>"));
        assert_eq!(l.faq, vec![("Q1".into(), "A1".into()), ("Q2".into(), "A2".into())]);
    }

    #[test]
    fn page_has_answer_toc_evidence_limits_faq_and_locked_list() {
        let h = body(&parse(SRC, "t"));
        for s in [
            r#"<div class="lans"><b>Trả lời nhanh</b><p>A</p>"#,
            r##"<li><a href="#ly-thuyet">Lý thuyết</a><ul><li><a href="#m1">H one</a></li><li><a href="#m2">Two</a></li></ul></li>"##,
            r#"<h3 id="m1">H <b>one</b></h3>"#,
            r#"id="bang-chung""#,
            "<li>E1</li>",
            "<li>N1</li>",
            r#"id="gioi-han"><h2>Giới hạn và rủi ro</h2><ul><li>R1</li>"#,
            r#"<ul class="llock"><li>K1</li></ul>"#,
            r#"<summary>Q2</summary><p>A2</p>"#,
            r#"id="nguon""#,
        ] {
            assert!(h.contains(s), "missing {s}");
        }
        // every table-of-contents link points at an id on the page
        for id in re(r##"href="#([a-z0-9-]+)""##).captures_iter(&h).map(|c| c[1].to_string()) {
            assert!(h.contains(&format!(r#"id="{id}""#)), "toc link #{id} has no target");
        }
    }

    #[test]
    #[should_panic(expected = "every <fq> needs its <fa>")]
    fn faq_question_without_answer_fails() {
        parse(&SRC.replace("<fq>Q2</fq><fa>A2</fa>", "<fq>Q2</fq><fq>Q3</fq><fa>A3</fa>"), "t");
    }

    #[test]
    #[should_panic(expected = "no match")]
    fn missing_evidence_fails() {
        parse(&SRC.replace("<evidence><has><li>E1</li></has><lacks><li>N1</li></lacks></evidence>", ""), "t");
    }

    #[test]
    #[should_panic(expected = "member-only part")]
    fn member_part_in_public_source_fails() {
        parse(&SRC.replace("<sources>", r#"<part name="vi-du"><p>x</p></part><sources>"#), "t");
    }

    #[test]
    #[should_panic(expected = "unknown group")]
    fn unknown_group_fails() {
        parse(&SRC.replace(r#"group="gex""#, r#"group="abc""#), "t");
    }

    #[test]
    #[should_panic(expected = "no match")]
    fn missing_theory_fails() {
        parse(&SRC.replace(r#"<part name="ly-thuyet"><p>a b c</p><h3>H <b>one</b></h3><p>d</p><h3>Two</h3></part>"#, ""), "t");
    }

    #[test]
    fn page_has_members_note_and_no_member_parts() {
        let h = body(&parse(SRC, "t"));
        assert!(h.contains("Bản đầy đủ cho thành viên trong Wyckdelta Chart") && h.contains(VIP_URL));
        assert!(!h.contains("quiz") && !h.contains("<figure"));
    }

    #[test]
    fn reading_minutes_rounds_up() {
        assert_eq!(reading_minutes(&"w ".repeat(WPM + 1)), 2);
        assert_eq!(reading_minutes("<p></p>"), 1);
    }

    #[test]
    fn wyckoff_and_footprint_include_interactive_tool_and_faq_schema() {
        let w = parse(&SRC.replace(r#"slug="x""#, r#"slug="wyckoff""#), "t");
        let wh = body(&w);
        assert!(wh.contains(r#"data-hoc-tool="pnf""#) && wh.contains(r##"href="#cong-cu""##));
        let f = parse(&SRC.replace(r#"slug="x""#, r#"slug="footprint""#), "t");
        assert!(body(&f).contains(r#"data-hoc-tool="possize""#));
        let sc = lesson_schemas(&w);
        assert_eq!(sc.len(), 2);
        assert!(sc[0].contains(r#""@type":"Article""#));
        assert!(sc[1].contains(r#""@type":"FAQPage""#) && sc[1].contains(r#""name":"Q1""#));
    }

    #[test]
    fn article_names_author_image_and_dates_that_the_page_shows() {
        let mut l = parse(SRC, "t");
        l.dates = Dates { published: "2026-12-07T10:13:54+07:00".into(), modified: "2027-01-01T23:02:01+07:00".into(), sha: String::new() };
        let a = &lesson_schemas(&l)[0];
        for want in [
            r#""author":{"@type":"Organization","@id":"https://wyckdelta.com/#org","name":"Wyckdelta","url":"https://wyckdelta.com/"}"#,
            r#""image":"https://wyckdelta.com/img/og/x.jpg""#,
            r#""datePublished":"2026-12-07T10:13:54+07:00""#,
            r#""dateModified":"2027-01-01T23:02:01+07:00""#,
        ] {
            assert!(a.contains(want), "{want} not in {a}");
        }
        let b = body(&l);
        assert!(b.contains(r#"data-en="7 December 2026">7/12/2026</time>"#) && b.contains(r#"data-en="1 January 2027">1/1/2027</time>"#));
        assert!(b.contains(r#"href="https://t.me/wyckdelta""#));
        // who made it and how, next to the title (owner 2027-01-02)
        let by = b.find(r#"<span>Wyckdelta biên soạn</span><a href="/ve-wyckdelta/#ab-bai">Cách làm bài</a>"#).expect("byline");
        assert!(by < b.find("Trả lời nhanh").unwrap());
        let about = include_str!("../../../scripts/site_src/ve-wyckdelta.html");
        assert!(about.contains(r#"id="ab-bai""#), "the byline points at a heading that is gone");
    }

    #[test]
    fn only_a_changed_text_gets_a_new_modified_date() {
        let first = dates_for(None, "a", "D1");
        assert_eq!((first.published.as_str(), first.modified.as_str()), ("D1", "D1"));
        assert_eq!(dates_for(Some(&first), "a", "D2"), first);
        let edited = dates_for(Some(&first), "b", "D2");
        assert_eq!((edited.published.as_str(), edited.modified.as_str()), ("D1", "D2"));
        let row = format!(r#"{{ "x-y": ["D1", "D2", "{}"] }}"#, edited.sha);
        assert_eq!(parse_dates(&row)["x-y"], edited);
    }

    #[test]
    fn iso_vn_matches_known_moments() {
        assert_eq!(iso_vn(0), "1970-01-01T07:00:00+07:00");
        assert_eq!(iso_vn(1_709_164_800), "2024-02-29T07:00:00+07:00");
        assert_eq!(iso_vn(1_798_736_400), "2027-01-01T00:00:00+07:00");
    }

}
