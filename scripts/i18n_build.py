"""Build site/i18n_en.js for the VI / EN switch (site/i18n.js), 2026-11-20.

Two kinds of entries, both Vietnamese -> English:

* Units (window.WD_I18N_UNITS): a whole block of static HTML - a paragraph, list item, heading, button... - whose
  children are only inline elements (b, a, span, br...). The key is the block's text with every inline element
  written as a marker: "Bấm {0}Cài đặt{/0}, rồi mở {1}Tailscale{/1}." (void elements such as <br>, <img>, <svg>:
  "{2/}"). The English value uses the same markers, in whatever order English needs, so a sentence with bold words
  or links in the middle is translated as one sentence. site/i18n.js builds the same key from the DOM.
* Fragments (window.WD_I18N_EN): every other Vietnamese string that can reach the screen - attributes (title,
  placeholder, aria-label, alt, meta content), text outside units, string literals in the pages' scripts and
  site/*.js (template literals split at ${...}), and the labels scripts/fetch_market.py writes into the data
  (its scenario sentences are already written in both languages), plus the news source names in feeds.json.
  Code that calls I18N.t("vi", "en") carries its own English and needs no entry.

Translations live in scripts/i18n_en.json (fragments) and scripts/i18n_units_en.json (units). Only entries still in
use are written out. Missing ones are printed; --strict exits 1 when any is missing (run it before committing).

    py -B scripts/i18n_build.py            # build + list missing
    py -B scripts/i18n_build.py --dump     # also write scripts/i18n_missing*.json (what still needs translating)

It also writes the English twins: every public page site/x/ again as site/en/x/ with the English already in the HTML
(search engines and chat bots read that without running site/i18n.js), hreflang pairs, and site/en/pages.json for the
search box. Generated: never edit site/en/ by hand. Order when a page changes: build-pages, this, build-pages (the ?v=
stamps), this again (the twins copy the stamps).
"""
import ast
import hashlib
import json
import re
import sys
from pathlib import Path
from urllib.parse import urljoin

from bs4 import BeautifulSoup, Comment, NavigableString, Tag
from bs4.element import PreformattedString

ROOT = Path(__file__).resolve().parent.parent
SITE = ROOT / "site"
EN = SITE / "en"
BASE = "https://wyckdelta.com"
FRAG_DICT = ROOT / "scripts" / "i18n_en.json"
UNIT_DICT = ROOT / "scripts" / "i18n_units_en.json"
VI = re.compile("[ăâđêôơưàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ"
                "ĂÂĐÊÔƠƯÀÁẢÃẠẰẮẲẴẶẦẤẨẪẬÈÉẺẼẸỀẾỂỄỆÌÍỈĨỊÒÓỎÕỌỒỐỔỖỘỜỚỞỠỢÙÚỦŨỤỪỨỬỮỰỲÝỶỸỴ]")
ATTRS = {"title", "placeholder", "aria-label", "alt", "data-alt", "data-cap"}
# must match INLINE / ATOMIC in site/i18n.js
INLINE = {"a", "b", "strong", "i", "em", "span", "small", "code", "kbd", "sup", "sub", "mark", "u", "s", "time", "abbr", "q"}
ATOMIC = {"br", "img", "svg", "wbr"}
SKIP = {"script", "style", "textarea", "pre", "template", "noscript"}
JS_STR = re.compile(r'"((?:[^"\\\n]|\\.)*)"|\'((?:[^\'\\\n]|\\.)*)\'|`((?:[^`\\]|\\.)*)`', re.S)
TPL_EXPR = re.compile(r"\$\{((?:[^{}]|\{[^{}]*\})*)\}")
PAIR = re.compile(r'I18N\.t\(\s*"((?:[^"\\]|\\.)*)"\s*,\s*"((?:[^"\\]|\\.)*)"\s*\)')


def norm(s):
    return re.sub(r"\s+", " ", s).strip()


def js_fragments(code, out):
    code = re.sub(r"(?m)^\s*//.*$", "", code)
    for m in JS_STR.finditer(code):
        s = next(g for g in m.groups() if g is not None)
        if m.group(3) is not None:  # template literal: strings inside ${...}, then the text between them
            for e in TPL_EXPR.finditer(s):
                js_fragments(e.group(1), out)
            parts = TPL_EXPR.split(s)[::2]
        else:
            parts = [s]
        for p in parts:
            p = p.replace("\\n", " ").replace('\\"', '"').replace("\\'", "'")
            for piece in re.split(r"<[^>]+>", p):  # strings that carry markup: only the text between tags
                piece = norm(piece)
                if VI.search(piece):
                    out.add(piece)


# ------------------------------------------------------------------ units (same algorithm as site/i18n.js)
def skipped(el):
    return el.name in SKIP or el.has_attr("data-i18n-skip") or el.get("translate") == "no"


def only_inline(el):
    for d in el.descendants:
        if isinstance(d, Tag):
            if skipped(d) or (d.name not in INLINE and d.name not in ATOMIC):
                return False
            if d.name in ATOMIC:
                continue
    return True


def template(el):
    n = [0]

    def rec(node):
        s = ""
        for c in node.children:
            if isinstance(c, Comment):
                continue
            if isinstance(c, NavigableString):
                s += str(c)
            elif isinstance(c, Tag):
                i = n[0]
                n[0] += 1
                s += f"{{{i}/}}" if c.name in ATOMIC else f"{{{i}}}{rec(c)}{{/{i}}}"
        return s

    return norm(rec(el))


def walk_page(soup, units, frags):
    def visit(el):
        if skipped(el):
            if el.name == "script" and not el.get("src") and el.string:
                if (el.get("type") or "").lower() not in ("application/ld+json", "application/json"):
                    js_fragments(el.string, frags)
            return
        for k, v in el.attrs.items():
            if isinstance(v, str) and VI.search(v) and (k in ATTRS or (el.name == "meta" and k == "content")):
                frags.add(norm(v))
        if el.name not in ("html", "head", "body") and el.name not in ATOMIC and only_inline(el) \
                and VI.search(el.get_text()):
            units.add(template(el))
            for d in el.descendants:  # attributes inside a unit still need fragments
                if isinstance(d, Tag):
                    for k, v in d.attrs.items():
                        if isinstance(v, str) and VI.search(v) and k in ATTRS:
                            frags.add(norm(v))
            return
        for c in el.children:
            if isinstance(c, Tag):
                visit(c)
            elif isinstance(c, NavigableString) and not isinstance(c, Comment) and VI.search(c):
                frags.add(norm(c))   # loose text beside block children: fragment

    visit(soup)


def py_fragments(path, out):
    tree = ast.parse(path.read_text(encoding="utf-8"))
    skip = set()
    for node in ast.walk(tree):
        if isinstance(node, ast.FunctionDef) and node.name == "scenarios":   # written in both languages
            skip.update(id(n) for n in ast.walk(node))
        if isinstance(node, ast.Expr) and isinstance(node.value, ast.Constant):  # docstrings
            skip.add(id(node.value))
    for node in ast.walk(tree):
        if id(node) in skip or not isinstance(node, ast.Constant) or not isinstance(node.value, str):
            continue
        s = node.value
        if VI.search(s) and not s.startswith(("  !", "#")) and "\n" not in s and len(s) < 300:
            out.add(norm(s))


def vi_pages():
    return [p for p in sorted(SITE.rglob("*.html")) if EN not in p.parents]


def collect():
    units, frags = set(), set()
    for p in vi_pages():
        walk_page(BeautifulSoup(p.read_text(encoding="utf-8"), "html.parser"), units, frags)
    for p in sorted(SITE.glob("*.js")):
        if not p.name.startswith("i18n"):
            js_fragments(p.read_text(encoding="utf-8"), frags)
    py_fragments(ROOT / "scripts" / "fetch_market.py", frags)
    for f in json.loads((ROOT / "feeds.json").read_text(encoding="utf-8")).get("feeds", []):
        if isinstance(f, dict) and VI.search(f.get("name", "")):
            frags.add(norm(f["name"]))
    return units, frags


# ------------------------------------------------------------------ the English twins, site/en/
class Twin:
    """Writes /en/ pages with the same dictionaries as site/i18n.js, so both give the same English."""

    def __init__(self, units, frags):
        self.units, self.frags = units, frags
        self.plain = {self.strip(k): self.strip(v) for k, v in units.items()}
        self.long = sorted((k for k in frags if VI.search(k)), key=len, reverse=True)
        self.left = {}      # Vietnamese that is still on an English page -> first page it was seen on
        self.where = ""

    @staticmethod
    def strip(s):
        return norm(re.sub(r"\{/?\d+/?\}", "", s))

    def tr(self, s):
        t = norm(s)
        if not VI.search(s):    # Vietnamese without a single accent ("Tin crypto") counts only as a whole entry
            return s.replace(t, self.frags[t]) if t and t in self.frags else s
        r = self.frags.get(t) or self.plain.get(t)
        if r is None:
            r = t
            for k in self.long:
                if k in r:
                    a = r"(?<!\w)" if k[0].isalnum() else ""
                    z = r"(?!\w)" if k[-1].isalnum() else ""
                    r = re.sub(a + re.escape(k) + z, lambda _, v=self.frags[k]: v, r)
                    if not VI.search(r):
                        break
        if VI.search(r):
            self.left.setdefault(r, self.where)
        return (" " if s[:1].isspace() else "") + r + (" " if s[-1:].isspace() else "")

    def url(self, u, here):
        """A link on the page `here`: made absolute, and moved to /en/ when that page has a twin."""
        if not u or re.match(r"(?i)[a-z][a-z0-9+.-]*:|//|#", u) and not u.startswith(BASE):
            return u
        head, u = (BASE, u[len(BASE):] or "/") if u.startswith(BASE) else ("", urljoin(here, u))
        path = re.split(r"[?#]", u)[0]
        return head + ("/en" + u if path in self.pages else u)

    def attrs(self, el, here):
        if el.name == "img" and el.get("data-src-en"):
            el["src"] = el["data-src-en"] = self.url(el["data-src-en"], here)     # i18n.js reads it again
            if el.get("data-height-en"):
                el["height"] = el["data-height-en"]
        if el.get("data-style-en"):
            el["style"] = el["data-style-en"]
        for k, v in list(el.attrs.items()):
            if not isinstance(v, str):
                continue
            if VI.search(v) and (k in ATTRS or (el.name == "meta" and k == "content")):
                el[k] = self.tr(v)
            elif k in ("href", "src", "action") and not (el.name == "link" and el.get("hreflang")):
                el[k] = self.url(v, here)
        if el.name == "meta" and el.get("property") == "og:url":
            el["content"] = self.url(el["content"], here)
        if el.name == "meta" and el.get("property") == "og:locale":
            el["content"] = "en_US"
        if el.name == "meta" and el.get("property") == "og:image":      # tools/og-images/build.mjs writes both
            el["content"] = self.og_image(el["content"])

    @staticmethod
    def og_image(u):
        en = u.removesuffix(".jpg") + "-en.jpg"
        if not (SITE / en.removeprefix(BASE).lstrip("/")).is_file():
            raise SystemExit(f"no English share image: {en} (node tools/og-images/build.mjs)")
        return en

    def unit(self, soup, el, en):
        nodes = []

        def number(node):       # same order as template(): the element, then what is inside it
            for c in node.children:
                if isinstance(c, Tag):
                    nodes.append(c)
                    if c.name not in ATOMIC:
                        number(c)

        number(el)
        stack = [(None, [])]
        for part in re.split(r"(\{/?\d+/?\})", en):
            m = re.fullmatch(r"\{(/?)(\d+)(/?)\}", part)
            if not m:
                if part:
                    stack[-1][1].append(NavigableString(part))
            elif m.group(3):
                stack[-1][1].append(nodes[int(m.group(2))])
            elif m.group(1):
                n, kids = stack.pop()
                self.fill(n, kids)
                stack[-1][1].append(n)
            else:
                stack.append((nodes[int(m.group(2))], []))
        self.fill(el, stack[0][1])

    @staticmethod
    def fill(el, kids):
        for c in list(el.contents):
            c.extract()
        for k in kids:
            el.append(k.extract())

    def json_ld(self, v, key=""):
        if isinstance(v, dict):
            if str(v.get("@id", "")).endswith("#org"):     # the same organization on both sides
                return v
            return {k: self.json_ld(x, k) for k, x in v.items()}
        if isinstance(v, list):
            return [self.json_ld(x, key) for x in v]
        if not isinstance(v, str):
            return v
        if key == "inLanguage" and v == "vi":
            return "en"
        if key == "image":
            return self.og_image(v)
        if v.startswith(BASE):
            return self.url(v, "/")
        return self.tr(v)

    def visit(self, soup, el, here):
        if el.name == "script" and (el.get("type") or "") == "application/ld+json" and el.string:
            el.string = json.dumps(self.json_ld(json.loads(el.string)), ensure_ascii=False, separators=(",", ":")).replace("</", "<\\/")
            return
        if skipped(el):
            for d in [el, *el.find_all(True)]:      # links inside untranslated blocks still go to the twin
                self.attrs(d, here) if d.name in ("a", "script") else None
                if d.get("data-en"):                # text the page swaps by itself
                    d.string = d["data-en"]
            if el.get("id") == "pv-vi":             # /rieng-tu.html carries both texts: the English one shows here
                el["hidden"] = ""
            elif el.get("id") == "pv-en":
                del el["hidden"]
            elif el.get("id") == "pv-crumb":
                el.string = "Privacy"
            return
        self.attrs(el, here)
        if el.name not in ("html", "head", "body", "[document]") and el.name not in ATOMIC and only_inline(el) \
                and VI.search(el.get_text()):
            en = self.units.get(template(el))
            for d in el.find_all(True):
                self.attrs(d, here)
            if en is not None:
                self.unit(soup, el, en)
                return
        for c in list(el.children):
            if isinstance(c, Tag):
                self.visit(soup, c, here)
            elif isinstance(c, NavigableString) and not isinstance(c, PreformattedString):
                en = self.tr(str(c))
                if en != c:
                    c.replace_with(NavigableString(en))

    def page(self, html, here):
        self.where = here
        soup = BeautifulSoup(html, "html.parser")
        soup.html["lang"] = "en"
        self.visit(soup, soup, here)
        return soup.decode(formatter="minimal")

    def write(self):
        src = {}
        for p in vi_pages():
            html = p.read_text(encoding="utf-8")
            if 'hreflang="en"' in html:
                src["/" + p.relative_to(SITE).as_posix().removesuffix("index.html")] = html
        self.pages = set(src)
        out = {}
        for here, html in src.items():
            f = EN / (here[1:] + "index.html" if here.endswith("/") else here[1:])
            out[f] = self.page(html, here)
        pj = SITE / "pages.json"
        if pj.exists():
            self.where = "pages.json"
            rows = [[self.tr(t), u, c] for t, u, c in json.loads(pj.read_text(encoding="utf-8"))]
            out[EN / "pages.json"] = "[\n" + ",\n".join(json.dumps(r, ensure_ascii=False, separators=(",", ":")) for r in rows) + "\n]\n"
        for f, text in out.items():
            f.parent.mkdir(parents=True, exist_ok=True)
            if not f.exists() or f.read_bytes().replace(b"\r\n", b"\n") != text.encode("utf-8"):
                f.write_text(text, encoding="utf-8", newline="\n")
        for f in EN.rglob("*"):         # a page that no longer exists: its twin goes too
            if f.is_file() and f not in out:
                f.unlink()
        return len(src)


def markers(s):
    return sorted(re.findall(r"\{/?\d+/?\}", s))


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    units, frags = collect()
    have = json.loads(FRAG_DICT.read_text(encoding="utf-8")) if FRAG_DICT.exists() else {}
    for p in [*vi_pages(), *SITE.glob("*.js")]:   # the code's own pairs need no entry
        for m in PAIR.finditer(p.read_text(encoding="utf-8")):
            have.setdefault(norm(m.group(1)), m.group(2))
    uhave = json.loads(UNIT_DICT.read_text(encoding="utf-8")) if UNIT_DICT.exists() else {}
    bad = [k for k in units if uhave.get(k) and markers(k) != markers(uhave[k])]
    for k in bad:
        print("  markers differ, ignored:", k)
    uout = {k: uhave[k] for k in sorted(units) if uhave.get(k) and k not in bad}
    fout = {k: have[k] for k in sorted(frags) if have.get(k)}
    umiss = sorted(k for k in units if k not in uout)
    fmiss = sorted(k for k in frags if k not in fout)
    j = lambda d: json.dumps(d, ensure_ascii=False, separators=(",", ":"))
    (SITE / "i18n_en.js").write_text(
        "/* generated by scripts/i18n_build.py: Vietnamese -> English for site/i18n.js. Do not edit by hand. */\n"
        f"window.WD_I18N_UNITS={j(uout)};\nwindow.WD_I18N_EN={j(fout)};\n"
        "window.WD_I18N && WD_I18N.setup && WD_I18N.setup();\n", encoding="utf-8", newline="\n")
    # cache-busting: i18n.js loads i18n_en.js?v=<hash of its content>

    ver = hashlib.sha1((SITE / "i18n_en.js").read_bytes()).hexdigest()[:10]
    js = (SITE / "i18n.js").read_text(encoding="utf-8")
    js2 = re.sub(r"const DICT_V = '[^']*';", f"const DICT_V = '{ver}';", js)
    if js2 != js:
        (SITE / "i18n.js").write_text(js2, encoding="utf-8", newline="\n")
    print(f"{len(uout)} units, {len(fout)} fragments; missing {len(umiss)} units, {len(fmiss)} fragments")
    if "--dump" in sys.argv:
        (ROOT / "scripts" / "i18n_missing_units.json").write_text(json.dumps(umiss, ensure_ascii=False, indent=1), encoding="utf-8")
        (ROOT / "scripts" / "i18n_missing.json").write_text(json.dumps(fmiss, ensure_ascii=False, indent=1), encoding="utf-8")
    for k in (umiss + fmiss)[:30]:
        print("  missing:", k)
    tw = Twin(uout, {**fout, **{k: v for k, v in have.items() if k not in fout}})
    print(f"{tw.write()} English pages in site/en/, {len(tw.left)} strings still Vietnamese there")
    for k, w in list(tw.left.items())[:20]:
        print(f"  still Vietnamese on {w}: {k[:160]}")
    return 1 if (umiss or fmiss or bad or tw.left) and "--strict" in sys.argv else 0


if __name__ == "__main__":
    sys.exit(main())
