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
//! <part name="ly-thuyet">HTML</part>
//! <sources><li><a href="...">...</a></li></sources>
//! </lesson>
//! ```

use super::{p, read, related, svg, Page, DISCLAIMER, VIP as VIP_URL};
use regex::Regex;
use std::sync::OnceLock;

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
    pub theory: String,
    pub sources: String,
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
    let theory = cap(src, file, r#"(?s)<part\s+name="ly-thuyet"\s*>(.*?)</part>"#);
    Lesson {
        slug: attr("slug"),
        group,
        level,
        minutes: reading_minutes(&format!("{lead} {theory}")),
        title: cap(src, file, r"(?s)<title>(.*?)</title>"),
        lead,
        theory,
        sources: cap(src, file, r"(?s)<sources>(.*?)</sources>"),
    }
}

pub fn all() -> &'static Vec<Lesson> {
    static L: OnceLock<Vec<Lesson>> = OnceLock::new();
    L.get_or_init(|| {
        ORDER
            .iter()
            .map(|slug| {
                let file = format!("hoc/{slug}.html");
                let l = parse(&read(&file), &file);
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

/// The note under the theory: the rest of the lesson is for members (RULES.md section 6 wording).
fn vip_note() -> String {
    format!(
        r#"<aside class="lvip"><p><b>Bản đầy đủ cho thành viên trong Wyckdelta Chart</b></p><p>Gồm phần vận dụng, ví dụ trên chart thật và bài tập. <a href="{VIP_URL}" target="_blank" rel="noopener">Thành viên VIP</a></p></aside>"#
    )
}

fn body(l: &Lesson) -> String {
    format!(
        r#"<section class="article lesson-body"><p class="lead">{lead}</p><p class="lmeta">{meta}</p><section class="lpart" id="ly-thuyet"><h2>Lý thuyết</h2>{theory}</section>{vip}<section class="lsrc"><h2>Nguồn gốc</h2><ul>{src}</ul></section>{DISCLAIMER}</section>"#,
        lead = l.lead,
        meta = meta(l),
        theory = l.theory,
        vip = vip_note(),
        src = l.sources
    )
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
            p(&url(&l.slug), "hoc", &l.title, &l.title, &l.lead, body(l) + &related(&rel_ref))
                .kicker("Học")
                .no_data()
        })
        .collect()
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
    p("/hoc/", "hoc", "Thư viện kiến thức order flow, Wyckoff, Volume Profile, GEX", "Thư viện kiến thức",
        "Lý thuyết cơ bản về Wyckoff, Volume Profile, Market Profile, order flow, GEX và COT, viết lại dễ hiểu kèm nguồn gốc.",
        html)
        .intro(&intro)
        .kicker("Học")
        .no_data()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r#"<lesson slug="x" group="gex" level="2">
<title>T</title><lead>L</lead>
<part name="ly-thuyet"><p>a b c</p></part>
<sources><li><a href="https://e.x/a">S</a></li></sources>
</lesson>"#;

    #[test]
    fn parses_all_fields() {
        let l = parse(SRC, "t");
        assert_eq!((l.slug.as_str(), l.group.as_str(), l.level, l.minutes), ("x", "gex", 2, 1));
        assert_eq!(l.theory, "<p>a b c</p>");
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
        parse(&SRC.replace(r#"<part name="ly-thuyet"><p>a b c</p></part>"#, ""), "t");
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

}
