//! Turns wiki pages into board elements.

use crate::model::*;
use scraper::{ElementRef, Html, Node, Selector};
use std::collections::HashMap;
use std::sync::Arc;

pub const SITE: &str = "https://escapefromtarkov.fandom.com";

/// Pictures at least this wide become elements of their own.
const OWN_TILE_W: f32 = 100.0;

pub struct Elem {
    pub key: String,
    pub kind: Kind,
}

pub struct Page {
    pub title: String,
    pub elems: Vec<Elem>,
}

pub fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn dec(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok());
        if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn page_url(title: &str) -> String {
    format!(
        "{SITE}/api.php?action=parse&prop=text%7Cdisplaytitle%7Crevid&redirects=1&disableeditsection=1&disabletoc=1&format=json&formatversion=2&page={}",
        enc(title)
    )
}
pub fn suggest_url(q: &str) -> String {
    format!("{SITE}/api.php?action=opensearch&limit=12&namespace=0&redirects=resolve&format=json&search={}", enc(q))
}
pub fn search_url(q: &str) -> String {
    format!("{SITE}/api.php?action=query&list=search&srlimit=14&srprop=&format=json&formatversion=2&srsearch={}", enc(q))
}
/// Address of a page for the normal browser.
pub fn web_url(title: &str) -> String {
    format!("{SITE}/wiki/{}", enc(&title.replace(' ', "_")).replace("%2F", "/").replace("%3A", ":"))
}

/// Title of the wiki page an address leads to, if it is one of this wiki's articles.
pub fn title_from_link(href: &str) -> Option<String> {
    let rest = href.trim();
    let rest = rest.strip_prefix("https:").or_else(|| rest.strip_prefix("http:")).unwrap_or(rest);
    let rest = rest.strip_prefix("//escapefromtarkov.fandom.com").unwrap_or(rest);
    let t = rest.strip_prefix("/wiki/")?;
    let t = t.split(['#', '?']).next().unwrap_or("");
    let t = dec(t).replace('_', " ").trim().to_owned();
    let ns = t.split_once(':').map(|(a, _)| a.to_ascii_lowercase()).unwrap_or_default();
    let special = ["file", "category", "special", "user", "template", "map", "help", "talk", "user talk", "mediawiki", "module", "forum", "blog", "user blog", "message wall"];
    (!t.is_empty() && !special.contains(&ns.as_str())).then_some(t)
}

/// Removes scaling from a picture address, leaving the original.
pub fn original(url: &str) -> String {
    let url = if url.starts_with("//") { format!("https:{url}") } else { url.to_owned() };
    match url.find("/revision/latest") {
        Some(i) => {
            let query = url.find('?').map(|q| &url[q..]).unwrap_or("");
            format!("{}/revision/latest{}", &url[..i], query)
        }
        None => url,
    }
}

/// Address of a picture at most `w` pixels wide.
pub fn scaled(url: &str, w: u32) -> String {
    match url.split_once("/revision/latest") {
        Some((a, q)) if w > 0 => format!("{a}/revision/latest/scale-to-width-down/{w}{q}"),
        _ => url.to_owned(),
    }
}

fn has_class(e: &ElementRef, c: &str) -> bool {
    e.value().classes().any(|x| x == c)
}

fn sel(s: &str) -> Selector {
    Selector::parse(s).expect("valid selector")
}

pub fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn plain_text(e: ElementRef) -> String {
    let mut s = String::new();
    fn go(e: ElementRef, s: &mut String) {
        for c in e.children() {
            match c.value() {
                Node::Text(t) => s.push_str(t),
                Node::Element(el) if el.name() == "br" => s.push(' '),
                Node::Element(el) if !matches!(el.name(), "style" | "script") => {
                    if let Some(c) = ElementRef::wrap(c) {
                        go(c, s)
                    }
                }
                _ => {}
            }
        }
    }
    go(e, &mut s);
    squash(&s)
}

fn css(style: &str, prop: &str) -> Option<String> {
    style.split(';').filter_map(|p| p.split_once(':')).find(|(k, _)| k.trim().eq_ignore_ascii_case(prop)).map(|(_, v)| v.trim().to_owned())
}

pub fn color(s: &str) -> Option<[u8; 3]> {
    let s = s.trim().trim_end_matches("!important").trim().to_ascii_lowercase();
    if let Some(h) = s.strip_prefix('#') {
        let n = |a: &str| u8::from_str_radix(a, 16).ok();
        if !h.is_ascii() {
            return None;
        }
        return match h.len() {
            3 | 4 => Some([n(&h[0..1])? * 17, n(&h[1..2])? * 17, n(&h[2..3])? * 17]),
            6 | 8 => Some([n(&h[0..2])?, n(&h[2..4])?, n(&h[4..6])?]),
            _ => None,
        };
    }
    if let Some(r) = s.strip_prefix("rgb(").or_else(|| s.strip_prefix("rgba(")) {
        let v: Vec<f32> = r.trim_end_matches(')').split([',', ' ', '/']).filter_map(|x| x.trim().parse().ok()).collect();
        if v.len() > 3 && v[3] < 0.05 {
            return None;
        }
        return (v.len() >= 3).then(|| [v[0] as u8, v[1] as u8, v[2] as u8]);
    }
    Some(match s.as_str() {
        "red" => [230, 60, 50],
        "darkred" => [170, 40, 40],
        "crimson" => [220, 40, 70],
        "green" => [70, 170, 80],
        "lime" | "limegreen" => [90, 215, 80],
        "darkgreen" => [50, 130, 60],
        "yellow" => [235, 215, 80],
        "gold" => [235, 195, 50],
        "orange" => [240, 160, 50],
        "darkorange" => [235, 135, 30],
        "blue" => [90, 140, 240],
        "lightblue" | "skyblue" | "deepskyblue" => [120, 190, 235],
        "cyan" | "aqua" => [80, 210, 220],
        "purple" => [165, 90, 200],
        "violet" | "magenta" | "fuchsia" => [220, 110, 220],
        "pink" => [240, 160, 185],
        "brown" => [170, 110, 70],
        "gray" | "grey" => [140, 140, 140],
        "silver" | "lightgray" | "lightgrey" => [195, 195, 195],
        "white" => [235, 235, 235],
        "black" => [20, 20, 20],
        _ => return None,
    })
}

/// Text colours chosen for a light page are lifted until they are readable on dark.
fn readable(c: [u8; 3]) -> Option<[u8; 3]> {
    let lum = 0.3 * c[0] as f32 + 0.59 * c[1] as f32 + 0.11 * c[2] as f32;
    if lum < 25.0 {
        return None;
    }
    if lum >= 85.0 {
        return Some(c);
    }
    let k = (85.0 - lum) / (255.0 - lum);
    Some(c.map(|v| (v as f32 + (255.0 - v as f32) * k) as u8))
}

fn img_of(e: ElementRef) -> Option<ImgRef> {
    let v = e.value();
    let src = v.attr("data-src").or_else(|| v.attr("src")).filter(|s| !s.starts_with("data:"))?;
    let n = |a: &str| v.attr(a).and_then(|x| x.trim_end_matches("px").parse::<f32>().ok()).filter(|x| *x > 0.0);
    let (w, h) = (n("width"), n("height"));
    let (w, h) = match (w, h) {
        (Some(w), Some(h)) => (w, h),
        (Some(w), None) => (w, w),
        (None, Some(h)) => (h, h),
        _ => (64.0, 64.0),
    };
    Some(ImgRef { url: original(src), w, h })
}

fn file_name(url: &str) -> String {
    let u = url.split("/revision/").next().unwrap_or(url);
    dec(u.rsplit('/').next().unwrap_or(u))
}

fn link_of(e: ElementRef) -> Option<Arc<str>> {
    let v = e.value();
    let href = v.attr("href")?;
    if href.starts_with('#') || v.classes().any(|c| matches!(c, "new" | "image" | "mw-file-description" | "mw-selflink")) || href.contains("static.wikia.nocookie.net") {
        return None;
    }
    if let Some(t) = title_from_link(href) {
        return Some(format!("wiki:{t}").into());
    }
    let full = if href.starts_with("//") {
        format!("https:{href}")
    } else if href.starts_with('/') {
        format!("{SITE}{href}")
    } else {
        href.to_owned()
    };
    full.starts_with("http").then(|| full.into())
}

const SKIP_CLASS: &[&str] = &[
    "navbox", "mw-empty-elt", "interactive-maps-container", "toc", "mobileonly", "mw-editsection", "noprint", "printfooter", "references-hidden", "va-navbox-border", "mw-collapsible-toggle",
];

fn skipped(e: &ElementRef) -> bool {
    let v = e.value();
    matches!(v.name(), "script" | "style" | "noscript" | "meta" | "link" | "input" | "button" | "svg" | "form")
        || v.classes().any(|c| SKIP_CLASS.contains(&c))
        || v.attr("style").is_some_and(|s| css(s, "display").is_some_and(|d| d == "none"))
}

fn is_block(name: &str) -> bool {
    matches!(
        name,
        "p" | "div" | "ul" | "ol" | "li" | "dl" | "dt" | "dd" | "table" | "center" | "blockquote" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "figure" | "figcaption" | "section" | "aside" | "pre" | "hr" | "tbody" | "gallery"
    )
}

/// Picture on its way to becoming an element: image, caption.
struct Big {
    img: ImgRef,
    caption: String,
}

/// Collects running content. At the top level of a page, tables and larger
/// pictures are handed out separately; inside a cell everything stays inline.
struct Flow {
    top: bool,
    blocks: Vec<Block>,
    run: Vec<Span>,
    indent: u8,
    quote: bool,
    bullet: Option<String>,
    sec: String,
    sub: String,
    /// A subheading is written only once text follows it.
    pending: Option<(u8, String)>,
    out: Vec<Elem>,
    sec_at: usize,
    seen: HashMap<String, u32>,
}

impl Flow {
    fn new(top: bool, sec: &str) -> Self {
        Self {
            top,
            blocks: vec![],
            run: vec![],
            indent: 0,
            quote: false,
            bullet: None,
            sec: sec.to_owned(),
            sub: String::new(),
            pending: None,
            out: vec![],
            sec_at: 0,
            seen: HashMap::new(),
        }
    }

    fn key(&mut self, base: String) -> String {
        let n = self.seen.entry(base.clone()).or_insert(0);
        *n += 1;
        if *n == 1 {
            base
        } else {
            format!("{base}#{n}")
        }
    }

    fn end_para(&mut self) {
        let mut spans = std::mem::take(&mut self.run);
        let blank = |s: &Span| match s {
            Span::Text { t, .. } => t.trim().is_empty(),
            Span::Br => true,
            Span::Img { .. } => false,
        };
        while spans.last().is_some_and(blank) {
            spans.pop();
        }
        let lead = spans.iter().take_while(|s| blank(s)).count();
        spans.drain(..lead);
        if spans.is_empty() {
            return;
        }
        if let Some((level, t)) = self.pending.take() {
            self.blocks.push(Block::Para(Para { spans: vec![Span::Text { t, s: Style { bold: true, ..Default::default() }, link: None }], head: level, ..Default::default() }));
        }
        self.blocks.push(Block::Para(Para { spans, indent: self.indent, bullet: self.bullet.take(), head: 0, quote: self.quote }));
    }

    fn end_section(&mut self) {
        self.end_para();
        self.pending = None;
        let blocks = std::mem::take(&mut self.blocks);
        if !blocks.is_empty() {
            let title = self.sec.clone();
            let key = self.key(format!("text:{title}"));
            self.out.insert(self.sec_at, Elem { key, kind: Kind::Doc(Arc::new(Doc { title, blocks })) });
        }
        self.sec_at = self.out.len();
    }

    fn heading(&self) -> String {
        if self.sub.is_empty() {
            self.sec.clone()
        } else {
            self.sub.clone()
        }
    }

    fn picture(&mut self, b: Big) {
        let title = self.heading();
        let key = self.key(format!("img:{}", file_name(&b.img.url)));
        self.out.push(Elem { key, kind: Kind::Image { img: b.img, title, caption: b.caption } });
    }

    fn table(&mut self, e: ElementRef) {
        let rows = table_rows(e);
        if rows.is_empty() {
            return;
        }
        let head: Vec<String> = rows[0].iter().map(cell_text).collect();
        let block = Block::Table { rows, plain: false };
        if self.top {
            // Text in front of the table keeps its subheading.
            self.end_para();
            let mut title = self.heading();
            let key = self.key(format!("table:{title}"));
            // A line across the whole table names it.
            if let [one] = &head[..] {
                if !one.is_empty() && one.chars().count() < 60 && !title.contains(one.as_str()) {
                    title = format!("{title} – {one}");
                }
            }
            self.out.push(Elem { key, kind: Kind::Doc(Arc::new(Doc { title, blocks: vec![block] })) });
        } else {
            self.end_para();
            self.blocks.push(block);
        }
    }

    fn children(&mut self, e: ElementRef, s: Style, link: &Option<Arc<str>>) {
        for c in e.children() {
            match c.value() {
                Node::Text(t) => {
                    if !t.trim().is_empty() || !self.run.is_empty() {
                        self.run.push(Span::Text { t: t.to_string(), s, link: link.clone() });
                    }
                }
                Node::Element(_) => {
                    if let Some(c) = ElementRef::wrap(c) {
                        self.element(c, s, link);
                    }
                }
                _ => {}
            }
        }
    }

    fn element(&mut self, e: ElementRef, mut s: Style, link: &Option<Arc<str>>) {
        if skipped(&e) {
            return;
        }
        let v = e.value();
        let name = v.name();
        if let Some(st) = v.attr("style") {
            if let Some(c) = css(st, "color").and_then(|c| color(&c)) {
                s.color = readable(c);
            }
            if css(st, "font-weight").is_some_and(|w| w == "bold" || w.parse::<u32>().is_ok_and(|n| n >= 600)) {
                s.bold = true;
            }
        }
        match name {
            "br" => self.run.push(Span::Br),
            "img" => {
                let Some(img) = img_of(e) else { return };
                if self.top && img.w >= OWN_TILE_W {
                    let caption = squash(&v.attr("title").unwrap_or("").replace('_', " "));
                    self.picture(Big { img, caption });
                } else {
                    self.run.push(Span::Img { img, link: link.clone() });
                }
            }
            "b" | "strong" | "th" => {
                s.bold = true;
                self.children(e, s, link)
            }
            "i" | "em" | "cite" => {
                s.italic = true;
                self.children(e, s, link)
            }
            "s" | "del" | "strike" => {
                s.strike = true;
                self.children(e, s, link)
            }
            "small" | "sub" | "sup" => {
                s.small = true;
                self.children(e, s, link)
            }
            "font" => {
                if let Some(c) = v.attr("color").and_then(color) {
                    s.color = readable(c);
                }
                self.children(e, s, link)
            }
            "a" => {
                let l = link_of(e).or_else(|| link.clone());
                self.children(e, s, &l)
            }
            "h1" | "h2" => self.new_section(plain_text(e)),
            "h3" | "h4" | "h5" | "h6" => {
                self.end_para();
                let t = plain_text(e);
                if name == "h3" {
                    self.sub = t.clone();
                }
                self.pending = Some((if name == "h3" { 3 } else { 4 }, t));
            }
            "table" => {
                let wiki = has_class(&e, "wikitable");
                if has_class(&e, "va-infobox") {
                    self.end_para();
                    let b = infobox(e);
                    self.blocks.extend(b);
                } else if !wiki && e.select(&sel("table.wikitable, ul.gallery")).next().is_some() {
                    // Used for layout only: take its contents apart.
                    for td in e.select(&sel("td, th")).filter(|td| closest_table(*td) == Some(e)) {
                        self.end_para();
                        self.children(td, s, link);
                    }
                    self.end_para();
                } else {
                    self.table(e)
                }
            }
            "ul" if has_class(&e, "gallery") => {
                self.end_para();
                for b in e.select(&sel("li.gallerybox")) {
                    let Some(img) = b.select(&sel("img")).next().and_then(img_of) else { continue };
                    let caption = b.select(&sel(".gallerytext")).next().map(plain_text).unwrap_or_default();
                    if self.top {
                        self.picture(Big { img, caption });
                    } else {
                        self.run.push(Span::Img { img, link: None });
                    }
                }
                self.end_para();
            }
            "ul" | "ol" => {
                self.end_para();
                self.indent += 1;
                let mut n = v.attr("start").and_then(|x| x.parse().ok()).unwrap_or(1);
                for li in e.children().filter_map(ElementRef::wrap) {
                    if li.value().name() != "li" {
                        self.element(li, s, link);
                        continue;
                    }
                    if skipped(&li) {
                        continue;
                    }
                    self.bullet = Some(if name == "ol" { format!("{n}.") } else { "•".into() });
                    n += 1;
                    self.children(li, s, link);
                    self.end_para();
                    self.bullet = None;
                }
                self.indent -= 1;
            }
            "figure" => {
                let cap = e.select(&sel("figcaption")).next().map(plain_text).unwrap_or_default();
                if let Some(img) = e.select(&sel("img")).next().and_then(img_of) {
                    if self.top && img.w >= OWN_TILE_W {
                        self.picture(Big { img, caption: cap });
                    } else {
                        self.run.push(Span::Img { img, link: None });
                    }
                }
            }
            "div" if has_class(&e, "wds-tabber") => self.tabber(e, s),
            "div" if has_class(&e, "mw-heading") => self.children(e, s, link),
            "div" | "blockquote" if name == "blockquote" || has_class(&e, "custom-quote-wrapper") => {
                self.end_para();
                let q = std::mem::replace(&mut self.quote, true);
                self.children(e, s, link);
                self.end_para();
                self.quote = q;
            }
            "dt" => {
                self.end_para();
                s.bold = true;
                self.children(e, s, link);
                self.end_para();
            }
            "dd" => {
                self.end_para();
                self.indent += 1;
                self.children(e, s, link);
                self.end_para();
                self.indent -= 1;
            }
            n if is_block(n) => {
                self.end_para();
                self.children(e, s, link);
                self.end_para();
            }
            _ => self.children(e, s, link),
        }
    }

    fn new_section(&mut self, t: String) {
        self.end_section();
        self.sec = t;
        self.sub.clear();
    }

    fn tabber(&mut self, e: ElementRef, s: Style) {
        self.end_para();
        let labels: Vec<String> = e.select(&sel(".wds-tabs__tab")).filter(|t| closest(*t, "wds-tabber") == Some(e)).map(tab_label).collect();
        let content = sel(".wds-tab__content");
        let bodies = e.select(&content).filter(|t| closest(*t, "wds-tabber") == Some(e));
        let old = self.sub.clone();
        for (i, b) in bodies.enumerate() {
            let label = labels.get(i).cloned().unwrap_or_default();
            self.sub = if self.sec.is_empty() || label.is_empty() { label.clone() } else { format!("{} – {label}", self.sec) };
            self.pending = (!label.is_empty()).then(|| (3, label));
            self.children(b, s, &None);
            self.end_para();
        }
        self.pending = None;
        self.sub = old;
    }
}

/// Text of a tab, or the name of the picture that stands for it.
fn tab_label(e: ElementRef) -> String {
    let t = plain_text(e);
    if !t.is_empty() {
        return t;
    }
    e.select(&sel("[title], img[alt]")).find_map(|x| x.value().attr("title").or_else(|| x.value().attr("alt"))).map(squash).unwrap_or_default()
}

fn closest<'a>(e: ElementRef<'a>, class: &str) -> Option<ElementRef<'a>> {
    e.ancestors().filter_map(ElementRef::wrap).find(|a| has_class(a, class))
}
fn closest_table(e: ElementRef) -> Option<ElementRef> {
    e.ancestors().filter_map(ElementRef::wrap).find(|a| a.value().name() == "table")
}

fn cell_text(c: &Cell) -> String {
    let mut s = String::new();
    for b in &c.blocks {
        if let Block::Para(p) = b {
            p.spans.iter().for_each(|x| {
                if let Span::Text { t, .. } = x {
                    s.push_str(t);
                }
            });
            s.push(' ');
        }
    }
    squash(&s)
}

fn cell_blocks(e: ElementRef, bold: bool) -> Vec<Block> {
    let mut f = Flow::new(false, "");
    f.children(e, Style { bold, ..Default::default() }, &None);
    f.end_para();
    f.blocks
}

fn table_rows(t: ElementRef) -> Vec<Vec<Cell>> {
    let table_center = t.value().attr("style").is_some_and(|s| css(s, "text-align").is_some_and(|a| a == "center"));
    let mut rows = vec![];
    if let Some(cap) = t.children().filter_map(ElementRef::wrap).find(|c| c.value().name() == "caption") {
        let blocks = cell_blocks(cap, true);
        if !blocks.is_empty() {
            rows.push(vec![Cell { blocks, cs: 100, rs: 1, head: true, center: true, bg: None }]);
        }
    }
    for tr in t.select(&sel("tr")).filter(|r| closest_table(*r) == Some(t)) {
        if skipped(&tr) {
            continue;
        }
        let row_bg = tr.value().attr("style").and_then(bg_of);
        let mut row = vec![];
        for c in tr.children().filter_map(ElementRef::wrap) {
            let v = c.value();
            if !matches!(v.name(), "td" | "th") || skipped(&c) {
                continue;
            }
            let head = v.name() == "th";
            let n = |a: &str| v.attr(a).and_then(|x| x.trim().parse::<u16>().ok()).unwrap_or(1).clamp(1, 200);
            let center = head || table_center || v.attr("align") == Some("center") || v.attr("style").is_some_and(|s| css(s, "text-align").is_some_and(|a| a == "center"));
            let bg = v.attr("style").and_then(bg_of).or(row_bg);
            row.push(Cell { blocks: cell_blocks(c, head), cs: n("colspan"), rs: n("rowspan"), head, center, bg });
        }
        if !row.is_empty() {
            rows.push(row);
        }
    }
    // A caption covers the real number of columns.
    let cols = rows.iter().skip(1).map(|r| r.iter().map(|c| c.cs as usize).sum::<usize>()).max().unwrap_or(1);
    if let Some(c) = rows.first_mut().and_then(|r| r.first_mut()).filter(|c| c.cs == 100) {
        c.cs = cols as u16;
    }
    if rows.iter().flatten().all(|c| c.blocks.is_empty()) {
        rows.clear();
    }
    rows
}

fn bg_of(style: &str) -> Option<[u8; 3]> {
    let c = css(style, "background-color").or_else(|| css(style, "background")).and_then(|c| color(&c))?;
    // Keep the hue, but dark enough for light text.
    let lum = 0.3 * c[0] as f32 + 0.59 * c[1] as f32 + 0.11 * c[2] as f32;
    let k = if lum > 70.0 { 70.0 / lum } else { 1.0 };
    Some(c.map(|v| (v as f32 * k) as u8))
}

fn infobox(t: ElementRef) -> Vec<Block> {
    let mut out = vec![];
    let mut rows: Vec<Vec<Cell>> = vec![];
    for img in t.select(&sel(".va-infobox-mainimage-image img, .va-infobox-icon img")) {
        if let Some(mut img) = img_of(img) {
            // The main picture fills the element.
            if img.w >= 200.0 {
                (img.w, img.h) = (600.0, img.h * 600.0 / img.w);
            }
            out.push(Block::Para(Para { spans: vec![Span::Img { img, link: None }], ..Default::default() }));
        }
    }
    let flush = |rows: &mut Vec<Vec<Cell>>, out: &mut Vec<Block>| {
        if !rows.is_empty() {
            out.push(Block::Table { rows: std::mem::take(rows), plain: true });
        }
    };
    for tr in t.select(&sel("tr")) {
        let own = |c: &str| tr.children().filter_map(ElementRef::wrap).find(|e| has_class(e, c));
        if let Some(h) = own("va-infobox-header") {
            flush(&mut rows, &mut out);
            let t = plain_text(h);
            if !t.is_empty() {
                out.push(Block::Para(Para { spans: vec![Span::Text { t, s: Style { bold: true, ..Default::default() }, link: None }], head: 3, ..Default::default() }));
            }
        } else if let (Some(l), Some(c)) = (own("va-infobox-label"), own("va-infobox-content")) {
            let cell = |e, bold| Cell { blocks: cell_blocks(e, bold), cs: 1, rs: 1, ..Default::default() };
            let (l, c) = (cell(l, true), cell(c, false));
            if !c.blocks.is_empty() {
                rows.push(vec![l, c]);
            }
        } else if let Some(c) = own("va-infobox-content") {
            flush(&mut rows, &mut out);
            out.extend(cell_blocks(c, false));
        }
    }
    flush(&mut rows, &mut out);
    // Headings without anything below them carry no information.
    let mut keep: Vec<Block> = vec![];
    for b in out {
        if let (Some(Block::Para(p)), Block::Para(n)) = (keep.last(), &b) {
            if p.head > 0 && n.head > 0 {
                keep.pop();
            }
        }
        keep.push(b);
    }
    if keep.last().is_some_and(|b| matches!(b, Block::Para(p) if p.head > 0)) {
        keep.pop();
    }
    keep
}

fn root(html: &Html) -> Option<ElementRef<'_>> {
    html.select(&sel(".mw-parser-output")).next()
}

pub fn parse_page(json: &[u8]) -> Result<Page, String> {
    let (title, text) = page_text(json)?;
    let html = Html::parse_fragment(&text);
    let root = root(&html).ok_or("the page has no content")?;
    let mut f = Flow::new(true, &title);
    f.children(root, Style::default(), &None);
    f.end_section();
    Ok(Page { title, elems: f.out })
}

fn page_text(json: &[u8]) -> Result<(String, String), String> {
    let v: serde_json::Value = serde_json::from_slice(json).map_err(|e| format!("unreadable answer: {e}"))?;
    if let Some(e) = v["error"]["info"].as_str() {
        return Err(e.to_owned());
    }
    let p = &v["parse"];
    match (p["title"].as_str(), p["text"].as_str()) {
        (Some(t), Some(h)) => Ok((t.to_owned(), h.to_owned())),
        _ => Err("unexpected answer from the wiki".into()),
    }
}

/// Map pictures of a location page: everything in its "Maps" section.
pub fn parse_map_versions(json: &[u8]) -> Result<Vec<MapVer>, String> {
    let p = parse_page_sections(json, |s| s.eq_ignore_ascii_case("maps") || s.eq_ignore_ascii_case("map"))?;
    let mut out: Vec<MapVer> = vec![];
    let mut count: HashMap<String, u32> = HashMap::new();
    for (title, caption, img) in p {
        let base = match (title.eq_ignore_ascii_case("maps"), caption.is_empty()) {
            (true, false) => caption,
            (true, true) => file_name(&img.url).rsplit_once('.').map(|(a, _)| a.replace('_', " ")).unwrap_or_default(),
            (false, _) => title,
        };
        let n = count.entry(base.clone()).or_insert(0);
        *n += 1;
        let label = if *n > 1 { format!("{base} ({n})") } else { base };
        out.push(MapVer { label, img });
    }
    Ok(out)
}

fn parse_page_sections(json: &[u8], want: impl Fn(&str) -> bool) -> Result<Vec<(String, String, ImgRef)>, String> {
    let (title, text) = page_text(json)?;
    let html = Html::parse_fragment(&text);
    let root = root(&html).ok_or("the page has no content")?;
    let mut f = Flow::new(true, &title);
    let mut out = vec![];
    let mut inside = false;
    for c in root.children().filter_map(ElementRef::wrap) {
        let h2 = c.value().name() == "h2" || (has_class(&c, "mw-heading2"));
        if h2 {
            inside = want(&plain_text(c));
        }
        if inside {
            f.element(c, Style::default(), &None);
        }
    }
    for e in f.out {
        if let Kind::Image { img, title, caption } = e.kind {
            if img.w >= 150.0 {
                out.push((title, caption, img));
            }
        }
    }
    Ok(out)
}

/// Locations in the order of the overview map ("Map of Tarkov").
pub const LOCATIONS: &[&str] = &[
    "Ground Zero", "Factory", "Customs", "Woods", "Shoreline", "Interchange", "Reserve", "The Lab", "Lighthouse", "Streets of Tarkov", "The Labyrinth", "Terminal", "Icebreaker",
];

/// Adds locations that the wiki lists and the built-in list does not know yet.
pub fn parse_locations(json: &[u8]) -> Vec<String> {
    let mut out: Vec<String> = LOCATIONS.iter().map(|s| s.to_string()).collect();
    if let Ok((_, text)) = page_text(json) {
        let html = Html::parse_fragment(&text);
        for a in html.select(&sel("map area[href]")) {
            if let Some(t) = a.value().attr("href").and_then(title_from_link) {
                if !out.contains(&t) {
                    out.push(t);
                }
            }
        }
    }
    out
}

pub fn parse_suggest(json: &[u8]) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_slice(json).unwrap_or_default();
    v[1].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(str::to_owned)).collect()).unwrap_or_default()
}
pub fn parse_search(json: &[u8]) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_slice(json).unwrap_or_default();
    v["query"]["search"].as_array().map(|a| a.iter().filter_map(|t| t["title"].as_str().map(str::to_owned)).collect()).unwrap_or_default()
}
