//! Builds every page of wyckdelta.com from one shell (Rust port of the old scripts/build_pages.py, same output byte
//! for byte).
//!
//! The site is split into sections with their own URLs, like the big finance portals: a top navigation with dropdowns
//! on PC, a left rail of sections (icon + label) that is a drawer on a phone, plus a bottom tab bar. Every section page
//! has a row of sub-page tabs under the header and a breadcrumb.
//!
//! Sources (edit these, then run this tool; the HTML under site/ is generated):
//!   scripts/site_src/cards.html     the data cards (one <section class="card" id=...> each), drawn by site/app.js
//!   scripts/site_src/home.html      the whole home page
//!   scripts/site_src/features.html  Wyckdelta Chart features
//!   scripts/site_src/hoc/<slug>.html  the knowledge library, one lesson per file (see hoc.rs)
//!   scripts/site_src/liqmap.html    the liquidation heatmap, drawn by site/liqmap.js
//!   scripts/site_src/final.html     closing call to action
//!   scripts/site_src/footer.html    footer
//!   this file                       navigation, page list, page text (articles)
//!
//!     cargo run --release --manifest-path tools/build-pages/Cargo.toml             # write the pages
//!     cargo run --release --manifest-path tools/build-pages/Cargo.toml -- --check  # exit 1 when a page differs
//!
//! Then run scripts/i18n_build.py so new Vietnamese text gets its English.

mod hoc;

use regex::Regex;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const BASE: &str = "https://wyckdelta.com";
/// Paid members: price list + contact on the Telegram channel (no trial, no Tailscale on the web)
const VIP: &str = "https://t.me/wyckdeltachart";

/// Safe JSON string literal for embedding inside `<script type="application/ld+json">`.
/// Escapes `<`, `>`, `&`, U+2028 and U+2029 so untrusted or dynamic text can never break out of `<script>`.
pub(crate) fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str(r#"\""#),
            '\\' => out.push_str(r#"\\"#),
            '\n' => out.push_str(r#"\n"#),
            '\r' => out.push_str(r#"\r"#),
            '\t' => out.push_str(r#"\t"#),
            '<' => out.push_str(r#"\u003c"#),
            '>' => out.push_str(r#"\u003e"#),
            '&' => out.push_str(r#"\u0026"#),
            '\u{2028}' => out.push_str(r#"\u2028"#),
            '\u{2029}' => out.push_str(r#"\u2029"#),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// ------------------------------------------------------------------ paths
static ROOT: OnceLock<PathBuf> = OnceLock::new();

fn root() -> &'static Path {
    ROOT.get().expect("root set in main")
}

fn site() -> PathBuf {
    root().join("site")
}

/// Text file read like Python's read_text: UTF-8 with universal newlines (\r\n and \r become \n).
fn read_text(p: &Path) -> String {
    let s = fs::read_to_string(p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
    s.replace("\r\n", "\n").replace('\r', "\n")
}

fn read(name: &str) -> String {
    read_text(&root().join("scripts").join("site_src").join(name))
}

/// First 8 hex digits of the SHA-1 of the files' bytes (cache-busting ?v=). Line endings do not count: a Windows
/// checkout with CRLF must give the same version as one with LF.
fn ver(files: &[&str]) -> String {
    let mut h = sha1_smol::Sha1::new();
    for f in files {
        let p = site().join(f);
        let mut b = fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        b.retain(|&c| c != b'\r');
        h.update(&b);
    }
    h.digest().to_string()[..8].to_string()
}

// ------------------------------------------------------------------ icons (24x24 stroke paths)
fn icon(name: &str) -> &'static str {
    match name {
        "home" => r#"<path d="M3 11l9-7 9 7v9a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z"/>"#,
        "market" => r#"<path d="M4 19V5M4 19h16M8 15l3-4 3 2 5-6"/>"#,
        "position" => r#"<path d="M5 20V10M11 20V4M17 20v-8M3 20h18"/>"#,
        "macro" => r#"<path d="M3 10l9-6 9 6M5 10v9M9.5 10v9M14.5 10v9M19 10v9M3 21h18"/>"#,
        "news" => r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M7 8h10M7 12h10M7 16h6"/>"#,
        "learn" => r#"<path d="M4 5a2 2 0 0 1 2-2h14v16H6a2 2 0 0 0-2 2zM20 19v2H6"/>"#,
        "chart" => r#"<rect x="3" y="4" width="18" height="14" rx="2"/><path d="M7 14l3-3 2 2 5-5M8 21h8"/>"#,
        "menu" => r#"<path d="M4 6h16M4 12h16M4 18h16"/>"#,
        "info" => r#"<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8h.01"/>"#,
        "search" => r#"<circle cx="11" cy="11" r="7"/><path d="M20 20l-4-4"/>"#,
        "chev" => r#"<path d="M9 6l6 6-6 6"/>"#,
        "down" => r#"<path d="M6 9l6 6 6-6"/>"#,
        _ => panic!("unknown icon {name}"),
    }
}

fn svg(name: &str) -> String {
    svg_c(name, "")
}

fn svg_c(name: &str, cls: &str) -> String {
    let c = if cls.is_empty() { String::new() } else { format!(r#" class="{cls}""#) };
    format!(r#"<svg{c} viewBox="0 0 24 24" aria-hidden="true">{}</svg>"#, icon(name))
}

// ------------------------------------------------------------------ navigation: section -> sub-pages
type Sub = (&'static str, &'static str, &'static str); // (label, url, short description for the section directory)
type Sec = (&'static str, &'static str, &'static str, &'static str, &'static [Sub]); // (key, label, url, icon, subs)

const NAV: &[Sec] = &[
    ("home", "Trang chủ", "/", "home", &[]),
    ("thi-truong", "Thị trường", "/thi-truong/", "market", &[
        ("Tổng quan", "/thi-truong/", "Sáu mã trên một màn hình"),
        ("Vàng", "/thi-truong/vang/", "COT, quỹ GLD, lợi suất thực"),
        ("S&P 500 · Nasdaq", "/thi-truong/chung-khoan-my/", "Vị thế quỹ lớn ES, NQ"),
        ("Dầu WTI", "/thi-truong/dau/", "COT, tồn kho EIA"),
        ("Crypto", "/thi-truong/crypto/", "Giá, tâm lý, vị thế CME"),
        ("Heatmap thanh lý", "/thi-truong/heatmap-thanh-ly/", "BTC, ETH, SOL: vùng thanh lý ước tính"),
    ]),
    ("vi-the", "Vị thế", "/vi-the/", "position", &[
        ("Tổng quan", "/vi-the/", "Ai đang nắm giữ gì"),
        ("Quỹ lớn (COT)", "/vi-the/cot/", "Vị thế ròng 52 tuần"),
        ("Ai mua, ai bán", "/vi-the/ai-mua-ai-ban/", "Quỹ, nhà sản xuất, ngân hàng"),
        ("Ai đang đông người", "/vi-the/dong-nguoi/", "COT Index 0–100"),
        ("Quỹ vàng GLD", "/vi-the/quy-vang-gld/", "Số tấn vàng quỹ đang giữ"),
    ]),
    ("vi-mo", "Vĩ mô", "/vi-mo/", "macro", &[
        ("Tổng quan", "/vi-mo/", "Lịch tin, lãi suất, dầu"),
        ("Lịch tin tuần", "/vi-mo/lich-tin/", "Tin USD theo giờ VN"),
        ("Lợi suất Mỹ", "/vi-mo/loi-suat/", "Đường cong trái phiếu"),
        ("Chỉ số vĩ mô Mỹ", "/vi-mo/chi-so/", "Lợi suất thực, EFFR"),
        ("Tồn kho dầu", "/vi-mo/ton-kho-dau/", "Báo cáo EIA thứ Tư"),
    ]),
    ("tin-tuc", "Tin tức", "/tin-tuc/", "news", &[
        ("Tin liên quan", "/tin-tuc/", "Mọi tin về các mã đang theo dõi"),
        ("Vàng", "/tin-tuc/vang/", "Tin vàng"),
        ("S&P · Nasdaq", "/tin-tuc/chung-khoan/", "Tin chứng khoán Mỹ"),
        ("Dầu", "/tin-tuc/dau/", "Tin dầu"),
        ("Crypto", "/tin-tuc/crypto/", "Tin tức crypto"),
        ("Fed & vĩ mô", "/tin-tuc/fed/", "Fed, lạm phát, việc làm"),
        ("Nguồn chính thức", "/tin-tuc/chinh-thuc/", "Fed, EIA, CFTC"),
    ]),
    ("hoc", "Học", "/hoc/", "learn", &[
        ("Thư viện kiến thức", "/hoc/", "10 bài theo lộ trình"),
        ("Wyckoff", "/hoc/wyckoff/", "Tích luỹ, phân phối, các pha"),
        ("Volume Profile", "/hoc/volume-profile/", "POC, Value Area"),
        ("Market Profile", "/hoc/market-profile/", "TPO, Initial Balance"),
        ("Footprint", "/hoc/footprint/", "Bid/ask tại từng mức giá"),
        ("GEX", "/hoc/gex/", "Gamma exposure, call / put wall"),
        ("Kết hợp", "/hoc/ket-hop/", "Ghép bốn phương pháp"),
    ]),
    ("wyckdelta-chart", "Wyckdelta Chart", "/wyckdelta-chart/", "chart", &[
        ("Tính năng", "/wyckdelta-chart/", "Order flow + GEX trên một biểu đồ"),
        ("Kết nối MT5 / Exness", "/cau-noi-mt5.html", "Lấy giá vàng, forex từ MT5 lên bản Free"),
        ("Hướng dẫn đăng nhập", "/huong-dan.html", "Thành viên VIP vào chart bằng email"),
        ("Mở Wyckdelta Chart", "/chart.html", "Chọn bản Free hoặc bản đầy đủ"),
        ("Mở bản Free", "https://fchart.wyckdelta.com/", "Crypto, mở ngay trên trình duyệt"),
    ]),
    ("ve-wyckdelta", "Về Wyckdelta", "/ve-wyckdelta/", "info", &[]),
];

/// Sections the PC header leaves out: they stay in the drawer, the search dialog and the footer.
const NOT_IN_TOPNAV: &[&str] = &["tin-tuc"];

const TABBAR: &[(&str, &str, &str)] = &[
    ("home", "Trang chủ", "home"),
    ("thi-truong", "Thị trường", "market"),
    ("wyckdelta-chart", "Chart", "chart"),
    ("hoc", "Học", "learn"),
];

/// (label, url, subs) of a section
fn section(key: &str) -> (&'static str, &'static str, &'static [Sub]) {
    let s = NAV.iter().find(|s| s.0 == key).unwrap_or_else(|| panic!("unknown section {key}"));
    (s.1, s.2, s.4)
}

fn sub_links(subs: &[Sub]) -> String {
    subs.iter().map(|(l, u, d)| format!(r#"<a href="{u}"><b>{l}</b><span>{d}</span></a>"#)).collect()
}

/// Desktop horizontal navigation with rich dropdown menus (replaces the cramped left icon rail on PC).
fn topnav(cat: &str) -> String {
    let mut out = String::new();
    for &(k, label, url, _icon, subs) in NAV.iter().filter(|s| !NOT_IN_TOPNAV.contains(&s.0)) {
        let on = if k == cat { r#" aria-current="true""# } else { "" };
        let dd = if subs.is_empty() { String::new() } else { format!(r#"<div class="tn-dd">{}</div>"#, sub_links(subs)) };
        out += &format!(
            r#"<div class="tn-item{}" data-cat="{k}"><a class="tn-a" href="{url}"{on}><span>{label}</span></a>{dd}</div>"#,
            if k == cat { " on" } else { "" },
        );
    }
    format!(r#"<nav class="topnav" aria-label="Điều hướng chính">{out}</nav>"#)
}

fn rail(cat: &str) -> String {
    let mut out = Vec::new();
    for (i, &(k, label, url, icon, subs)) in NAV.iter().enumerate() {
        let on = if k == cat { r#" aria-current="true""# } else { "" };
        let mut fly = String::new();
        if !subs.is_empty() {
            let up = if i >= 4 { " up" } else { "" }; // lower sections open upwards so long lists stay on screen
            fly = format!(
                r#"<button class="ri-tog" type="button" aria-expanded="{}" aria-label="Mở mục {label}">{}</button><div class="fly{up}"><p class="fly-h">{label}</p>{}</div>"#,
                k == cat,
                svg("down"),
                sub_links(subs)
            );
        }
        out.push(format!(
            r#"<div class="ri{}" data-cat="{k}"><a class="rl" href="{url}"{on}>{}<span>{label}</span></a>{fly}</div>"#,
            if k == cat { " open" } else { "" },
            svg(icon)
        ));
    }
    out.join("\n    ")
}

fn subnav(cat: &str, path: &str) -> String {
    let (label, _url, subs) = section(cat);
    if subs.is_empty() {
        return String::new();
    }
    let items: String = subs
        .iter()
        .map(|(l, u, _d)| {
            let cur = if *u == path { r#" aria-current="page""# } else { "" };
            format!(r#"<a href="{u}"{cur}>{l}</a>"#)
        })
        .collect();
    format!(r#"<nav class="subnav" aria-label="{label}"><div class="subnav-in">{items}</div></nav>"#)
}

fn crumbs(cat: &str, path: &str, title: &str) -> String {
    if cat == "home" || cat == LOST {
        return String::new();
    }
    let (label, url, _s) = section(cat);
    let mut parts = vec![r#"<a href="/">Trang chủ</a>"#.to_string()];
    if path != url {
        parts.push(format!(r#"<a href="{url}">{label}</a>"#));
        parts.push(format!(r#"<span aria-current="page">{title}</span>"#));
    } else {
        parts.push(format!(r#"<span aria-current="page">{label}</span>"#));
    }
    format!(
        r#"<nav class="crumbs" aria-label="Đường dẫn">{}</nav>"#,
        parts.join(r#"<span class="sep" aria-hidden="true">›</span>"#)
    )
}

// ------------------------------------------------------------------ building blocks
fn cards() -> &'static HashMap<String, String> {
    static C: OnceLock<HashMap<String, String>> = OnceLock::new();
    C.get_or_init(|| {
        let text = read("cards.html");
        let re = Regex::new(r#"(?s)(<section class="card[^"]*" id="([a-z-]+)".*?</section>)"#).unwrap();
        re.captures_iter(&text).map(|m| (m[2].to_string(), m[1].to_string())).collect()
    })
}

const COT_Q: &str = "Vị thế ròng 52 tuần của 6 mã. Thanh dưới mỗi thẻ là COT Index 26 tuần: hai đầu tô màu là vùng đã đông người. Bấm một mã để xem kịch bản.";
const COT_Q2: &str = "Vị thế ròng 52 tuần của 2 mã. Thanh dưới mỗi thẻ là COT Index 26 tuần: hai đầu tô màu là vùng đã đông người. Bấm một mã để xem kịch bản.";
const COT_Q1: &str = "Vị thế ròng 52 tuần. Thanh dưới thẻ là COT Index 26 tuần: hai đầu tô màu là vùng đã đông người.";

#[derive(Default, Clone, Copy)]
struct CardOpt {
    full: bool,
    open_cal: bool,
    one: bool,
    two: bool,
}

fn card_with(cid: &str, o: CardOpt) -> String {
    let mut h = cards().get(cid).unwrap_or_else(|| panic!("no card {cid} in cards.html")).clone();
    if o.one || o.two {
        // a page about one / two markets: the COT card shows only those
        assert!(h.contains(COT_Q), "COT card text changed: update COT_Q");
        h = h.replace(COT_Q, if o.one { COT_Q1 } else { COT_Q2 });
    }
    if o.full {
        h = h.replacen(r#"class="card"#, r#"class="card full"#, 1);
    }
    if o.open_cal {
        h = h.replace(r#"<details class="full" id="cal-full">"#, r#"<details class="full" id="cal-full" open>"#);
    }
    h
}

fn card(cid: &str) -> String {
    card_with(cid, CardOpt::default())
}

fn full(cid: &str) -> String {
    card_with(cid, CardOpt { full: true, ..Default::default() })
}

fn grid(items: &[String]) -> String {
    format!("<div class=\"grid\">\n{}\n</div>", items.join("\n"))
}

fn article_k(title: &str, body: &str, kicker: &str) -> String {
    format!("<section class=\"article\"><span class=\"kicker\">{kicker}</span><h2>{title}</h2>\n{body}\n</section>")
}

fn article(title: &str, body: &str) -> String {
    article_k(title, body, "Cách đọc chuyên sâu")
}

fn related(links: &[(&str, &str, &str)]) -> String {
    let a: String = links
        .iter()
        .map(|(t, u, d)| format!(r#"<a class="rel" href="{u}"><b>{t}</b><span>{d}</span>{}</a>"#, svg("chev")))
        .collect();
    format!(r#"<section class="related"><h2>Xem thêm</h2><div class="rel-grid">{a}</div></section>"#)
}

fn ul(items: &[&str]) -> String {
    format!("<ul>{}</ul>", items.iter().map(|x| format!("<li>{x}</li>")).collect::<String>())
}

const DISCLAIMER: &str = r#"<p class="note">Nội dung mang tính giáo dục, không phải lời khuyên đầu tư hay khuyến nghị mua bán.</p>"#;

// ------------------------------------------------------------------ deep-dive text per page
fn watch(assets: &str) -> String {
    let (title, items): (&str, &[&str]) = match assets {
        "GC" => ("Điều cần theo dõi với Vàng", &[
            "<b>Lợi suất thực 10 năm</b> (TIPS): vàng không trả lãi, nên lợi suất thực giảm thường hỗ trợ vàng, tăng thường gây áp lực.",
            "<b>Đồng USD</b>: vàng định giá bằng USD; USD mạnh lên thường làm vàng đắt hơn với người mua ngoài Mỹ.",
            "<b>Dòng tiền quỹ ETF</b> (GLD): số tấn quỹ giữ tăng nghĩa là nhà đầu tư đang rót tiền vào vàng.",
            "<b>Vị thế quỹ lớn (COT)</b>: COT Index gần 100 nghĩa là phía mua đã đông, dễ rung lắc khi có tin xấu.",
            "<b>Tin đỏ USD</b>: CPI, NFP, quyết định lãi suất Fed thường làm vàng biến động mạnh trong vài phút đầu.",
        ]),
        "ES NQ" => ("Điều cần theo dõi với S&P 500 và Nasdaq", &[
            "<b>Lãi suất và lợi suất</b>: lợi suất dài hạn tăng nhanh thường gây áp lực lên cổ phiếu tăng trưởng, Nasdaq nhạy hơn S&P 500.",
            "<b>Tin lạm phát và việc làm</b>: CPI, PCE, NFP làm thay đổi kỳ vọng lãi suất của Fed.",
            "<b>Vị thế quỹ lớn (COT)</b>: COT của ES, NQ gồm cả vị thế phòng hộ của quỹ, nên đọc cùng xu hướng giá, không đọc riêng.",
            "<b>Mùa báo cáo lợi nhuận</b> của các công ty lớn nhóm công nghệ chi phối Nasdaq 100.",
        ]),
        "CL" => ("Điều cần theo dõi với Dầu WTI", &[
            "<b>Tồn kho dầu thô EIA</b> (thứ Tư, 21:30 hoặc 22:30 giờ VN tuỳ mùa): giảm thường được đọc là cầu mạnh; số liệu API tối thứ Ba đi trước.",
            "<b>Xăng và dầu chưng cất</b>: tồn kho sản phẩm cho biết nhu cầu tiêu dùng cuối cùng.",
            "<b>Quyết định sản lượng của OPEC+</b> và tin địa chính trị ở vùng sản xuất.",
            "<b>Quỹ đầu cơ (Managed Money)</b>: vị thế ròng đổi chiều nhanh thường đi cùng các nhịp giá mạnh.",
        ]),
        "BTC ETH" => ("Điều cần theo dõi với Crypto", &[
            "<b>Chỉ số Sợ hãi &amp; Tham lam</b>: ở hai đầu (dưới 25, trên 75) tâm lý đã cực đoan.",
            "<b>Vị thế trên CME</b>: COT của Bitcoin, Ether trên CME phản ánh quỹ và tổ chức, không phải toàn bộ thị trường crypto.",
            "<b>Lãi suất và đồng USD</b>: crypto thường nhạy với thay đổi kỳ vọng lãi suất của Fed như cổ phiếu công nghệ.",
            "<b>Crypto giao dịch 24/7</b>: biến động lớn hay xảy ra cuối tuần khi thanh khoản mỏng.",
        ]),
        _ => panic!("no WATCH text for {assets}"),
    };
    article_k(title, &(ul(items) + DISCLAIMER), "Bối cảnh")
}

fn art(key: &str) -> String {
    let (title, items): (&str, &[&str]) = match key {
        "cot" => ("Đọc báo cáo COT thế nào", &[
            "CFTC công bố hai kỳ mỗi tuần: <b>thứ Tư</b> ra số chốt thứ Hai, <b>thứ Sáu</b> ra số chốt thứ Tư (rạng sáng hôm sau giờ VN), nên luôn trễ khoảng hai ngày.",
            "<b>Non-commercial</b> (quỹ đầu cơ lớn) thường đi theo xu hướng; <b>Commercial</b> (nhà sản xuất, người phòng hộ) thường đi ngược giá.",
            "<b>COT Index</b> = vị trí của vị thế ròng hiện tại trong biên thấp nhất–cao nhất 26 tuần (hoặc 3 năm): 0 là thấp nhất, 100 là cao nhất.",
            "Vị thế ở vùng cực đoan không phải tín hiệu vào lệnh; nó cho biết phía nào đã đông người và dễ bị ép khi giá đi ngược.",
        ]),
        "flows" => ("Ba nhóm trên sàn hàng hoá", &[
            "<b>Quỹ đầu cơ (Managed Money)</b>: CTA, quỹ phòng hộ; thường mua khi giá tăng và bán khi giá giảm.",
            "<b>Nhà sản xuất, thương nhân (Producer/Merchant)</b>: mỏ vàng, nhà lọc dầu, nhà buôn; bán khống để khoá giá bán, nên vị thế ròng thường âm.",
            "<b>Ngân hàng (Swap Dealer)</b>: đứng giữa để làm hợp đồng hoán đổi cho khách, rồi phòng hộ trên sàn.",
            "Đáng chú ý nhất là khi quỹ đầu cơ đổi chiều nhanh trong vài tuần liên tiếp.",
        ]),
        "crowd" => ("Vì sao vùng đông người dễ đảo chiều", &[
            "Khi gần như mọi quỹ đã mua, còn rất ít người mua mới để đẩy giá đi tiếp.",
            "Một tin xấu có thể khiến nhiều quỹ cùng chốt lời một lúc, làm giá giảm nhanh hơn bình thường.",
            "Chấm vàng (26 tuần) cho biết bối cảnh gần; vòng tròn (3 năm) cho biết bối cảnh dài. Cả hai cùng ở một đầu thì vùng cực đoan rõ hơn.",
            "Vị thế có thể ở vùng cực đoan nhiều tuần liền khi xu hướng mạnh; dùng nó để quản lý rủi ro, không để đoán đỉnh đáy.",
        ]),
        "gld" => ("Quỹ vàng GLD nói gì", &[
            "Mỗi cổ phiếu GLD được bảo chứng bằng vàng vật chất trong kho, nên số tấn quỹ giữ đi theo dòng tiền vào / ra.",
            "Số tấn tăng nhiều phiên liên tiếp: nhà đầu tư phương Tây đang mua vàng qua quỹ.",
            "Dòng tiền quỹ thường đi cùng xu hướng giá, không báo trước giá. Ngân hàng trung ương và nhu cầu châu Á không nằm trong con số này.",
        ]),
        "calendar" => ("Tin nào làm thị trường chạy mạnh", &[
            "<b>Bảng lương phi nông nghiệp (NFP)</b>: thứ Sáu đầu tháng, 19:30 hoặc 20:30 giờ VN tuỳ giờ mùa hè / mùa đông ở Mỹ.",
            "<b>CPI</b>: giữa tháng, cùng giờ NFP; lạm phát cao hơn dự báo thường đẩy lợi suất và USD lên.",
            "<b>Quyết định lãi suất Fed (FOMC)</b>: 8 lần một năm, khoảng 01:00–02:00 sáng giờ VN, kèm họp báo 30 phút sau.",
            "Chấm đỏ là tin ảnh hưởng cao: giá có thể giật mạnh và chênh lệch giá mua / bán giãn ra trong vài phút đầu.",
        ]),
        "curve" => ("Đọc đường cong lợi suất", &[
            "Bình thường đường cong <b>dốc lên</b>: cho vay càng lâu đòi lãi càng cao.",
            "<b>Đảo ngược</b> (kỳ hạn ngắn cao hơn kỳ hạn dài) cho thấy thị trường chờ Fed hạ lãi suất; trong lịch sử thường đi trước suy thoái.",
            "Chênh <b>10 năm − 2 năm</b> và <b>10 năm − 3 tháng</b> là hai thước đo hay dùng nhất.",
            "Đường cong dốc lên trở lại sau một thời gian dài đảo ngược cũng là lúc cần chú ý.",
        ]),
        "macro" => ("Các chỉ số vĩ mô ở đây", &[
            "<b>Lợi suất danh nghĩa 10 năm</b>: chi phí vay dài hạn của chính phủ Mỹ.",
            "<b>Lợi suất thực 10 năm</b> (TIPS): lợi suất sau khi trừ lạm phát kỳ vọng, chỉ số quan trọng nhất với vàng.",
            "<b>Lạm phát kỳ vọng (breakeven)</b> = lợi suất danh nghĩa − lợi suất thực.",
            "<b>EFFR</b>: lãi suất qua đêm thực tế giữa các ngân hàng, bám sát biên lãi suất Fed đặt ra.",
        ]),
        "eia" => ("Đọc báo cáo tồn kho EIA", &[
            "EIA công bố thứ Tư (21:30 giờ VN khi Mỹ vào giờ mùa hè, 22:30 khi giờ mùa đông) cho tuần kết thúc thứ Sáu trước đó.",
            "So sánh với dự báo của thị trường quan trọng hơn con số tuyệt đối.",
            "Tồn kho dầu thô ở Cushing (điểm giao WTI) ảnh hưởng trực tiếp tới giá hợp đồng WTI.",
            "Tồn kho xăng giảm vào mùa lái xe (hè ở Mỹ) là chuyện thường; cần so với cùng kỳ năm trước.",
        ]),
        "crypto" => ("Đọc trang crypto", &[
            "Giá là giá tham khảo tổng hợp từ nhiều sàn, cập nhật mỗi 30 phút, không dùng để đặt lệnh.",
            "Chỉ số Sợ hãi &amp; Tham lam gộp biến động, khối lượng, mạng xã hội và tỷ trọng Bitcoin thành một con số 0–100.",
            "Vị thế COT của Bitcoin, Ether lấy từ hợp đồng tương lai trên CME.",
        ]),
        "liqmap" => ("Đọc heatmap thanh lý thế nào", &[
            "Người dùng đòn bẩy bị sàn đóng vị thế khi giá đi ngược tới một mức nhất định. <b>Short</b> bị thanh lý ở phía trên giá, <b>long</b> ở phía dưới.",
            "Ô càng <b>sáng (vàng)</b> thì càng nhiều vị thế ước tính có thể bị thanh lý ở vùng giá đó; ô tối là ít. Độ sáng so với ô lớn nhất đang hiện, nên đổi coin, thời gian, vùng giá hay đòn bẩy thì thang màu cũng đổi.",
            "Giá chạy qua vùng nào thì vùng đó biến mất ngay từ nến đó. Dải kéo dài tới mép phải là vùng giá chưa chạm tới.",
            "Trên máy tính, cột bên phải là phần còn lại lúc này: đỏ là short, xanh là long.",
            "Vùng sáng cho biết nơi có thể có nhiều lệnh đóng bắt buộc nếu giá tới đó. Nó không cho biết giá có tới đó hay không.",
        ]),
        "liqmap-cach-tinh" => ("Cách tính và giới hạn", &[
            "Trình duyệt của bạn lấy nến và <b>Open Interest</b> công khai của Binance và Bybit; Wyckdelta không nhận hay lưu dữ liệu này.",
            "Mỗi khi Open Interest tăng, phần tăng được coi là vị thế mới mở trong biên giá của nến đó, chia đều cho các mức đòn bẩy đang chọn, rồi suy ra giá thanh lý với ký quỹ duy trì 0,5%.",
            "Open Interest giảm thì các vị thế cũ giảm theo cùng tỷ lệ.",
            "Không sàn nào công bố đòn bẩy và giá vào của từng người, nên mọi heatmap thanh lý đều là ước tính. Số USDT chỉ nên dùng để so các vùng với nhau.",
            "Chúng tôi đã đối chiếu 30 ngày với thanh lý thật của BTC, ETH và SOL: giá chạy qua các vùng này thường đi cùng nhiều thanh lý hơn, nhưng phần lớn là do giá chạy mạnh. Đừng dùng riêng công cụ này để vào lệnh.",
            "Trang chỉ lấy 30 ngày Open Interest gần nhất, nên ở mục 30 ngày phần đầu bên trái còn ít vị thế.",
        ]),
        _ => panic!("no ART text for {key}"),
    };
    article(title, &(ul(items) + DISCLAIMER))
}

// ------------------------------------------------------------------ the page list
/// What site/img/og.jpg (and og-en.jpg) shows; the four hand-written pages carry the same text.
const OG_ALT: &str = "Wyckdelta Chart: heatmap sổ lệnh và các lệnh lớn trên một biểu đồ";

#[derive(Clone)]
struct Page {
    path: String,
    cat: &'static str,
    title: String,
    h1: String,
    desc: String,
    body: String,
    intro: String,
    kicker: &'static str,
    data: bool,
    ticker: bool,
    note: bool,
    hero: bool,
    fold: bool,
    assets: &'static str,
    news: &'static str,
    fin: bool,
    schemas: Vec<String>,
    /// og:image, 1200 x 630 (tools/og-images/build.mjs). The English twin takes the same name with -en.
    og_img: String,
    og_alt: String,
}

fn p(path: &str, cat: &'static str, title: &str, h1: &str, desc: &str, body: String) -> Page {
    Page {
        path: path.into(),
        cat,
        title: title.into(),
        h1: h1.into(),
        desc: desc.into(),
        body,
        intro: String::new(),
        kicker: "",
        data: true,
        ticker: false,
        note: false,
        hero: false,
        fold: false,
        assets: "",
        news: "",
        // Closing call-to-action block only on the product page: the top bar already carries "Thành viên VIP" on
        // every page, and the same sign-up block closing every data page is a stock template
        // tell (Hallmark checklist). The footer keeps the risk disclaimer on every page.
        fin: cat == "wyckdelta-chart",
        schemas: Vec::new(),
        og_img: "/img/og.jpg".into(),
        og_alt: OG_ALT.into(),
    }
}

impl Page {
    fn intro(mut self, s: &str) -> Self {
        self.intro = s.into();
        self
    }
    fn kicker(mut self, s: &'static str) -> Self {
        self.kicker = s;
        self
    }
    fn no_data(mut self) -> Self {
        self.data = false;
        self
    }
    fn fold(mut self) -> Self {
        self.fold = true;
        self
    }
}

/// Quote + chart at the top of a one-market page, as every large finance portal does. TradingView Symbol Overview
/// embed (licensed, free data only: https://www.tradingview.com/widget-docs/markets/ lists OANDA / FOREX.com CFDs and
/// Binance, not CME), so the page shows spot / CFD prices and says they are not the CME futures. Symbols: app.js
/// QUOTE_SYMS.
fn quote_src(assets: &str) -> &'static str {
    match assets {
        "GC" => "Vàng giao ngay XAU/USD (OANDA)",
        "ES NQ" => "CFD chỉ số S&P 500 và Nasdaq 100 (FOREX.com)",
        "CL" => "Dầu WTI (TVC:USOIL, cùng mã với dải giá trên cùng)",
        "BTC ETH" => "Giá giao ngay BTC/USDT và ETH/USDT trên Binance",
        _ => panic!("no QUOTE_SRC for {assets}"),
    }
}

fn quote_card(assets: &str) -> String {
    format!(
        "<section class=\"card full quote\" id=\"quote\">\n  <div class=\"card-head\"><h3>Giá và biểu đồ</h3><span class=\"badge\">TradingView</span></div>\n  <div class=\"tv-quote\" id=\"tv-quote\" data-i18n-skip translate=\"no\"></div>\n  <p class=\"note\">{}, qua widget TradingView. Đây là giá tham khảo, không phải giá hợp đồng tương lai CME mà báo cáo COT bên dưới dùng; hai giá lệch nhau theo chênh lệch cơ sở (basis).</p>\n</section>",
        quote_src(assets)
    )
}

/// Forecast / previous for every currency: TradingView Economic Calendar (licensed embed, app.js renderEvents). Our
/// own calendar card above it shows release times only, from the US agencies' official schedules.
const EVENTS_CARD: &str = "<section class=\"card full\" id=\"events\">\n  <div class=\"card-head\"><h3>Dự báo và số trước</h3><span class=\"badge\">TradingView</span></div>\n  <p class=\"q\">Tin quan trọng và trung bình của Mỹ, châu Âu, Anh, Nhật, Trung Quốc, Úc, Canada, Thuỵ Sĩ.</p>\n  <div class=\"tv-events\" id=\"tv-events\" data-i18n-skip translate=\"no\"></div>\n  <p class=\"note\">Qua widget lịch kinh tế của TradingView, giờ theo múi giờ của máy bạn.</p>\n</section>";

fn news_url(topics: &str) -> &'static str {
    match topics {
        "GC" => "/tin-tuc/vang/",
        "ES NQ" => "/tin-tuc/chung-khoan/",
        "CL" => "/tin-tuc/dau/",
        "CRYPTO" => "/tin-tuc/crypto/",
        _ => "/tin-tuc/",
    }
}

fn asset_page(path: &str, title: &str, h1: &str, intro: &str, assets: &'static str, news: &'static str, extra: Vec<String>) -> Page {
    let rel = [
        ("Vị thế quỹ lớn", "/vi-the/cot/", "Cả 6 mã"),
        ("Lịch tin tuần", "/vi-mo/lich-tin/", "Tin USD giờ VN"),
        ("Tin tức", news_url(news), "Tin của mã này"),
    ];
    let mut items = vec![quote_card(assets)];
    items.extend(extra);
    let mut pg = p(path, "thi-truong", title, h1, intro, grid(&items) + &watch(assets) + &related(&rel))
        .intro(intro)
        .kicker("Thị trường");
    pg.assets = assets;
    pg.news = news;
    pg
}

fn news_page(path: &str, title: &str, h1: &str, intro: &str, topics: &'static str) -> Page {
    let mut pg = p(path, "tin-tuc", title, h1, intro, grid(&[full("news")])).intro(intro).kicker("Tin tức");
    pg.news = topics;
    pg
}

fn pages() -> Vec<Page> {
    let one = CardOpt { full: true, one: true, ..Default::default() };
    let two = CardOpt { full: true, two: true, ..Default::default() };
    let mut home = p(
        "/",
        "home",
        "Wyckdelta · Order flow + GEX, nhịp thị trường mỗi ngày",
        "Nhìn xuyên dòng tiền thật và tường giá dealer, ngay trên một biểu đồ",
        "Wyckdelta Chart: footprint, heatmap sổ lệnh, iceberg và các mức GEX trên một biểu đồ cho Vàng, ES, NQ, crypto. Kèm nhịp thị trường miễn phí: COT, tồn kho dầu, vĩ mô, lịch kinh tế, tin tức.",
        String::new(),
    );
    home.hero = true;

    let mut thi_truong = p(
        "/thi-truong/",
        "thi-truong",
        "Thị trường hôm nay",
        "Thị trường hôm nay",
        "Sáu mã trên một màn hình: vị thế quỹ lớn, kịch bản, crypto và vùng đông người.",
        grid(&[full("cot"), full("vn-gold"), card("crypto"), card("crowd")]) + telegram_line(),
    )
    .intro("Sáu mã trên một màn hình. Bấm một mã để xem kịch bản, hoặc mở trang riêng của mã ở thanh mục phía trên.")
    .kicker("Thị trường")
    .fold();
    thi_truong.ticker = true;

    let lesson_pages = hoc::pages();

    let mut v = vec![
        home,
        // ---- Thị trường
        thi_truong,
        asset_page("/thi-truong/vang/", "Vàng (GC) hôm nay", "Vàng · GC",
            "Quỹ lớn, quỹ vàng GLD, ba nhóm trên sàn và vĩ mô tác động lên vàng, trên một trang.",
            "GC", "GC", vec![full("vn-gold"), card_with("cot", one), full("gld"), card("flows"), card("macro")]),
        asset_page("/thi-truong/chung-khoan-my/", "S&P 500 và Nasdaq 100 hôm nay", "S&P 500 · Nasdaq 100",
            "Vị thế quỹ lớn trên hợp đồng ES, NQ, lợi suất Mỹ và lịch tin trong tuần.",
            "ES NQ", "ES NQ", vec![card_with("cot", two), card("loi-suat"), card("macro"), full("calendar")]),
        asset_page("/thi-truong/dau/", "Dầu WTI (CL) hôm nay", "Dầu WTI · CL",
            "Quỹ lớn, ba nhóm trên sàn và tồn kho dầu Mỹ của EIA.",
            "CL", "CL", vec![card_with("cot", one), card("flows"), card("eia")]),
        asset_page("/thi-truong/crypto/", "Crypto hôm nay", "Crypto · BTC, ETH",
            "Giá, chỉ số Sợ hãi & Tham lam và vị thế quỹ lớn trên hợp đồng Bitcoin, Ether của CME.",
            "BTC ETH", "CRYPTO", vec![full("crypto"), card_with("cot", two)]),
        p("/thi-truong/heatmap-thanh-ly/", "thi-truong", "Heatmap thanh lý crypto (ước tính): BTC, ETH, SOL", "Heatmap thanh lý crypto",
            "Vùng giá mà vị thế đòn bẩy BTC, ETH, SOL, XRP, BNB, DOGE có thể bị thanh lý, ước tính từ Open Interest của Binance và Bybit. Miễn phí, cập nhật mỗi phút.",
            read("liqmap.html").trim_end().to_string() + "\n<div class=\"lq-arts\">" + &art("liqmap") + &art("liqmap-cach-tinh") + "</div>"
                + &related(&[("Crypto", "/thi-truong/crypto/", "Giá, tâm lý, vị thế CME"), ("Tin tức crypto", "/tin-tuc/crypto/", "Tin mới nhất"),
                             ("Wyckdelta Chart bản Free", "https://fchart.wyckdelta.com/", "Biểu đồ crypto ngay trên trình duyệt")]))
            .intro("Vùng giá mà vị thế đòn bẩy có thể bị thanh lý, ước tính từ Open Interest của Binance và Bybit. Miễn phí, cập nhật mỗi phút.").no_data(),
        // ---- Vị thế
        p("/vi-the/", "vi-the", "Vị thế quỹ lớn", "Vị thế: ai đang nắm giữ gì",
            "Báo cáo COT của CFTC, ba nhóm trên sàn hàng hoá và quỹ vàng GLD.",
            grid(&[full("cot"), card("crowd"), card("flows"), full("gld")]))
            .intro("Báo cáo COT của CFTC, ba nhóm trên sàn hàng hoá và quỹ vàng GLD.").kicker("Vị thế").fold(),
        p("/vi-the/cot/", "vi-the", "Quỹ lớn đang nghiêng về đâu (COT)", "Vị thế quỹ lớn (COT)",
            "Vị thế ròng 52 tuần và COT Index của Vàng, S&P 500, Nasdaq, Dầu, Bitcoin, Ether.",
            grid(&[full("cot")]) + "<!-- cot-weekly -->" + &art("cot") + &related(&[("Ai đang đông người", "/vi-the/dong-nguoi/", "Sáu mã trên thang 0–100"),
                                                          ("Bài học: báo cáo COT", "/hoc/cot/", "Kiến thức nền")]))
            .intro("Vị thế ròng 52 tuần của 6 mã, kèm COT Index và kịch bản để quan sát.").kicker("Vị thế"),
        p("/vi-the/ai-mua-ai-ban/", "vi-the", "Ai đang mua, ai đang bán (Vàng, Dầu)", "Ba nhóm trên sàn Vàng và Dầu",
            "Quỹ đầu cơ, nhà sản xuất và ngân hàng trên sàn Vàng và Dầu, theo báo cáo Disaggregated của CFTC.",
            grid(&[full("flows")]) + &art("flows") + &related(&[("Quỹ lớn (COT)", "/vi-the/cot/", "Cả 6 mã"),
                                                              ("Vàng", "/thi-truong/vang/", "Trang riêng của Vàng"),
                                                              ("Dầu WTI", "/thi-truong/dau/", "Trang riêng của Dầu")]))
            .intro("Vị thế ròng của từng nhóm trên sàn Vàng và Dầu, theo từng báo cáo.").kicker("Vị thế"),
        p("/vi-the/dong-nguoi/", "vi-the", "Ai đang đông người (COT Index)", "COT Index của 6 mã",
            "COT Index 26 tuần và 3 năm của 6 mã trên một thang 0–100.",
            grid(&[full("crowd")]) + &art("crowd") + &related(&[("Quỹ lớn (COT)", "/vi-the/cot/", "Chi tiết từng mã")]))
            .intro("COT Index của 6 mã trên một thang 0–100. Ở hai đầu là vùng dễ đảo chiều.").kicker("Vị thế"),
        p("/vi-the/quy-vang-gld/", "vi-the", "Quỹ vàng SPDR (GLD) mua hay bán", "Dòng tiền quỹ vàng GLD",
            "Số tấn vàng quỹ ETF vàng lớn nhất thế giới đang giữ, thay đổi mỗi phiên, 6 tháng.",
            grid(&[full("gld")]) + &art("gld") + &related(&[("Vàng", "/thi-truong/vang/", "Mọi số liệu về vàng"),
                                                          ("Chỉ số vĩ mô Mỹ", "/vi-mo/chi-so/", "Lợi suất thực")]))
            .intro("Thước đo dòng tiền đầu tư vào vàng qua quỹ ETF.").kicker("Vị thế"),
        // ---- Vĩ mô
        p("/vi-mo/", "vi-mo", "Vĩ mô Mỹ hôm nay", "Vĩ mô Mỹ",
            "Lịch tin tuần theo giờ VN, đường cong lợi suất, lợi suất thực, EFFR và tồn kho dầu.",
            grid(&[card("calendar"), card("macro"), full("cbnews"), card("loi-suat"), card("eia")]))
            .intro("Lịch tin tuần theo giờ VN, đường cong lợi suất, lợi suất thực, EFFR và tồn kho dầu.").kicker("Vĩ mô").fold(),
        p("/vi-mo/lich-tin/", "vi-mo", "Lịch tin kinh tế tuần này (giờ VN)", "Lịch tin kinh tế tuần này",
            "Lịch tin USD trong tuần theo giờ Việt Nam: NFP, CPI, Fed, theo lịch công bố chính thức; dự báo và số trước của mọi đồng tiền ở bảng bên dưới.",
            grid(&[card_with("calendar", CardOpt { full: true, open_cal: true, ..Default::default() }), EVENTS_CARD.to_string()])
                + &art("calendar")
                + &related(&[("Tin Fed & vĩ mô", "/tin-tuc/fed/", "Tin mới nhất"), ("Chỉ số vĩ mô Mỹ", "/vi-mo/chi-so/", "Lợi suất, EFFR")]))
            .intro("Tin USD trong tuần, giờ Việt Nam, theo lịch công bố chính thức; kèm bảng dự báo và số trước.").kicker("Vĩ mô"),
        p("/vi-mo/loi-suat/", "vi-mo", "Đường cong lợi suất Mỹ", "Lợi suất trái phiếu Mỹ",
            "Lợi suất trái phiếu chính phủ Mỹ theo kỳ hạn: hôm nay, 1 tháng trước, đầu năm.",
            grid(&[full("loi-suat")]) + &art("curve") + &related(&[("Chỉ số vĩ mô Mỹ", "/vi-mo/chi-so/", "Lợi suất thực, EFFR")]))
            .intro("Hôm nay so với 1 tháng trước và đầu năm.").kicker("Vĩ mô"),
        p("/vi-mo/chi-so/", "vi-mo", "Chỉ số vĩ mô Mỹ", "Chỉ số vĩ mô Mỹ",
            "Lợi suất danh nghĩa, lợi suất thực, lạm phát kỳ vọng và EFFR, kèm tác động thường gặp lên từng tài sản.",
            grid(&[full("macro")]) + &art("macro") + &related(&[("Lợi suất Mỹ", "/vi-mo/loi-suat/", "Cả đường cong"),
                                                              ("Vàng", "/thi-truong/vang/", "Lợi suất thực và vàng")]))
            .intro("So với khoảng 1 tháng trước, kèm tác động thường gặp lên từng tài sản.").kicker("Vĩ mô"),
        p("/vi-mo/ton-kho-dau/", "vi-mo", "Tồn kho dầu Mỹ (EIA) tuần này", "Báo cáo tồn kho dầu EIA",
            "Dầu thô, xăng, dầu chưng cất và Cushing theo báo cáo EIA hằng tuần.",
            grid(&[full("eia")]) + &art("eia") + &related(&[("Dầu WTI", "/thi-truong/dau/", "Mọi số liệu về dầu"),
                                                          ("Tin dầu", "/tin-tuc/dau/", "Tin mới nhất")]))
            .intro("Báo cáo EIA hằng tuần, thứ Tư 21:30 hoặc 22:30 giờ VN tuỳ mùa.").kicker("Vĩ mô"),
        // ---- Tin tức
        news_page("/tin-tuc/", "Tin thị trường", "Tin tức", "Tin về Vàng, chứng khoán Mỹ, dầu, crypto, Fed. Chỉ hiện tiêu đề và link về bài gốc.", ""),
        news_page("/tin-tuc/vang/", "Tin vàng", "Tin vàng", "Tin mới nhất về vàng từ các trang tin tài chính.", "GC"),
        news_page("/tin-tuc/chung-khoan/", "Tin chứng khoán Mỹ", "Tin S&P 500 · Nasdaq", "Tin mới nhất về chứng khoán Mỹ.", "ES NQ"),
        news_page("/tin-tuc/dau/", "Tin dầu", "Tin dầu", "Tin mới nhất về dầu, OPEC, tồn kho.", "CL"),
        news_page("/tin-tuc/crypto/", "Tin tức crypto", "Tin tức crypto", "Tin mới nhất về Bitcoin, Ether và thị trường crypto.", "CRYPTO"),
        news_page("/tin-tuc/fed/", "Tin Fed và vĩ mô", "Tin Fed & vĩ mô", "Tin về Fed, lạm phát, việc làm, tăng trưởng.", "FED MACRO"),
        news_page("/tin-tuc/chinh-thuc/", "Tin từ nguồn chính thức", "Nguồn chính thức", "Thông cáo từ Federal Reserve, EIA, CFTC.", "official"),
        // ---- Học
        hoc::hub(),
        // ---- Wyckdelta Chart
        p("/wyckdelta-chart/", "wyckdelta-chart", "Wyckdelta Chart · Order flow + GEX trên một biểu đồ",
            "Xem ai đang giữ giá, ngay trên chart",
            "Footprint, heatmap sổ lệnh, iceberg và các mức GEX trên một biểu đồ cho Vàng, ES, NQ, crypto.",
            read("features.html"))
            .intro("wyckdelta.com là trang giới thiệu; biểu đồ chạy trong Wyckdelta Chart (bản Free và bản Thành viên VIP). Mọi ảnh dưới đây chụp với dữ liệu Vàng thật, phiên Mỹ ngày 11/11.")
            .kicker("Tính năng").no_data(),
        // ---- Về Wyckdelta
        p("/ve-wyckdelta/", "ve-wyckdelta", "Về Wyckdelta: cách đọc thị trường, cách kiểm chứng và những điều không làm",
            "Về Wyckdelta",
            "Wyckdelta đọc thị trường bằng Wyckoff, Volume Profile, order flow và GEX; kiểm mỗi khẳng định bằng nguồn gốc và số liệu; không bán tín hiệu, không hứa lợi nhuận.",
            read("ve-wyckdelta.html").trim_end().to_string())
            .intro("Wyckdelta làm phần mềm biểu đồ order flow và thư viện học đi kèm. Trang này nói rõ cách nhìn thị trường, cách kiểm một khẳng định, và những điều Wyckdelta không làm.").no_data(),
    ];
    // lesson pages right after the /hoc/ hub (page and sitemap order)
    let at = v.iter().position(|p| p.path == "/hoc/").unwrap() + 1;
    v.splice(at..at, lesson_pages);
    v
}

// ------------------------------------------------------------------ page shell
/// Right column on PC (>= 1280px, sticky): what a trader checks every day. Filled by app.js from the data files and
/// the clock; below 1280px it follows the main column and its first two boxes are repeated at the top (#topstrip).
fn right_rail(p: &Page) -> String {
    let news_box = if p.cat == "tin-tuc" {
        String::new()
    } else {
        format!(
            r#"<section class="rr"><h2>Tin mới</h2><div id="rr-news"></div><a class="rr-more" href="{}">Xem tất cả tin →</a></section>"#,
            news_url(p.news)
        )
    };
    let vn_box = if p.path == "/thi-truong/vang/" {
        ""
    } else {
        r#"<section class="rr"><h2>Vàng SJC và tỷ giá</h2><div id="rr-vn"></div><a class="rr-more" href="/thi-truong/vang/">Vàng trong nước so với thế giới →</a></section>"#
    };
    format!(
        r#"<aside class="rrail" aria-label="Nhịp hôm nay">
  <section class="rr"><h2>Phiên giao dịch <span class="rr-clock num" id="rr-clock"></span></h2><div id="rr-sess"></div>
    <p class="rr-note">Giờ Việt Nam, tự đổi theo giờ mùa hè / mùa đông ở Mỹ và châu Âu. Chưa tính ngày lễ và giờ nghỉ trưa.</p></section>
  <section class="rr"><h2>Tin đỏ USD sắp ra</h2><div id="rr-next"></div><a class="rr-more" href="/vi-mo/lich-tin/">Cả lịch tuần →</a></section>
  <section class="rr"><h2>Fed họp lần tới</h2><div id="rr-fomc"></div></section>
  {vn_box}
  {news_box}
  <section class="rr rr-cta"><h2>Wyckdelta Chart</h2><p>Footprint, heatmap sổ lệnh và các mức GEX trên một biểu đồ, cho Vàng, ES, NQ, crypto.</p>
    <a class="btn green" href="https://fchart.wyckdelta.com/">Mở bản Free</a>
    <a class="btn gold" href="{VIP}" target="_blank" rel="noopener">Thành viên VIP</a></section>
</aside>"#
    )
}

struct Ver {
    css: String,
    js: String,
    i18n: String,
    assist: String,
    hoc_tools: String,
    liq_js: String,
    liq_css: String,
    guide: String,
}

/// Author / publisher of an article, complete on the page itself: a bare @id would point at the home page's block.
fn org_ref() -> String {
    format!(r#"{{"@type":"Organization","@id":"{BASE}/#org","name":"Wyckdelta","url":"{BASE}/"}}"#)
}

/// The one invitation to the daily channel (owner 2027-01-02): end of every lesson and of /thi-truong/.
fn telegram_line() -> &'static str {
    r#"<p class="tg-line">Muốn đọc lại phiên vừa qua? <a href="https://t.me/wyckdelta" target="_blank" rel="noopener">Nhận bản tin phiên Á / Âu / Mỹ trên Telegram</a>, miễn phí.</p>"#
}

/// JSON-LD structured data for search engines (public information only; never includes prices, internal feeds, or VIP data).
fn json_ld(p: &Page, title_tag: &str, url: &str) -> String {
    let mut graph: Vec<String> = Vec::new();
    let org = format!(
        r#"{{"@type":"Organization","@id":"{BASE}/#org","name":"Wyckdelta","url":"{BASE}/","logo":"{BASE}/img/icon-180.png","sameAs":["https://t.me/wyckdelta","https://www.facebook.com/profile.php?id=61596278051545","https://www.youtube.com/@wyckdelta","https://www.tiktok.com/@wyckdelta","https://discord.gg/BqzHXYZCG8"]}}"#
    );
    if p.cat == "home" {
        graph.push(org);
        graph.push(format!(
            r#"{{"@type":"WebSite","@id":"{BASE}/#website","url":"{BASE}/","name":"Wyckdelta","description":{d},"inLanguage":"vi","publisher":{{"@id":"{BASE}/#org"}},"potentialAction":{{"@type":"SearchAction","target":"{BASE}/tin-tuc/?q={{search_term_string}}","query-input":"required name=search_term_string"}}}}"#,
            d = json_str(&hoc::strip_plain(&p.desc)),
        ));
    } else {
        let (sec_label, sec_url, _) = section(p.cat);
        let mut items = vec![format!(
            r#"{{"@type":"ListItem","position":1,"name":"Trang chủ","item":"{BASE}/"}}"#
        )];
        if p.path != sec_url {
            items.push(format!(
                r#"{{"@type":"ListItem","position":2,"name":{n},"item":{u}}}"#,
                n = json_str(sec_label),
                u = json_str(&format!("{BASE}{sec_url}")),
            ));
            items.push(format!(
                r#"{{"@type":"ListItem","position":3,"name":{n},"item":{u}}}"#,
                n = json_str(&hoc::strip_plain(&p.h1)),
                u = json_str(url),
            ));
        } else {
            items.push(format!(
                r#"{{"@type":"ListItem","position":2,"name":{n},"item":{u}}}"#,
                n = json_str(sec_label),
                u = json_str(url),
            ));
        }
        graph.push(format!(
            r#"{{"@type":"BreadcrumbList","itemListElement":[{}]}}"#,
            items.join(",")
        ));
    }
    if p.path == "/wyckdelta-chart/" {
        // RULES.md section 6: wyckdelta.com does not list prices or subscription packages (no Offer/price here).
        graph.push(format!(
            r#"{{"@type":"SoftwareApplication","name":"Wyckdelta Chart","applicationCategory":"FinanceApplication","operatingSystem":"Web, Windows","url":"{BASE}/wyckdelta-chart/","description":{d},"inLanguage":"vi","publisher":{{"@id":"{BASE}/#org"}}}}"#,
            d = json_str(&hoc::strip_plain(&p.desc)),
        ));
    } else if !p.schemas.is_empty() {
        graph.extend(p.schemas.iter().cloned());
    } else if p.cat != "home" {
        graph.push(format!(
            r#"{{"@type":"WebPage","name":{n},"description":{d},"url":{u},"inLanguage":"vi","isPartOf":{{"@id":"{BASE}/#website"}}}}"#,
            n = json_str(&hoc::strip_plain(title_tag)),
            d = json_str(&hoc::strip_plain(&p.desc)),
            u = json_str(url),
        ));
    }
    format!(
        r#"<script type="application/ld+json">{{"@context":"https://schema.org","@graph":[{}]}}</script>"#,
        graph.join(",")
    )
}

/// Machine-readable public index (llmstxt.org). Strictly public URLs and descriptions already on wyckdelta.com.
fn llms_txt(pg: &[Page]) -> String {
    let mut out = String::from(
        "# Wyckdelta\n\n\
> Trang giới thiệu, hướng dẫn sử dụng, thư viện kiến thức nền tảng (Wyckoff, Volume Profile, Market Profile, Footprint, Delta / CVD, GEX, COT) và nhịp thị trường miễn phí cho Vàng, S&P 500, Nasdaq 100, Dầu WTI và Crypto.\n\
> Nội dung trên wyckdelta.com chỉ mang tính giáo dục và cung cấp thông tin, không phải lời khuyên đầu tư hay tín hiệu giao dịch.\n\n\
## Biểu đồ Wyckdelta Chart\n\
- [Tính năng Wyckdelta Chart](https://wyckdelta.com/wyckdelta-chart/): Giới thiệu phần mềm biểu đồ order flow, Volume Profile, Market Profile và các mức GEX.\n\
- [Wyckdelta Chart bản Free (Crypto)](https://fchart.wyckdelta.com/): Biểu đồ crypto miễn phí chạy trực tiếp trên trình duyệt.\n\
- [Chọn bản Free hoặc Thành viên VIP](https://wyckdelta.com/chart.html): Đường dẫn mở bản Free hoặc bản đầy đủ cho Thành viên VIP.\n\
- [Về Wyckdelta](https://wyckdelta.com/ve-wyckdelta/): Wyckdelta là gì, nguồn số liệu công khai và cách kiểm chứng.\n\
- [Hướng dẫn đăng nhập](https://wyckdelta.com/huong-dan.html): Hướng dẫn cho Thành viên VIP đăng nhập bằng email.\n\
- [Quyền riêng tư](https://wyckdelta.com/rieng-tu.html): Chính sách quyền riêng tư và lưu trữ dữ liệu.\n\n\
## Thư viện kiến thức (/hoc/)\n",
    );
    for p in pg.iter().filter(|p| p.cat == "hoc") {
        out.push_str(&format!(
            "- [{}]({BASE}{}): {}\n",
            hoc::strip_plain(&p.title),
            p.path,
            hoc::strip_plain(&p.desc)
        ));
    }
    out.push_str("\n## Nhịp thị trường, vị thế và vĩ mô (miễn phí)\n");
    for p in pg.iter().filter(|p| matches!(p.cat, "thi-truong" | "vi-the" | "vi-mo" | "tin-tuc")) {
        out.push_str(&format!(
            "- [{}]({BASE}{}): {}\n",
            hoc::strip_plain(&p.title),
            p.path,
            hoc::strip_plain(&p.desc)
        ));
    }
    out
}

/// The parts every page shares: built once here, used by page() and written into the four hand-written pages.
struct Shell {
    header: String,
    side: String,
    tabbar: String,
    footer: String,
}

fn shell(cat: &str) -> Shell {
    let tabs: String = TABBAR
        .iter()
        .map(|&(k, l, i)| {
            format!(
                r#"<a href="{}"{}>{}{l}</a>"#,
                section(k).1,
                if k == cat { r#" aria-current="true""# } else { "" },
                svg(i)
            )
        })
        .collect();
    let (menu, search, topnav, rail) = (svg("menu"), svg("search"), topnav(cat), rail(cat));
    let header = format!(
        r##"<header class="topbar" id="top">
  <div class="topbar-in">
    <button class="iconbtn ghost" id="menu" type="button" aria-label="Menu" aria-controls="side" aria-expanded="false" title="Menu">
      {menu}
    </button>
    <a class="logo" href="/" aria-label="Wyckdelta, trang chủ"><img src="/img/logo.png" alt="" width="32" height="32">Wyckdelta</a>
    {topnav}
    <div class="tools">
      <button class="iconbtn" id="gs-open" type="button" aria-label="Tìm kiếm" aria-haspopup="dialog" aria-keyshortcuts="Control+K" title="Tìm kiếm (Ctrl + K)">{search}</button>
      <div class="langsw" data-lang-switch role="group" aria-label="Ngôn ngữ / Language"><button type="button" data-l="VI">VI</button><button type="button" data-l="EN">EN</button></div>
      <button class="iconbtn" id="theme" type="button" aria-label="Đổi giao diện sáng / tối" title="Đổi giao diện sáng / tối">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M12 3v18" /><path d="M12 3a9 9 0 0 1 0 18" fill="currentColor"/></svg>
      </button>
      <a class="btn sm" href="{VIP}" target="_blank" rel="noopener"><span class="vip-w">Thành viên </span>VIP</a>
    </div>
  </div>
  <dialog class="gdlg" id="gdlg" aria-label="Tìm kiếm">
    <form class="gsearch" id="gsearch" role="search" action="/tin-tuc/" method="get">
      {search}
      <input id="gq" name="q" type="search" placeholder="Tìm trang, bài học, tin (CPI, Fed)" autocomplete="off" aria-label="Tìm trang, bài học, tin" aria-controls="gs-list">
      <button class="gs-x" type="button" id="gs-close">Đóng</button>
    </form>
    <div class="gs-list" id="gs-list"></div>
  </dialog>
</header>"##
    );
    let side = format!(
        r##"<aside class="side" id="side" aria-label="Điều hướng">
  <nav class="rail">
    {rail}
  </nav>
  <div class="side-foot">
    <div class="langsw side-lang" data-lang-switch role="group" aria-label="Ngôn ngữ / Language"><button type="button" data-l="VI">VI</button><button type="button" data-l="EN">EN</button></div>
    <a class="btn gold" href="{VIP}" target="_blank" rel="noopener">Thành viên VIP</a>
    <p>Công cụ phân tích dữ liệu, không phải lời khuyên đầu tư.</p>
  </div>
</aside>"##
    );
    let tabbar = format!(
        r##"<nav class="tabbar" aria-label="Mục chính">
  {tabs}
  <button type="button" id="tab-more" aria-controls="side">{menu}Thêm</button>
</nav>"##
    );
    let footer = read("footer.html").trim_end().replace(r#"src="img/"#, r#"src="/img/"#).replace(r##"href="#top""##, r#"href="/""#);
    Shell { header, side, tabbar, footer }
}

/// hreflang pair: every public page has an English twin under /en/ (written by scripts/i18n_build.py).
fn hreflang(path: &str) -> String {
    format!(
        "<link rel=\"alternate\" hreflang=\"vi\" href=\"{BASE}{path}\">\n<link rel=\"alternate\" hreflang=\"en\" href=\"{BASE}/en{path}\">\n<link rel=\"alternate\" hreflang=\"x-default\" href=\"{BASE}{path}\">"
    )
}

/// The four hand-written pages: (file, section). build() keeps their header, drawer, tab bar, footer, hreflang and
/// ?v= stamps the same as on the generated pages; everything else in them is written by hand.
const HAND: &[(&str, &str)] = &[
    ("cau-noi-mt5.html", "wyckdelta-chart"),
    ("huong-dan.html", "wyckdelta-chart"),
    ("chart.html", "wyckdelta-chart"),
    ("rieng-tu.html", "ve-wyckdelta"),
];

/// Replaces the first `open` .. `close` block (both included).
fn swap(html: &str, open: &str, close: &str, new: &str, file: &str) -> String {
    let a = html.find(open).unwrap_or_else(|| panic!("{file}: no {open}"));
    let b = a + html[a..].find(close).unwrap_or_else(|| panic!("{file}: no {close}")) + close.len();
    format!("{}{new}{}", &html[..a], &html[b..])
}

fn hand_page(file: &str, cat: &str, v: &Ver, html: &str) -> String {
    let (crlf, sh) = (html.contains("\r\n"), shell(cat));
    let mut h = html.replace("\r\n", "\n");
    h = swap(&h, "<header class=\"topbar\"", "</header>", &sh.header, file);
    h = swap(&h, "<aside class=\"side\"", "</aside>", &sh.side, file);
    h = swap(&h, "<nav class=\"tabbar\"", "</nav>", &sh.tabbar, file);
    h = swap(&h, "<footer class=\"foot\"", "</footer>", &sh.footer, file);
    let tail = "hreflang=\"x-default\" href=\"";
    h = swap(&h, "<link rel=\"alternate\" hreflang=\"vi\"", tail, hreflang(&format!("/{file}")).split_inclusive(tail).next().unwrap(), file);
    for (name, ver) in [("app.css", &v.css), ("guide.css", &v.guide), ("i18n.js", &v.i18n), ("assist.js", &v.assist), ("app.js", &v.js)] {
        let re = Regex::new(&format!(r"/{}\?v=[0-9a-f]+", regex::escape(name))).unwrap();
        h = re.replace_all(&h, format!("/{name}?v={ver}").as_str()).into_owned();
    }
    if crlf { h.replace('\n', "\r\n") } else { h }
}

/// What a visitor sees at an address that does not exist. GitHub Pages serves site/404.html, with status 404, at any
/// depth: every link and file address in it starts with "/". It is not in sitemap.xml, pages.json or llms.txt.
const LOST: &str = "404";

fn lost_page() -> Page {
    let body = format!(
        r#"<p><button class="btn gold" id="lost-search" type="button">{}Tìm trên trang</button></p>
<section class="related"><h2>Bạn có thể đang tìm</h2><div class="rel-grid">{}</div></section>
<script>
document.getElementById("lost-search").onclick = () => document.getElementById("gs-open").click();
// under /en/ the links of this one file go to the English pages: once now (app.js reads the menu for the search), once for the footer
if (/^\/en(\/|$)/.test(location.pathname)) {{
  const en = () => {{ for (const a of document.querySelectorAll('a[href^="/"]:not([href^="/en/"])')) a.setAttribute("href", "/en" + a.getAttribute("href")); }};
  en();
  addEventListener("DOMContentLoaded", en);
}}
</script>"#,
        svg("search"),
        [
            ("Thư viện kiến thức", "/hoc/", "Wyckoff, Volume Profile, footprint, GEX"),
            ("Thị trường hôm nay", "/thi-truong/", "Vàng, S&amp;P 500, Nasdaq, dầu"),
            ("Mở Wyckdelta Chart bản Free", "https://fchart.wyckdelta.com/", "Chạy ngay trên trình duyệt"),
        ]
        .iter()
        .map(|(t, u, d)| format!(r#"<a class="rel" href="{u}"><b>{t}</b><span>{d}</span>{}</a>"#, svg("chev")))
        .collect::<String>()
    );
    p("/404.html", LOST, "Không tìm thấy trang này", "Không tìm thấy trang này", "Địa chỉ này không có trên wyckdelta.com.", body)
        .intro("Địa chỉ có thể gõ nhầm, hoặc trang đã đổi chỗ.")
        .no_data()
}

fn page(p: &Page, v: &Ver) -> String {
    let (path, cat) = (p.path.as_str(), p.cat);
    let url = format!("{BASE}{path}");
    let title_tag = if p.title.contains("Wyckdelta") { p.title.clone() } else { format!("{} · Wyckdelta", p.title) };
    let mut body_attrs = format!(r#" data-cat="{cat}""#);
    if p.fold {
        body_attrs += r#" data-fold="1""#;
    }
    if !p.assets.is_empty() {
        body_attrs += &format!(r#" data-assets="{}""#, p.assets);
    }
    if !p.news.is_empty() {
        body_attrs += &format!(r#" data-news="{}""#, p.news);
    }
    let head_title = p.h1.as_str();
    let crumb = crumbs(cat, path, head_title);
    let pill = if p.data { r#"<span class="pill" id="updated">Đang tải dữ liệu…</span>"# } else { "" };
    let intro = if p.intro.is_empty() { String::new() } else { format!("<p>{}</p>", p.intro) };
    // The kicker repeats the breadcrumb's section name ("Vĩ mô" over "Trang chủ › Vĩ mô › ..."): show it only where
    // there is no breadcrumb (home), so headings do not all carry a small label line above them.
    let kicker = if p.kicker.is_empty() || !crumb.is_empty() { String::new() } else { format!(r#"<span class="kicker">{}</span>"#, p.kicker) };
    let desc = &p.desc;
    let (v_css, v_js, v_i18n, v_assist, v_hoc_tools) = (&v.css, &v.js, &v.i18n, &v.assist, &v.hoc_tools);
    let lost = cat == LOST;
    let ld_json = if lost { String::new() } else { json_ld(p, &title_tag, &url) };
    let canonical = if lost { String::new() } else { format!("<link rel=\"canonical\" href=\"{url}\">\n") };
    let robots = if lost { "noindex" } else { "max-image-preview:large" };
    let hoc_tools_tag = if p.body.contains("data-hoc-tool=") {
        format!("\n<script type=\"module\" src=\"/hoc-tools.js?v={v_hoc_tools}\"></script>")
    } else {
        String::new()
    };
    let (liq_css_tag, liq_js_tag) = if p.body.contains("data-liqmap") {
        (format!("\n<link rel=\"stylesheet\" href=\"/liqmap.css?v={}\">", v.liq_css), format!("\n<script type=\"module\" src=\"/liqmap.js?v={}\"></script>", v.liq_js))
    } else {
        (String::new(), String::new())
    };
    let sh = shell(cat);
    let (header, side, tabbar) = (&sh.header, &sh.side, &sh.tabbar);
    let alternates = hreflang(path);
    let (og_img, og_alt) = (&p.og_img, &p.og_alt);
    let mut parts: Vec<String> = vec![format!(
        r##"<!doctype html>
<html lang="vi">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<title>{title_tag}</title>
<meta name="description" content="{desc}">
<meta name="theme-color" content="#09090b">
<meta property="og:type" content="website">
<meta property="og:url" content="{url}">
{canonical}{alternates}
<meta property="og:site_name" content="Wyckdelta">
<meta property="og:title" content="{title_tag}">
<meta property="og:description" content="{desc}">
<meta name="robots" content="{robots}">
<meta property="og:image" content="{BASE}{og_img}">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta property="og:image:alt" content="{og_alt}">
<meta name="twitter:card" content="summary_large_image">
<link rel="manifest" href="/manifest.webmanifest">
{ld_json}
<script src="/i18n.js?v={v_i18n}"></script>
<script src="/assist.js?v={v_assist}" defer></script>
<script>try {{ if (localStorage.getItem("gt-theme") === "light") document.documentElement.dataset.theme = "light"; }} catch (e) {{}}</script>
<link rel="icon" href="/favicon.ico" sizes="any">
<link rel="icon" href="/img/favicon-16.svg" type="image/svg+xml">
<link rel="icon" href="/img/favicon-32.png" sizes="32x32" type="image/png">
<link rel="apple-touch-icon" href="/img/icon-180.png">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link rel="stylesheet" href="/app.css?v={v_css}">{liq_css_tag}
</head>
<body{body_attrs}>
<!-- generated by tools/build-pages: edit scripts/site_src/ or tools/build-pages/src/main.rs, not this file -->
<a class="skip" href="#nhip">Tới nội dung chính</a>
{header}

{side}
<div class="scrim" id="scrim" hidden></div>
{tabbar}

<div class="shell">"##
    )];
    if p.note {
        parts.push(
            r#"<div class="site-note" role="note">
  <div class="wrap">
    <p>wyckdelta.com là trang giới thiệu và hướng dẫn. Biểu đồ nằm trong <b>Wyckdelta Chart</b>: bản Free (crypto, mở ngay trên trình duyệt) và bản đầy đủ cho Thành viên VIP (chart.wyckdelta.com, đăng nhập bằng email).</p>
    <div class="sn-cases">
      <div class="sn-case"><span>Chưa cài gì</span><a href="https://fchart.wyckdelta.com/">Mở bản Free</a></div>
      <div class="sn-case"><span>Đã là Thành viên VIP</span><a class="pri" href="/chart.html">Mở Wyckdelta Chart</a></div>
      <div class="sn-case"><span>Chưa là Thành viên VIP</span><a href="https://t.me/wyckdeltachart" target="_blank" rel="noopener">Thành viên VIP</a></div>
      <div class="sn-case"><span>Tài khoản hết hạn</span><a href="https://t.me/wyckdelta_vip_bot" target="_blank" rel="noopener">Gia hạn qua bot</a></div>
    </div>
  </div>
</div>"#
                .to_string(),
        );
    }
    if cat != "home" && cat != LOST {
        parts.push(subnav(cat, path));
    }
    if p.hero {
        // the home page is home.html alone: its own sections, no title block, data grid or right column
        parts.push(format!("<main id=\"nhip\" tabindex=\"-1\">\n{}\n</main>", read("home.html").trim_end()));
    }
    if p.ticker {
        parts.push(
            r#"<div class="wrap ticker-wrap">
  <div class="ticker" id="ticker" data-i18n-skip translate="no"></div>
  <a class="ticker-src" href="https://www.tradingview.com/" target="_blank" rel="noopener nofollow">Giá vàng giao ngay và chỉ số: TradingView, trễ theo quy định của sàn</a>
</div>"#
                .to_string(),
        );
    }
    let topstrip = if p.data { r#"<div class="topstrip" id="topstrip"></div>"# } else { "" };
    let body = if p.data {
        format!(r#"<div class="layout"><div class="main-col">{}</div>{}</div>"#, p.body, right_rail(p))
    } else {
        p.body.clone()
    };
    if !p.hero {
        parts.push(format!(
            r#"<main class="wrap" id="nhip" tabindex="-1">
  {crumb}
  <div class="page-head">
    <div>
      {kicker}
      <h1>{head_title}</h1>
      {intro}
    </div>
    {pill}
  </div>
{topstrip}
{body}"#
        ));
        if p.fin {
            parts.push(read("final.html").trim_end().replace(r#"src="img/"#, r#"src="/img/"#).replace(r#"href="huong-dan.html""#, r#"href="/huong-dan.html""#));
        }
        parts.push("</main>\n".to_string());
    }
    parts.push(sh.footer);
    parts.push(format!(
        r#"</div>

<script type="module" src="/app.js?v={v_js}"></script>{hoc_tools_tag}{liq_js_tag}
<!-- Cloudflare Web Analytics --><script type='module' src='https://static.cloudflareinsights.com/beacon.min.js' data-cf-beacon='{{"token": "5df5afcbbd9046bf8af0256168f49f57"}}'></script><!-- End Cloudflare Web Analytics -->
</body>
</html>
"#
    ));
    let html = parts.into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n");
    // features.html carries relative image paths
    html.replace(r#"src="img/"#, r#"src="/img/"#)
}

fn out_path(path: &str) -> PathBuf {
    if path == "/" {
        site().join("index.html")
    } else {
        site().join(format!("{}/index.html", path.trim_matches('/')))
    }
}

/// Search dialog index: [title, url, section] of every page that is not already in the navigation.
fn pages_json(pg: &[Page]) -> String {
    let nav: Vec<&str> = NAV.iter().flat_map(|s| s.4.iter().map(|x| x.1).chain([s.2])).collect();
    let rows: Vec<String> = pg
        .iter()
        .filter(|p| !nav.contains(&p.path.as_str()))
        .map(|p| format!("[{},{},{}]", json_str(&hoc::strip_plain(&p.h1)), json_str(&p.path), json_str(p.cat)))
        .collect();
    format!("[\n{}\n]\n", rows.join(",\n"))
}

/// (file, content) in build order: every page, the shared parts of the hand-written pages, then sitemap.xml, robots.txt and llms.txt.
fn build() -> Vec<(PathBuf, String)> {
    let v = Ver {
        css: ver(&["app.css"]),
        js: ver(&["app.js", "charts.js"]),
        i18n: ver(&["i18n.js"]),
        assist: ver(&["assist.js"]),
        hoc_tools: ver(&["hoc-tools.js"]),
        liq_js: ver(&["liqmap.js"]),
        liq_css: ver(&["liqmap.css"]),
        guide: ver(&["guide.css"]),
    };
    let pg = pages();
    let mut out: Vec<(PathBuf, String)> = pg.iter().map(|p| (out_path(&p.path), page(p, &v))).collect();
    // robots.txt, sitemap.xml and llms.txt for the public pages
    let mut urls: Vec<String> = pg.iter().map(|p| format!("{BASE}{}", p.path)).collect();
    for (f, cat) in HAND {
        urls.push(format!("{BASE}/{f}"));
        let file = site().join(f);
        // raw read: read_text turns CRLF into LF and these files keep the line endings they were written with
        let old = fs::read_to_string(&file).unwrap_or_else(|e| panic!("read {f}: {e}"));
        out.push((file, hand_page(f, cat, &v, &old)));
    }
    let en: Vec<String> = urls.iter().map(|u| u.replacen(BASE, &format!("{BASE}/en"), 1)).collect();
    urls.extend(en);
    out.push((root().join("scripts").join("site_src").join(hoc::DATES_FILE), hoc::dates_json()));
    out.push((site().join("pages.json"), pages_json(&pg)));
    let sm = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{}</urlset>\n",
        urls.iter().map(|u| format!("  <url><loc>{u}</loc></url>\n")).collect::<String>()
    );
    out.push((site().join("sitemap.xml"), sm));
    out.push((site().join("404.html"), page(&lost_page(), &v)));
    out.push((site().join("robots.txt"), format!("User-agent: *\nAllow: /\nSitemap: {BASE}/sitemap.xml\n")));
    out.push((site().join("llms.txt"), llms_txt(&pg)));
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let check = args.iter().any(|a| a == "--check");
    let root = match args.iter().position(|a| a == "--root") {
        Some(i) => PathBuf::from(args.get(i + 1).expect("--root needs a folder")),
        None => Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(".."),
    };
    let root = root.canonicalize().unwrap_or(root);
    ROOT.set(root.clone()).unwrap();
    let files = build();
    let mut bad = Vec::new();
    for (f, html) in &files {
        let old = if f.exists() { Some(read_text(f)) } else { None };
        if old.is_some_and(|o| o == html.replace("\r\n", "\n")) {
            continue;
        }
        if check {
            bad.push(f.strip_prefix(&root).unwrap_or(f).display().to_string());
        } else {
            fs::create_dir_all(f.parent().unwrap()).expect("create page folder");
            fs::write(f, html.as_bytes()).unwrap_or_else(|e| panic!("write {}: {e}", f.display()));
        }
    }
    if check && !bad.is_empty() {
        println!("out of date (run cargo run --release --manifest-path tools/build-pages/Cargo.toml):");
        for b in &bad {
            println!("  {b}");
        }
        std::process::exit(1);
    }
    println!("{} pages{}", files.len(), if check { " up to date" } else { " written" });
    let mut pages = Vec::new();
    html_files(&site(), &mut pages);
    let pages: Vec<(String, String)> =
        pages.iter().map(|p| (p.strip_prefix(&root).unwrap_or(p).display().to_string(), read_text(p))).collect();
    let problems = dom_guard_problems(&read_text(&site().join("i18n.js")), &pages);
    if !problems.is_empty() {
        println!("DOM null guard (site/i18n.js DOM_NULL_GUARD) not in effect, pages would print \"null\":");
        for p in &problems {
            println!("  {p}");
        }
        std::process::exit(1);
    }
}

fn html_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display())).flatten() {
        let p = e.path();
        if p.is_dir() {
            html_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "html") {
            out.push(p);
        }
    }
}

/// DOM append / replaceChildren print null as the text "null". site/i18n.js drops null children for the whole page
/// (DOM_NULL_GUARD); it works only if it is there and runs before app.js, so every page that loads /app.js must load
/// /i18n.js earlier in the HTML.
fn dom_guard_problems(i18n_js: &str, pages: &[(String, String)]) -> Vec<String> {
    let mut out = Vec::new();
    if !i18n_js.contains("DOM_NULL_GUARD") {
        out.push("site/i18n.js: DOM_NULL_GUARD block missing".to_string());
    }
    for (name, html) in pages {
        if let Some(app) = html.find("src=\"/app.js") {
            match html.find("src=\"/i18n.js") {
                Some(i) if i < app => {}
                Some(_) => out.push(format!("{name}: loads /i18n.js after /app.js")),
                None => out.push(format!("{name}: loads /app.js without /i18n.js")),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{dom_guard_problems, json_ld, json_str, llms_txt, p};

    fn page(s: &str) -> Vec<(String, String)> {
        vec![("p.html".to_string(), s.to_string())]
    }

    #[test]
    fn guard_and_order_ok() {
        let p = page(r#"<script src="/i18n.js?v=1"></script><script type="module" src="/app.js?v=2"></script>"#);
        assert!(dom_guard_problems("// DOM_NULL_GUARD", &p).is_empty());
    }

    #[test]
    fn missing_guard_fails() {
        assert_eq!(dom_guard_problems("(() => {})()", &[]).len(), 1);
    }

    #[test]
    fn app_before_i18n_or_without_it_fails() {
        let late = page(r#"<script type="module" src="/app.js"></script><script src="/i18n.js"></script>"#);
        assert_eq!(dom_guard_problems("DOM_NULL_GUARD", &late).len(), 1);
        let none = page(r#"<script type="module" src="/app.js"></script>"#);
        assert_eq!(dom_guard_problems("DOM_NULL_GUARD", &none).len(), 1);
    }

    #[test]
    fn page_without_app_is_fine() {
        assert!(dom_guard_problems("DOM_NULL_GUARD", &page("<p>static</p>")).is_empty());
    }

    #[test]
    fn json_str_escapes_script_breakout() {
        let s = json_str("a</script>&\"b\"\n");
        assert!(!s.contains("</script>") && !s.contains('<') && !s.contains('&'));
        assert!(s.contains(r#"\u003c/script\u003e"#) && s.contains(r#"\""#));
    }

    #[test]
    fn json_ld_emits_expected_types_without_prices() {
        let home = p("/", "home", "Wyckdelta", "Home", "Desc", String::new());
        let h_ld = json_ld(&home, "Wyckdelta", "https://wyckdelta.com/");
        assert!(h_ld.contains(r#""@type":"Organization""#) && h_ld.contains(r#""@type":"WebSite""#) && h_ld.contains(r#""@type":"SearchAction""#));

        let chart = p("/wyckdelta-chart/", "wyckdelta-chart", "Wyckdelta Chart", "Chart", "Desc", String::new());
        let c_ld = json_ld(&chart, "Wyckdelta Chart", "https://wyckdelta.com/wyckdelta-chart/");
        assert!(c_ld.contains(r#""@type":"SoftwareApplication""#) && c_ld.contains(r#""@type":"BreadcrumbList""#));
        assert!(!c_ld.contains(r#""Offer""#) && !c_ld.contains(r#""price""#));
    }

    #[test]
    fn lost_page_works_at_any_depth() {
        let site = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site");
        let html = std::fs::read_to_string(site.join("404.html")).unwrap(); // --check keeps it equal to lost_page()
        for attr in ["href=\"", "src=\"", "action=\""] {
            for h in html.split(attr).skip(1).map(|x| x.split('"').next().unwrap()) {
                assert!(h.starts_with('/') || h.starts_with('#') || h.starts_with("https://"), "relative address: {h}");
            }
        }
        assert!(html.contains("content=\"noindex\"") && !html.contains("rel=\"canonical\"") && !html.contains("ld+json"));
        for f in ["sitemap.xml", "pages.json", "llms.txt"] {
            assert!(!std::fs::read_to_string(site.join(f)).unwrap().contains("/404"), "{f} lists the missing-page");
        }
        assert_eq!(super::crumbs(super::LOST, "/404.html", "x"), "");
    }

    #[test]
    fn llms_txt_has_only_public_info_and_no_leaks() {
        let sample = vec![
            p("/hoc/wyckoff/", "hoc", "Wyckoff", "Wyckoff", "Lý thuyết Wyckoff", String::new()),
            p("/thi-truong/vang/", "thi-truong", "Vàng", "Vàng", "Số liệu vàng", String::new()),
        ];
        let txt = llms_txt(&sample);
        assert!(txt.contains("https://wyckdelta.com/hoc/wyckoff/"));
        assert!(txt.contains("https://fchart.wyckdelta.com/"));
        let low = txt.to_lowercase();
        for forbidden in ["8777", "8780", "rithmic", "exness", "tailscale", "gammatape", "1.000.000", "1000k", "mt5"] {
            assert!(!low.contains(forbidden), "llms.txt leaked forbidden term: {forbidden}");
        }
    }
}
