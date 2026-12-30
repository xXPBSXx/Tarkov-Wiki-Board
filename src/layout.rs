//! Lays out documents in world units, independent of the zoom level.

use crate::model::*;
use egui::{Color32, Pos2, Rect, Vec2};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Regular,
    Bold,
    Italic,
    BoldItalic,
    Head,
}

impl Face {
    pub fn family(self) -> egui::FontFamily {
        egui::FontFamily::Name(
            match self {
                Face::Regular => return egui::FontFamily::Proportional,
                Face::Bold => "bold",
                Face::Italic => "italic",
                Face::BoldItalic => "bolditalic",
                Face::Head => "head",
            }
            .into(),
        )
    }
    pub fn id(self, size: f32) -> egui::FontId {
        egui::FontId::new(size, self.family())
    }
}

pub const BODY: f32 = 13.5;
const LINE: f32 = 1.36;
const REF: f32 = 40.0;
pub const TEXT: Color32 = Color32::from_rgb(186, 189, 190);
pub const TITLE: Color32 = Color32::from_rgb(222, 218, 202);
pub const LINK: Color32 = Color32::from_rgb(203, 178, 118);
pub const DIM: Color32 = Color32::from_rgb(120, 126, 130);
const CELL_LINE: Color32 = Color32::from_rgb(47, 51, 54);
const HEAD_BG: Color32 = Color32::from_rgb(33, 36, 39);

/// Text measuring with a memory; asking the font engine is slow.
#[derive(Default)]
pub struct Measure {
    known: HashMap<Face, HashMap<String, f32>>,
}

impl Measure {
    pub fn width(&mut self, ctx: &egui::Context, face: Face, size: f32, t: &str) -> f32 {
        let m = self.known.entry(face).or_default();
        if let Some(w) = m.get(t) {
            return w * size / REF;
        }
        let w = ctx.fonts_mut(|f| f.layout_no_wrap(t.to_owned(), face.id(REF), Color32::WHITE)).size().x;
        m.insert(t.to_owned(), w);
        w * size / REF
    }
}

#[derive(Clone, Debug)]
pub enum Prim {
    Text { r: Rect, size: f32, face: Face, color: Color32, t: Arc<str>, link: Option<Arc<str>>, strike: bool },
    Img { r: Rect, img: ImgRef },
    Fill { r: Rect, c: Color32 },
    Frame { r: Rect, c: Color32 },
}

impl Prim {
    pub fn rect(&self) -> Rect {
        match self {
            Prim::Text { r, .. } | Prim::Img { r, .. } | Prim::Fill { r, .. } | Prim::Frame { r, .. } => *r,
        }
    }
    fn shift(&mut self, d: Vec2) {
        match self {
            Prim::Text { r, .. } | Prim::Img { r, .. } | Prim::Fill { r, .. } | Prim::Frame { r, .. } => *r = r.translate(d),
        }
    }
}

#[derive(Default, Debug)]
pub struct Laid {
    pub prims: Vec<Prim>,
    pub links: Vec<(Rect, Arc<str>)>,
    pub size: Vec2,
}

pub struct Layouter<'a> {
    pub ctx: &'a egui::Context,
    pub m: &'a mut Measure,
}

struct Tok {
    w: f32,
    h: f32,
    what: What,
}
enum What {
    Word { t: String, face: Face, size: f32, color: Color32, link: Option<Arc<str>>, strike: bool, space: f32 },
    Img { img: ImgRef, link: Option<Arc<str>> },
    Br,
}

fn face_of(s: &Style) -> Face {
    match (s.bold, s.italic) {
        (true, true) => Face::BoldItalic,
        (true, false) => Face::Bold,
        (false, true) => Face::Italic,
        _ => Face::Regular,
    }
}

fn indent_of(p: &Para) -> f32 {
    p.indent as f32 * 15.0 + if p.quote { 12.0 } else { 0.0 }
}

const PAD: f32 = 6.0;

impl Layouter<'_> {
    fn tokens(&mut self, p: &Para) -> Vec<Tok> {
        let mut out: Vec<Tok> = vec![];
        let mut gap = false;
        for s in &p.spans {
            match s {
                Span::Br => {
                    out.push(Tok { w: 0.0, h: BODY * LINE, what: What::Br });
                    gap = false;
                }
                Span::Img { img, link } => {
                    out.push(Tok { w: img.w, h: img.h, what: What::Img { img: img.clone(), link: link.clone() } });
                    gap = false;
                }
                Span::Text { t, s, link } => {
                    let size = match p.head {
                        0 => BODY * if s.small { 0.82 } else { 1.0 },
                        1..=3 => 15.0,
                        _ => 14.0,
                    };
                    let mut face = face_of(s);
                    if p.head > 0 {
                        face = Face::Head;
                    }
                    if p.quote && !s.bold {
                        face = Face::Italic;
                    }
                    let base = if p.head > 0 {
                        TITLE
                    } else if p.quote {
                        DIM
                    } else {
                        TEXT
                    };
                    let color = match (&s.color, link) {
                        (Some(c), _) => Color32::from_rgb(c[0], c[1], c[2]),
                        (None, Some(_)) => LINK,
                        _ => base,
                    };
                    let space = self.m.width(self.ctx, face, size, "n n") - 2.0 * self.m.width(self.ctx, face, size, "n");
                    if t.starts_with(char::is_whitespace) {
                        gap = true;
                    }
                    let n = t.split_whitespace().count();
                    for (i, w) in t.split_whitespace().enumerate() {
                        let width = self.m.width(self.ctx, face, size, w);
                        let glue = if gap && !out.is_empty() && !matches!(out.last().map(|t| &t.what), Some(What::Br)) { space } else { 0.0 };
                        out.push(Tok { w: width, h: size * LINE, what: What::Word { t: w.to_owned(), face, size, color, link: link.clone(), strike: s.strike, space: glue } });
                        gap = i + 1 < n || t.ends_with(char::is_whitespace);
                    }
                }
            }
        }
        out
    }

    /// Smallest and natural width of a list of blocks.
    fn widths(&mut self, blocks: &[Block]) -> (f32, f32) {
        let (mut lo, mut hi) = (0.0f32, 0.0f32);
        for b in blocks {
            match b {
                Block::Para(p) => {
                    let ind = indent_of(p);
                    let mut line = 0.0f32;
                    for t in self.tokens(p) {
                        match &t.what {
                            What::Br => line = 0.0,
                            What::Word { space, t: w, .. } => {
                                line += space + t.w;
                                // Very long words may be broken.
                                let min = if w.chars().count() > 22 { t.w * 22.0 / w.chars().count() as f32 } else { t.w };
                                lo = lo.max(ind + min);
                            }
                            What::Img { .. } => {
                                line += 2.0 + t.w;
                                lo = lo.max(ind + t.w.min(160.0));
                            }
                        }
                        hi = hi.max(ind + line);
                    }
                }
                Block::Table { rows, plain } => {
                    let (l, h) = self.columns(rows, *plain);
                    lo = lo.max(l.iter().sum());
                    hi = hi.max(h.iter().sum());
                }
            }
        }
        (lo, hi.max(lo))
    }

    fn columns(&mut self, rows: &[Vec<Cell>], plain: bool) -> (Vec<f32>, Vec<f32>) {
        let (grid, cols) = place_cells(rows);
        let mut lo = vec![0.0f32; cols];
        let mut hi = vec![0.0f32; cols];
        let pad = if plain { PAD } else { PAD * 2.0 };
        let mut wide = vec![];
        for (r, c, col) in grid {
            let cell = &rows[r][c];
            let (l, h) = self.widths(&cell.blocks);
            let (l, h) = (l + pad, h + pad);
            let span = (cell.cs as usize).min(cols - col);
            if span == 1 {
                lo[col] = lo[col].max(l);
                hi[col] = hi[col].max(h);
            } else {
                wide.push((col, span, l, h));
            }
        }
        for (col, span, l, h) in wide {
            for (v, need) in [(&mut lo, l), (&mut hi, h)] {
                let have: f32 = v[col..col + span].iter().sum();
                if need > have {
                    let add = (need - have) / span as f32;
                    v[col..col + span].iter_mut().for_each(|x| *x += add);
                }
            }
        }
        for i in 0..cols {
            hi[i] = hi[i].max(lo[i]);
        }
        (lo, hi)
    }

    pub fn doc(&mut self, d: &Doc, width: f32) -> Laid {
        let mut l = Laid::default();
        let h = self.blocks(&d.blocks, 0.0, 0.0, width, false, &mut l);
        l.links = l
            .prims
            .iter()
            .filter_map(|p| match p {
                Prim::Text { r, link: Some(u), .. } => Some((*r, u.clone())),
                _ => None,
            })
            .chain(std::mem::take(&mut l.links))
            .collect();
        l.size.y = h;
        l.size.x = l.size.x.max(width);
        l
    }

    fn blocks(&mut self, blocks: &[Block], x: f32, y0: f32, width: f32, center: bool, out: &mut Laid) -> f32 {
        let mut y = y0;
        for (i, b) in blocks.iter().enumerate() {
            match b {
                Block::Para(p) => {
                    if i > 0 {
                        y += if p.head > 0 {
                            9.0
                        } else if p.bullet.is_some() || p.indent > 0 {
                            2.0
                        } else {
                            6.0
                        };
                    }
                    y = self.para(p, x, y, width, center, out);
                    if p.head > 0 {
                        y += 1.0;
                    }
                }
                Block::Table { rows, plain } => {
                    if i > 0 {
                        y += 5.0;
                    }
                    y = self.table(rows, *plain, x, y, width, out);
                }
            }
        }
        y
    }

    fn para(&mut self, p: &Para, x: f32, y0: f32, width: f32, center: bool, out: &mut Laid) -> f32 {
        let ind = indent_of(p);
        let avail = (width - ind).max(20.0);
        let x = x + ind;
        let mut y = y0;
        let mut lines: Vec<Vec<Tok>> = vec![vec![]];
        let mut used = 0.0f32;
        for mut t in self.tokens(p) {
            if let What::Br = t.what {
                if let Some(l) = lines.last_mut() {
                    l.push(t);
                }
                lines.push(vec![]);
                used = 0.0;
                continue;
            }
            // Pictures never exceed the available width.
            if let What::Img { .. } = t.what {
                if t.w > avail {
                    t.h *= avail / t.w;
                    t.w = avail;
                }
            }
            let gap = match &t.what {
                What::Word { space, .. } => *space,
                What::Img { .. } if used > 0.0 => 2.0,
                _ => 0.0,
            };
            let first = lines.last().is_none_or(|l| l.is_empty());
            // Without a space in between, a word sticks to its predecessor ("(" + link).
            let may_break = gap > 0.0 || matches!(t.what, What::Img { .. });
            if !first && may_break && used + gap + t.w > avail + 0.5 {
                lines.push(vec![]);
                used = 0.0;
            } else if !first {
                used += gap;
            }
            if t.w > avail + 0.5 {
                if let What::Word { t: w, face, size, color, link, strike, .. } = &t.what {
                    let mut part = String::new();
                    for ch in w.chars() {
                        part.push(ch);
                        if self.m.width(self.ctx, *face, *size, &part) > avail && part.chars().count() > 1 {
                            part.pop();
                            let pw = self.m.width(self.ctx, *face, *size, &part);
                            let tok = Tok { w: pw, h: t.h, what: What::Word { t: std::mem::take(&mut part), face: *face, size: *size, color: *color, link: link.clone(), strike: *strike, space: 0.0 } };
                            if let Some(l) = lines.last_mut() {
                                l.push(tok);
                            }
                            lines.push(vec![]);
                            part.push(ch);
                        }
                    }
                    let pw = self.m.width(self.ctx, *face, *size, &part);
                    used = pw;
                    if let Some(l) = lines.last_mut() {
                        l.push(Tok { w: pw, h: t.h, what: What::Word { t: part, face: *face, size: *size, color: *color, link: link.clone(), strike: *strike, space: 0.0 } });
                    }
                    continue;
                }
            }
            used += t.w;
            if let Some(l) = lines.last_mut() {
                l.push(t);
            }
        }
        if lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        let top = y;
        for (li, line) in lines.into_iter().enumerate() {
            let h = line.iter().map(|t| t.h).fold(BODY * LINE * 0.6, f32::max);
            let total: f32 = line
                .iter()
                .enumerate()
                .map(|(i, t)| {
                    t.w + match &t.what {
                        What::Word { space, .. } if i > 0 => *space,
                        What::Img { .. } if i > 0 => 2.0,
                        _ => 0.0,
                    }
                })
                .sum();
            let mut cx = x + if center { ((avail - total) * 0.5).max(0.0) } else { 0.0 };
            if li == 0 {
                if let Some(b) = &p.bullet {
                    let w = self.m.width(self.ctx, Face::Regular, BODY, b);
                    let r = Rect::from_min_size(Pos2::new(cx - w - 5.0, y + (h - BODY * LINE) * 0.5), Vec2::new(w, BODY * LINE));
                    out.prims.push(Prim::Text { r, size: BODY, face: Face::Regular, color: DIM, t: b.as_str().into(), link: None, strike: false });
                }
            }
            // Neighbouring words of the same style are drawn as one run.
            let mut run: Option<(Rect, String, Face, f32, Color32, Option<Arc<str>>, bool)> = None;
            let finish = |run: &mut Option<(Rect, String, Face, f32, Color32, Option<Arc<str>>, bool)>, out: &mut Laid| {
                if let Some((r, t, face, size, color, link, strike)) = run.take() {
                    out.prims.push(Prim::Text { r, size, face, color, t: t.into(), link, strike });
                }
            };
            for (i, t) in line.into_iter().enumerate() {
                match t.what {
                    What::Br => {}
                    What::Img { img, link } => {
                        finish(&mut run, out);
                        if i > 0 {
                            cx += 2.0;
                        }
                        let r = Rect::from_min_size(Pos2::new(cx, y + (h - t.h) * 0.5), Vec2::new(t.w, t.h));
                        if let Some(l) = link {
                            out.links.push((r, l));
                        }
                        out.prims.push(Prim::Img { r, img });
                        cx += t.w;
                    }
                    What::Word { t: w, face, size, color, link, strike, space } => {
                        let gap = if i > 0 { space } else { 0.0 };
                        let same = run.as_ref().is_some_and(|r| r.2 == face && r.3 == size && r.4 == color && r.5 == link && r.6 == strike);
                        if same {
                            if let Some(r) = &mut run {
                                if gap > 0.0 {
                                    r.1.push(' ');
                                }
                                r.1.push_str(&w);
                                r.0.max.x = cx + gap + t.w;
                            }
                        } else {
                            finish(&mut run, out);
                            let r = Rect::from_min_size(Pos2::new(cx + gap, y + (h - t.h) * 0.5), Vec2::new(t.w, t.h));
                            run = Some((r, w, face, size, color, link, strike));
                        }
                        cx += gap + t.w;
                    }
                }
            }
            finish(&mut run, out);
            out.size.x = out.size.x.max(cx);
            y += h;
        }
        if p.quote {
            out.prims.push(Prim::Fill { r: Rect::from_min_max(Pos2::new(x - 11.0, top), Pos2::new(x - 9.0, y)), c: Color32::from_rgb(70, 74, 77) });
        }
        y
    }

    fn table(&mut self, rows: &[Vec<Cell>], plain: bool, x: f32, y0: f32, width: f32, out: &mut Laid) -> f32 {
        let (lo, hi) = self.columns(rows, plain);
        let (slo, shi): (f32, f32) = (lo.iter().sum(), hi.iter().sum());
        let mut w: Vec<f32> = if shi <= width {
            // Spare room goes to the columns in proportion to their content.
            let k = if shi > 0.0 { width / shi } else { 1.0 };
            if plain {
                let mut v = hi.clone();
                if let Some(l) = v.last_mut() {
                    *l += width - shi;
                }
                v
            } else {
                hi.iter().map(|h| h * k).collect()
            }
        } else if slo < width {
            let k = (width - slo) / (shi - slo);
            lo.iter().zip(&hi).map(|(l, h)| l + (h - l) * k).collect()
        } else {
            lo.clone()
        };
        for v in &mut w {
            *v = v.max(4.0);
        }
        let mut xs = vec![x];
        for v in &w {
            xs.push(xs.last().copied().unwrap_or(x) + v);
        }
        out.size.x = out.size.x.max(xs.last().copied().unwrap_or(x));
        let (grid, cols) = place_cells(rows);
        let (px, py) = if plain { (PAD * 0.5, 1.5) } else { (PAD, 4.0) };
        // First pass: heights.
        let nrows = rows.len();
        let mut rh = vec![if plain { 0.0 } else { BODY * LINE + py * 2.0 }; nrows];
        let mut parts = vec![];
        for (r, c, col) in grid {
            let cell = &rows[r][c];
            let end = (col + cell.cs as usize).min(cols);
            let mut l = Laid::default();
            let cw = xs[end] - xs[col] - px * 2.0;
            let h = self.blocks(&cell.blocks, 0.0, 0.0, cw, cell.center, &mut l) + py * 2.0;
            if cell.rs == 1 {
                rh[r] = rh[r].max(h);
            }
            parts.push((r, c, col, end, l, h));
        }
        for (r, c, _, _, _, h) in &parts {
            let rs = (rows[*r][*c].rs as usize).min(nrows - r);
            if rs > 1 {
                let have: f32 = rh[*r..r + rs].iter().sum();
                if *h > have {
                    let add = (h - have) / rs as f32;
                    rh[*r..r + rs].iter_mut().for_each(|v| *v += add);
                }
            }
        }
        let mut ys = vec![y0];
        for h in &rh {
            ys.push(ys.last().copied().unwrap_or(y0) + h);
        }
        for (r, c, col, end, l, h) in parts {
            let cell = &rows[r][c];
            let rs = (cell.rs as usize).min(nrows - r);
            let rect = Rect::from_min_max(Pos2::new(xs[col], ys[r]), Pos2::new(xs[end], ys[r + rs]));
            if let Some(bg) = cell.bg {
                out.prims.push(Prim::Fill { r: rect, c: Color32::from_rgb(bg[0], bg[1], bg[2]) });
            } else if cell.head && !plain {
                out.prims.push(Prim::Fill { r: rect, c: HEAD_BG });
            }
            if !plain {
                out.prims.push(Prim::Frame { r: rect, c: CELL_LINE });
            }
            let dy = if plain { 0.0 } else { (rect.height() - h) * 0.5 };
            let d = Vec2::new(rect.min.x + px, rect.min.y + py + dy);
            out.prims.extend(l.prims.into_iter().map(|mut p| {
                p.shift(d);
                p
            }));
            out.links.extend(l.links.into_iter().map(|(r, u)| (r.translate(d), u)));
        }
        ys.last().copied().unwrap_or(y0)
    }
}

/// Column of every cell, taking column and row spans into account.
fn place_cells(rows: &[Vec<Cell>]) -> (Vec<(usize, usize, usize)>, usize) {
    let mut busy: Vec<usize> = vec![];
    let mut out = vec![];
    let mut cols = 1;
    for (r, row) in rows.iter().enumerate() {
        let mut col = 0;
        for (c, cell) in row.iter().enumerate() {
            while busy.get(col).is_some_and(|b| *b > r) {
                col += 1;
            }
            let end = col + cell.cs.max(1) as usize;
            if busy.len() < end {
                busy.resize(end, 0);
            }
            busy[col..end].iter_mut().for_each(|b| *b = (*b).max(r + cell.rs.max(1) as usize));
            out.push((r, c, col));
            cols = cols.max(end);
            col = end;
        }
    }
    (out, cols)
}
