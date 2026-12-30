//! Data of the wiki's interactive maps ("Map:Customs"): picture, categories
//! and markers.

use crate::model::*;
use crate::wiki::{enc, original};
use egui::{pos2, Pos2};
use std::collections::HashMap;
use std::sync::Arc;

/// Name of the interactive map in the list of versions.
pub const LIVE: &str = "Interactive";
/// Width the wiki shows the pictures of markers at.
const PIC_W: f32 = 265.0;
pub const NO_MAP: &str = "the wiki has no interactive map for it";

pub struct IMap {
    pub base: ImgRef,
    pub groups: Vec<Group>,
    pub cats: Vec<Cat>,
    pub marks: Vec<Mark>,
    /// Files in all descriptions, in a fixed order.
    pub pics: Vec<String>,
}

pub enum LiveState {
    Loading,
    Ready(Arc<IMap>),
    Failed(String, std::time::Instant),
}

pub struct Group {
    pub name: String,
    pub cats: Vec<usize>,
}

pub struct Cat {
    pub id: String,
    pub name: String,
    pub icon: Option<ImgRef>,
    /// Not shown until it is switched on.
    pub hidden: bool,
    pub marks: Vec<usize>,
}

pub struct Mark {
    pub id: String,
    pub cat: usize,
    /// Position within the picture, 0..1 from the upper left corner.
    pub at: Pos2,
    pub title: String,
    /// Description in the markup of the wiki.
    pub text: String,
    /// Everything a search looks at, in lower case.
    pub hay: String,
}

pub fn data_url(map: &str) -> String {
    format!("{}/api.php?action=query&prop=revisions&rvprop=content&rvslots=main&format=json&formatversion=2&titles={}", crate::wiki::SITE, enc(&format!("Map:{map}")))
}

/// Addresses and sizes of up to 50 files.
pub fn files_url(names: &[String]) -> String {
    format!("{}/api.php?action=query&prop=imageinfo&iiprop=url%7Csize&format=json&formatversion=2&titles={}", crate::wiki::SITE, enc(&names.join("|")))
}

/// The one spelling the wiki uses for a file.
pub fn file_key(name: &str) -> String {
    let n = name.trim();
    let n = n.get(..5).filter(|p| p.eq_ignore_ascii_case("file:")).map_or(n, |_| &n[5..]);
    let n = n.replace('_', " ");
    let mut c = n.trim().chars();
    c.next().map_or(String::new(), |f| format!("File:{}{}", f.to_uppercase(), c.as_str()))
}

pub fn parse_files(json: &[u8]) -> HashMap<String, ImgRef> {
    let v: serde_json::Value = serde_json::from_slice(json).unwrap_or_default();
    let pages = v["query"]["pages"].as_array().cloned().unwrap_or_default();
    pages
        .iter()
        .filter_map(|p| {
            let i = &p["imageinfo"][0];
            let img = ImgRef { url: original(i["url"].as_str()?), w: i["width"].as_f64()? as f32, h: i["height"].as_f64()? as f32 };
            (img.w > 0.0 && img.h > 0.0).then(|| (file_key(p["title"].as_str().unwrap_or("")), img))
        })
        .collect()
}

fn content(json: &[u8]) -> Result<serde_json::Value, String> {
    let v: serde_json::Value = serde_json::from_slice(json).map_err(|e| format!("unreadable answer: {e}"))?;
    let t = v["query"]["pages"][0]["revisions"][0]["slots"]["main"]["content"].as_str().ok_or(NO_MAP)?;
    serde_json::from_str(t).map_err(|e| format!("unreadable map: {e}"))
}

/// Files that are needed to draw the map: its picture and all icons.
pub fn needed_files(json: &[u8]) -> Result<Vec<String>, String> {
    let m = content(json)?;
    let mut out = vec![file_key(m["mapImage"].as_str().unwrap_or(""))];
    for c in m["categories"].as_array().into_iter().flatten() {
        let k = file_key(c["icon"].as_str().unwrap_or(""));
        if !k.is_empty() && !out.contains(&k) {
            out.push(k);
        }
    }
    Ok(out)
}

/// Numbers and texts alike, as the wiki allows both for ids.
fn text(v: &serde_json::Value) -> String {
    v.as_str().map(str::to_owned).unwrap_or_else(|| if v.is_null() { String::new() } else { v.to_string() })
}

pub fn parse(json: &[u8], files: &HashMap<String, ImgRef>) -> Result<IMap, String> {
    let m = content(json)?;
    let base = files.get(&file_key(m["mapImage"].as_str().unwrap_or(""))).cloned().ok_or("the picture of the map is missing")?;
    let num = |v: &serde_json::Value| v.as_f64().unwrap_or(0.0);
    let yx = m["coordinateOrder"].as_str() == Some("yx");
    let pair = |v: &serde_json::Value| if yx { (num(&v[1]), num(&v[0])) } else { (num(&v[0]), num(&v[1])) };
    let ((x0, y0), (x1, y1)) = (pair(&m["mapBounds"][0]), pair(&m["mapBounds"][1]));
    if !(x1 > x0 && y1 > y0) {
        return Err("the map has no size".into());
    }
    let up = m["origin"].as_str() != Some("top-left");
    let (mut groups, mut cats): (Vec<Group>, Vec<Cat>) = (vec![], vec![]);
    for c in m["categories"].as_array().into_iter().flatten() {
        let g = c["group"].as_str().unwrap_or("").trim().to_owned();
        let g = if g.is_empty() { "Other".to_owned() } else { g };
        let k = groups.iter().position(|o| o.name == g).unwrap_or_else(|| {
            groups.push(Group { name: g, cats: vec![] });
            groups.len() - 1
        });
        groups[k].cats.push(cats.len());
        cats.push(Cat {
            id: text(&c["id"]),
            name: text(&c["name"]),
            icon: files.get(&file_key(c["icon"].as_str().unwrap_or(""))).cloned(),
            hidden: c["hiddenByDefault"].as_bool().unwrap_or(false),
            marks: vec![],
        });
    }
    let known: HashMap<String, usize> = cats.iter().enumerate().map(|(i, c)| (c.id.clone(), i)).collect();
    let mut marks: Vec<Mark> = vec![];
    for x in m["markers"].as_array().into_iter().flatten() {
        let Some(&cat) = known.get(&text(&x["categoryId"])) else { continue };
        let (a, b) = pair(&x["position"]);
        let (fx, fy) = (((a - x0) / (x1 - x0)) as f32, ((b - y0) / (y1 - y0)) as f32);
        let p = &x["popup"];
        let title = p["title"].as_str().unwrap_or("").trim().to_owned();
        let title = if title.is_empty() { cats[cat].name.clone() } else { title };
        let mut body = p["description"].as_str().unwrap_or("").trim().to_owned();
        if let Some(u) = p["link"]["url"].as_str().filter(|u| !u.is_empty()) {
            let label = p["link"]["label"].as_str().filter(|l| !l.is_empty()).unwrap_or(u);
            let web = u.starts_with("http://") || u.starts_with("https://");
            body = format!("{body}\n{}", if web { format!("[{u} {label}]") } else { format!("[[{u}|{label}]]") });
        }
        let hay = format!("{title} {} {body}", cats[cat].name).to_lowercase();
        cats[cat].marks.push(marks.len());
        marks.push(Mark { id: text(&x["id"]), cat, at: pos2(fx, if up { 1.0 - fy } else { fy }), title, text: body, hay });
    }
    let mut im = IMap { base, groups, cats, marks, pics: vec![] };
    for m in 0..im.marks.len() {
        for f in im.files_of(m) {
            if !im.pics.contains(&f) {
                im.pics.push(f);
            }
        }
    }
    Ok(im)
}

/// Loads a map: through `get`, which is given a name to keep the answer under
/// and its address.
pub fn load(map: &str, get: impl Fn(&str, &str) -> Result<Vec<u8>, String>) -> Result<IMap, String> {
    let data = get(&format!("Map:{map}"), &data_url(map))?;
    let mut files = HashMap::new();
    for (i, names) in needed_files(&data)?.chunks(50).enumerate() {
        files.extend(parse_files(&get(&format!("Map files:{map} {i}"), &files_url(names))?));
    }
    parse(&data, &files)
}

impl IMap {
    pub fn aspect(&self) -> f32 {
        self.base.w / self.base.h.max(1.0)
    }
    pub fn shows(&self, l: &Live, cat: usize) -> bool {
        let c = &self.cats[cat];
        l.eyes.get(&c.id).copied().unwrap_or(!c.hidden)
    }
    /// Files in the description of a marker.
    pub fn files_of(&self, mark: usize) -> Vec<String> {
        self.marks[mark].text.match_indices("[[").filter_map(|(i, _)| self.marks[mark].text[i + 2..].split(['|', ']']).next()).filter(|t| is_file(t)).map(file_key).collect()
    }
}

fn is_file(t: &str) -> bool {
    let t = t.trim();
    ["file:", "image:"].iter().any(|p| t.get(..p.len()).is_some_and(|s| s.eq_ignore_ascii_case(p)))
}

/// Description of a marker as a document. Only what markers use is known here:
/// line breaks, lists, bold and italic text, links and pictures.
pub fn describe(text: &str, files: &HashMap<String, Option<ImgRef>>, pic_w: Option<f32>) -> Doc {
    let mut t = text.replace("\r\n", "\n");
    for br in ["<br/>", "<br />", "<br>", "</br>"] {
        t = t.replace(br, "\n");
    }
    let mut blocks = vec![];
    for line in t.lines() {
        let depth = line.chars().take_while(|c| matches!(c, '*' | '#' | ':')).count();
        let mut p = Para { indent: depth.min(4) as u8, bullet: (line.starts_with(['*', '#'])).then(|| "•".to_owned()), ..Default::default() };
        let mut st = Style::default();
        let mut rest = &line[depth..];
        let mut plain = String::new();
        let flush = |plain: &mut String, p: &mut Para, st: Style| {
            if !plain.is_empty() {
                p.spans.push(Span::Text { t: std::mem::take(plain).replace("&nbsp;", " ").replace("&amp;", "&"), s: st, link: None });
            }
        };
        while let Some(c) = rest.chars().next() {
            if let Some(r) = rest.strip_prefix("'''") {
                flush(&mut plain, &mut p, st);
                st.bold = !st.bold;
                rest = r;
            } else if let Some(r) = rest.strip_prefix("''") {
                flush(&mut plain, &mut p, st);
                st.italic = !st.italic;
                rest = r;
            } else if let Some((inner, r)) = rest.strip_prefix("[[").and_then(|r| r.split_once("]]")) {
                flush(&mut plain, &mut p, st);
                rest = r;
                let to = inner.split('|').next().unwrap_or("").trim_start_matches(':');
                if is_file(to) {
                    p.spans.push(match files.get(&file_key(to)) {
                        Some(Some(i)) => {
                            let w = pic_w.unwrap_or(PIC_W.min(i.w));
                            Span::Img { img: ImgRef { url: i.url.clone(), w, h: w * i.h / i.w }, link: None }
                        }
                        Some(None) => Span::Text { t: "Picture not available".into(), s: Style { italic: true, ..st }, link: None },
                        None => Span::Text { t: "Loading picture …".into(), s: Style { italic: true, ..st }, link: None },
                    });
                    continue;
                }
                let label = inner.split_once('|').map_or(to, |x| x.1);
                let page = to.split('#').next().unwrap_or("").replace('_', " ");
                let mut c = page.trim().chars();
                let page = c.next().map_or(String::new(), |f| format!("{}{}", f.to_uppercase(), c.as_str()));
                let link: Option<Arc<str>> = (!page.is_empty()).then(|| format!("wiki:{page}").into());
                p.spans.push(Span::Text { t: label.to_owned(), s: st, link });
            } else if let Some((inner, r)) = rest.strip_prefix('[').filter(|r| r.starts_with("http")).and_then(|r| r.split_once(']')) {
                flush(&mut plain, &mut p, st);
                rest = r;
                let (u, label) = inner.split_once(' ').unwrap_or((inner, inner));
                p.spans.push(Span::Text { t: label.to_owned(), s: st, link: Some(u.into()) });
            } else if let Some((_, r)) = rest.strip_prefix('<').filter(|r| r.starts_with(|c: char| c == '/' || c.is_ascii_alphabetic())).and_then(|r| r.split_once('>')) {
                rest = r;
            } else {
                plain.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
        flush(&mut plain, &mut p, st);
        let empty = p.spans.iter().all(|s| matches!(s, Span::Text { t, .. } if t.trim().is_empty()));
        if !empty {
            blocks.push(Block::Para(p));
        }
    }
    Doc { title: String::new(), blocks }
}
