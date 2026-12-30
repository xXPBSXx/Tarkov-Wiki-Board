//! The interactive map on screen: list of categories, markers and the card of
//! a marker. An element on the grid and a separate window share all of it.

use crate::app::*;
use crate::draw::draw_text;
use crate::imap::*;
use crate::layout::*;
use crate::look::*;
use crate::model::*;
use egui::{pos2, vec2, Color32, Key, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};
use std::sync::Arc;

pub const PANEL_W: f32 = 236.0;
const ROW: f32 = 21.0;
const HEAD_H: f32 = 60.0;
const FOOT_H: f32 = 32.0;
const CARD_HEAD: f32 = 26.0;
const PANEL: Color32 = Color32::from_rgb(24, 26, 28);

/// What of an interactive map is under the pointer.
#[derive(Clone, PartialEq, Debug)]
pub enum Part {
    Map,
    Mark(usize),
    Panel,
    Knob,
    Find,
    Clear,
    All,
    Nothing,
    Reset,
    Bar,
    Group(usize),
    GroupEye(usize),
    Cat(usize),
    Fold(usize),
    Entry(usize),
    Card,
    CardClose,
    CardPic,
    CardLink(Arc<str>),
}

impl Part {
    /// Belongs to the list at the left, where the wheel scrolls.
    pub fn in_panel(&self) -> bool {
        use Part::*;
        matches!(self, Panel | Find | Clear | All | Nothing | Reset | Bar | Group(_) | GroupEye(_) | Cat(_) | Fold(_) | Entry(_))
    }
}

/// What a click leads to outside of the map itself.
pub enum Then {
    Follow(Arc<str>),
    /// Show this marker.
    Go(usize),
    Home,
    Type,
}

enum Row {
    Group(usize),
    Cat(usize),
    Mark(usize),
    Info(String),
}

/// Places of the parts. `z` is the size of one unit.
pub struct Geo {
    pub z: f32,
    pub body: Rect,
    pub panel: Rect,
    /// Area of the map, and where its picture lies.
    pub map: Rect,
    pub pic: Rect,
    /// Visible part of the window; cards stay inside.
    pub seen: Rect,
    /// Size of a marker on screen.
    pub mark: f32,
    knob: Rect,
    find: Rect,
    all: Rect,
    none: Rect,
    list: Rect,
    reset: Rect,
}

impl Geo {
    pub fn new(body: Rect, z: f32, live: &Live, seen: Rect) -> Self {
        let w = if live.panel { (PANEL_W * z).min(body.width() * 0.7) } else { 0.0 };
        let panel = Rect::from_min_size(body.min, vec2(w, body.height()));
        let map = Rect::from_min_max(pos2(panel.max.x, body.min.y), body.max);
        let q = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(panel.min + vec2(x0, y0) * z, panel.min + vec2(x1, y1) * z);
        let (pw, ph) = (w / z, body.height() / z);
        Self {
            z,
            body,
            panel,
            map,
            pic: map,
            seen: seen.intersect(map),
            mark: (22.0 * z).clamp(8.0, 28.0),
            knob: Rect::from_min_size(pos2(map.min.x, map.min.y + 8.0 * z), vec2(18.0, 26.0) * z),
            find: q(8.0, 7.0, pw - 8.0, 32.0),
            all: q(pw - 122.0, 36.0, pw - 66.0, 56.0),
            none: q(pw - 64.0, 36.0, pw - 8.0, 56.0),
            list: q(0.0, HEAD_H, pw, (ph - FOOT_H).max(HEAD_H)),
            reset: q(8.0, ph - FOOT_H + 4.0, pw - 8.0, ph - 5.0),
        }
    }

    /// Fits the whole picture into the area of the map.
    pub fn fit(mut self, aspect: f32) -> Self {
        let w = self.map.width().min(self.map.height() * aspect);
        self.pic = Rect::from_center_size(self.map.center(), vec2(w, w / aspect.max(0.01)));
        self
    }

    pub fn find_field(&self) -> Rect {
        self.find
    }
    pub fn pos(&self, m: &Mark) -> Pos2 {
        self.pic.min + m.at.to_vec2() * self.pic.size()
    }
    /// How far the list can be scrolled, in units.
    fn reach(&self, rows: usize) -> f32 {
        (rows as f32 * ROW + 4.0 - self.list.height() / self.z).max(0.0)
    }
}

/// Card of the chosen marker.
struct Card {
    mark: usize,
    r: Rect,
    k: f32,
    laid: Arc<Laid>,
}

impl Card {
    fn close(&self) -> Rect {
        let s = CARD_HEAD * self.k;
        Rect::from_min_size(pos2(self.r.max.x - s, self.r.min.y), Vec2::splat(s))
    }
    fn text(&self) -> Pos2 {
        self.r.min + vec2(10.0, CARD_HEAD + 7.0) * self.k
    }
}

fn rows(im: &IMap, l: &Live) -> Vec<Row> {
    let find = l.find.trim().to_lowercase();
    let mut out = vec![];
    if !find.is_empty() {
        let words: Vec<&str> = find.split_whitespace().collect();
        let hits: Vec<usize> = (0..im.marks.len()).filter(|&m| words.iter().all(|w| im.marks[m].hay.contains(w))).collect();
        out.push(Row::Info(match hits.len() {
            0 => "Nothing found".into(),
            1 => "1 marker".into(),
            n => format!("{n} markers"),
        }));
        out.extend(hits.into_iter().map(Row::Mark));
        return out;
    }
    for (g, group) in im.groups.iter().enumerate() {
        out.push(Row::Group(g));
        if l.folded.contains(&group.name) {
            continue;
        }
        for &c in &group.cats {
            out.push(Row::Cat(c));
            if l.open.contains(&im.cats[c].id) {
                out.extend(im.cats[c].marks.iter().copied().map(Row::Mark));
            }
        }
    }
    out
}

impl App {
    /// The interactive map of `sel`, if it is chosen and loaded.
    pub fn live_map(&self, sel: &MapSel) -> Option<Arc<IMap>> {
        sel.live.as_ref()?;
        match self.lives.get(&sel.map) {
            Some(LiveState::Ready(m)) => Some(m.clone()),
            _ => None,
        }
    }

    fn card(&mut self, sel: &MapSel, im: &IMap, g: &Geo) -> Option<Card> {
        let l = sel.live.as_ref()?;
        let id = l.mark.as_ref()?;
        let mark = im.marks.iter().position(|m| m.id == *id)?;
        self.need_files(&sel.map, im, mark);
        let k = g.z.min(1.15);
        // A large picture uses what room there is.
        let width = if l.big { ((g.seen.width() * 0.8 / k) - 20.0).clamp(265.0, 900.0) } else { 265.0 };
        let known = self.files.values().filter(|f| f.is_some()).count();
        let key = (sel.map.clone(), id.clone());
        let laid = match self.cards.get(&key) {
            Some((n, w, d)) if *n == known && *w == width => d.clone(),
            _ => {
                let d = describe(&im.marks[mark].text, &self.files, l.big.then_some(width));
                let ctx = self.ctx.clone();
                let d = Arc::new(Layouter { ctx: &ctx, m: &mut self.measure }.doc(&d, width));
                self.cards.retain(|_, c| c.0 == known);
                self.cards.insert(key, (known, width, d.clone()));
                d
            }
        };
        let body = if laid.prims.is_empty() { 0.0 } else { laid.size.y + 15.0 };
        let size = vec2(width + 20.0, CARD_HEAD + body) * k;
        let p = g.pos(&im.marks[mark]);
        if !g.seen.expand(g.mark).contains(p) {
            return None;
        }
        // Beside the marker, where there is room.
        let gap = g.mark * 0.5 + 6.0;
        let right = p.x + gap + size.x <= g.seen.max.x || p.x - g.seen.min.x < g.seen.max.x - p.x;
        let x = if right { p.x + gap } else { p.x - gap - size.x };
        let x = x.min(g.seen.max.x - size.x - 3.0).max(g.seen.min.x + 3.0);
        let y = (p.y - 20.0 * k).min(g.seen.max.y - size.y - 3.0).max(g.seen.min.y + 3.0);
        Some(Card { mark, r: Rect::from_min_size(pos2(x, y), size), k, laid })
    }

    /// Part of the map at `p`.
    pub fn live_part(&mut self, sel: &MapSel, im: &IMap, g: &Geo, p: Pos2) -> Part {
        let Some(l) = &sel.live else { return Part::Map };
        if let Some(c) = self.card(sel, im, g).filter(|c| c.r.contains(p)) {
            if c.close().contains(p) {
                return Part::CardClose;
            }
            let q = ((p - c.text()) / c.k).to_pos2();
            if let Some((_, u)) = c.laid.links.iter().find(|(r, _)| r.contains(q)) {
                return Part::CardLink(u.clone());
            }
            let pic = c.laid.prims.iter().any(|i| matches!(i, Prim::Img { r, .. } if r.contains(q)));
            return if pic { Part::CardPic } else { Part::Card };
        }
        if g.knob.contains(p) {
            return Part::Knob;
        }
        if l.panel && g.panel.contains(p) {
            if g.find.contains(p) {
                let clear = !l.find.is_empty() && p.x > g.find.max.x - g.find.height();
                return if clear { Part::Clear } else { Part::Find };
            }
            if g.all.contains(p) {
                return Part::All;
            }
            if g.none.contains(p) {
                return Part::Nothing;
            }
            if g.reset.contains(p) {
                return Part::Reset;
            }
            if !g.list.contains(p) {
                return Part::Panel;
            }
            let rows = rows(im, l);
            let reach = g.reach(rows.len());
            if reach > 0.0 && p.x > g.list.max.x - 9.0 * g.z {
                return Part::Bar;
            }
            let i = ((p.y - g.list.min.y) / g.z + l.scroll.min(reach)) / ROW;
            let x = (p.x - g.list.min.x) / g.z;
            let eye = x > g.list.width() / g.z - 38.0;
            return match rows.get(i as usize) {
                Some(Row::Group(k)) if eye => Part::GroupEye(*k),
                Some(Row::Group(k)) => Part::Group(*k),
                Some(Row::Cat(k)) if x < 30.0 => Part::Fold(*k),
                Some(Row::Cat(k)) => Part::Cat(*k),
                Some(Row::Mark(k)) => Part::Entry(*k),
                _ => Part::Panel,
            };
        }
        let near = |m: &Mark| (g.pos(m) - p).length_sq();
        let reach = (g.mark * 0.55).powi(2);
        let hit = (0..im.marks.len()).filter(|&m| im.shows(l, im.marks[m].cat) && near(&im.marks[m]) <= reach);
        hit.min_by(|a, b| near(&im.marks[*a]).total_cmp(&near(&im.marks[*b]))).map_or(Part::Map, Part::Mark)
    }

    /// Carries out a click on a part of the map.
    pub fn live_click(&mut self, sel: &mut MapSel, im: &IMap, part: &Part) -> Option<Then> {
        let l = sel.live.as_mut()?;
        let eye = |l: &mut Live, c: usize, on: bool| {
            // Only what differs from the wiki's own choice is kept.
            if on != im.cats[c].hidden {
                l.eyes.remove(&im.cats[c].id);
            } else {
                l.eyes.insert(im.cats[c].id.clone(), on);
            }
        };
        match part {
            Part::Map | Part::CardClose => l.mark = None,
            Part::Mark(m) => {
                let id = &im.marks[*m].id;
                l.mark = (l.mark.as_ref() != Some(id)).then(|| id.clone());
                l.big = false;
            }
            Part::Knob => l.panel = !l.panel,
            Part::Find => return Some(Then::Type),
            Part::Clear => {
                l.find.clear();
                l.scroll = 0.0;
            }
            Part::All => (0..im.cats.len()).for_each(|c| eye(l, c, true)),
            Part::Nothing => (0..im.cats.len()).for_each(|c| eye(l, c, false)),
            Part::Reset => {
                **l = Live::default();
                return Some(Then::Home);
            }
            Part::Group(g) => {
                let n = &im.groups[*g].name;
                if !l.folded.remove(n) {
                    l.folded.insert(n.clone());
                }
            }
            Part::GroupEye(g) => {
                let on = !im.groups[*g].cats.iter().all(|&c| im.shows(l, c));
                im.groups[*g].cats.iter().for_each(|&c| eye(l, c, on));
            }
            Part::Cat(c) => {
                let on = !im.shows(l, *c);
                eye(l, *c, on);
            }
            Part::Fold(c) => {
                let id = &im.cats[*c].id;
                if !l.open.remove(id) {
                    l.open.insert(id.clone());
                }
            }
            Part::Entry(m) => {
                eye(l, im.marks[*m].cat, true);
                l.mark = Some(im.marks[*m].id.clone());
                l.big = false;
                return Some(Then::Go(*m));
            }
            Part::CardPic => l.big = !l.big,
            Part::CardLink(u) => return Some(Then::Follow(u.clone())),
            Part::Panel | Part::Bar | Part::Card => {}
        }
        None
    }

    /// Scrolls the list by `by` units. Returns whether there is anything to scroll.
    pub fn live_scroll(&self, live: &mut Live, im: &IMap, g: &Geo, by: f32) -> bool {
        let reach = g.reach(rows(im, live).len());
        live.scroll = (live.scroll.min(reach) + by).clamp(0.0, reach);
        reach > 0.0
    }
    /// Units of the list that one point of its scroll bar stands for.
    pub fn live_bar(&self, live: &Live, im: &IMap, g: &Geo) -> f32 {
        (rows(im, live).len() as f32 * ROW + 4.0) / g.list.height().max(1.0)
    }

    pub fn draw_live(&mut self, p: &Painter, sel: &MapSel, im: &IMap, g: &Geo, hot: Option<&Part>) {
        let Some(l) = &sel.live else { return };
        p.rect_filled(g.map, 0.0, Color32::from_rgb(9, 10, 11));
        let q = p.with_clip_rect(g.map.intersect(p.clip_rect()));
        self.picture_at(&q, g.pic, g.map.center(), &im.base, 13.0 * g.z);
        let chosen = l.mark.as_ref().and_then(|id| im.marks.iter().position(|m| m.id == *id));
        let over = match hot {
            Some(Part::Mark(m) | Part::Entry(m)) => Some(*m),
            _ => None,
        };
        for (i, m) in im.marks.iter().enumerate() {
            if im.shows(l, m.cat) && Some(i) != chosen && Some(i) != over {
                self.draw_mark(&q, im, g, i, 1.0);
            }
        }
        for i in [chosen, over.filter(|o| Some(*o) != chosen)].into_iter().flatten() {
            q.circle(g.pos(&im.marks[i]), g.mark * 0.72, Color32::from_black_alpha(120), Stroke::new(1.5, ACCENT));
            self.draw_mark(&q, im, g, i, 1.12);
        }
        if l.panel {
            self.draw_panel(p, l, im, g, hot);
        }
        let on = hot == Some(&Part::Knob);
        q.rect(g.knob, 0.0, if on { Color32::from_rgb(48, 52, 56) } else { PANEL }, Stroke::new(1.0, EDGE), StrokeKind::Inside);
        icon(&q, Rect::from_center_size(g.knob.center(), Vec2::splat(13.0 * g.z)), if l.panel { Icon::Left } else { Icon::Right }, if on { TITLE } else { TEXT });
        if let Some(c) = self.card(sel, im, g) {
            self.draw_card(&q, im, &c, hot);
        }
    }

    fn draw_mark(&mut self, p: &Painter, im: &IMap, g: &Geo, i: usize, k: f32) {
        let m = &im.marks[i];
        let at = g.pos(m);
        if !p.clip_rect().expand(g.mark).contains(at) {
            return;
        }
        self.draw_icon(p, im.cats[m.cat].icon.as_ref(), at, g.mark * k);
    }

    fn draw_icon(&mut self, p: &Painter, img: Option<&ImgRef>, at: Pos2, side: f32) {
        let shown = img.is_some_and(|i| {
            let r = Rect::from_center_size(at, vec2(i.w, i.h) * side / i.w.max(i.h));
            matches!(self.images.draw(p, r, &i.url), crate::images::Shown::Yes)
        });
        if !shown {
            p.circle(at, side * 0.28, ACCENT, Stroke::new(1.0, BG));
        }
    }

    fn draw_panel(&mut self, p: &Painter, l: &Live, im: &IMap, g: &Geo, hot: Option<&Part>) {
        let z = g.z;
        p.rect_filled(g.panel, 0.0, PANEL);
        p.vline(g.panel.max.x - 0.5, g.panel.y_range(), Stroke::new(1.0, EDGE));
        let is = |x: Part| hot == Some(&x);
        // Search.
        p.rect(g.find, 0.0, Color32::from_rgb(12, 13, 14), Stroke::new(1.0, if is(Part::Find) { EDGE_HOT } else { EDGE }), StrokeKind::Inside);
        let h = g.find.height();
        icon(p, Rect::from_center_size(pos2(g.find.min.x + h * 0.5, g.find.center().y), Vec2::splat(13.0 * z)), Icon::Search, DIM);
        let (t, c) = if l.find.is_empty() { ("Search markers", DIM) } else { (l.find.as_str(), TITLE) };
        let room = Rect::from_min_max(g.find.min, pos2(g.find.max.x - h, g.find.max.y));
        draw_text(&p.with_clip_rect(room.intersect(p.clip_rect())), pos2(g.find.min.x + h, g.find.center().y), z, 12.5, Face::Regular, c, t);
        if !l.find.is_empty() {
            icon(p, Rect::from_center_size(pos2(g.find.max.x - h * 0.5, g.find.center().y), Vec2::splat(12.0 * z)), Icon::Close, if is(Part::Clear) { TITLE } else { DIM });
        }
        let y = g.all.center().y;
        draw_text(p, pos2(g.panel.min.x + 10.0 * z, y), z, 11.0, Face::Head, DIM, "CATEGORIES");
        for (r, t, on) in [(g.all, "Show all", is(Part::All)), (g.none, "Hide all", is(Part::Nothing))] {
            let ctx = self.ctx.clone();
            let w = self.measure.width(&ctx, Face::Head, 11.5, t) * z;
            draw_text(p, pos2(r.max.x - w - 2.0 * z, y), z, 11.5, Face::Head, if on { TITLE } else { ACCENT }, t);
        }

        let list = p.with_clip_rect(g.list.intersect(p.clip_rect()));
        let rows = rows(im, l);
        let reach = g.reach(rows.len());
        let scroll = l.scroll.min(reach);
        let right = g.list.max.x - 12.0 * z;
        for (i, row) in rows.iter().enumerate() {
            let r = Rect::from_min_size(pos2(g.list.min.x, g.list.min.y + (i as f32 * ROW - scroll) * z), vec2(g.list.width(), ROW * z));
            if !r.intersects(list.clip_rect()) {
                continue;
            }
            let y = r.center().y;
            let hover = |on: bool| {
                if on {
                    list.rect_filled(r, 0.0, Color32::from_rgb(40, 44, 47));
                }
            };
            let eye = |on: bool, part: bool, hot: bool| {
                let c = match (hot, on) {
                    (true, _) => TITLE,
                    (_, true) if part => DIM,
                    (_, true) => TEXT,
                    _ => Color32::from_rgb(84, 88, 92),
                };
                icon(&list, Rect::from_center_size(pos2(right - 8.0 * z, y), Vec2::splat(14.0 * z)), if on { Icon::Eye } else { Icon::NoEye }, c);
            };
            let mark = |x: f32, open: bool, on: bool| {
                icon(&list, Rect::from_center_size(pos2(r.min.x + x * z, y), Vec2::splat(11.0 * z)), if open { Icon::Down } else { Icon::Right }, if on { TITLE } else { DIM });
            };
            match row {
                Row::Info(t) => draw_text(&list, pos2(r.min.x + 10.0 * z, y), z, 11.5, Face::Regular, DIM, t),
                Row::Group(k) => {
                    let gr = &im.groups[*k];
                    let on = is(Part::Group(*k));
                    hover(on || is(Part::GroupEye(*k)));
                    mark(12.0, !l.folded.contains(&gr.name), on);
                    draw_text(&list, pos2(r.min.x + 22.0 * z, y), z, 12.5, Face::Head, TITLE, &gr.name);
                    let n = gr.cats.iter().filter(|&&c| im.shows(l, c)).count();
                    eye(n > 0, n < gr.cats.len(), is(Part::GroupEye(*k)));
                }
                Row::Cat(k) => {
                    let c = &im.cats[*k];
                    let shown = im.shows(l, *k);
                    let on = is(Part::Cat(*k));
                    hover(on || is(Part::Fold(*k)));
                    mark(20.0, l.open.contains(&c.id), is(Part::Fold(*k)));
                    self.draw_icon(&list, c.icon.as_ref(), pos2(r.min.x + 40.0 * z, y), 17.0 * z);
                    let ink = if on || shown { TITLE } else { TEXT.gamma_multiply(0.75) };
                    draw_text(&list, pos2(r.min.x + 54.0 * z, y), z, 12.5, Face::Regular, ink, &c.name);
                    let n = c.marks.len().to_string();
                    let ctx = self.ctx.clone();
                    let w = self.measure.width(&ctx, Face::Regular, 11.5, &n) * z;
                    draw_text(&list, pos2(right - 22.0 * z - w, y), z, 11.5, Face::Regular, DIM, &n);
                    eye(shown, false, on);
                }
                Row::Mark(k) => {
                    let m = &im.marks[*k];
                    let on = is(Part::Entry(*k));
                    let here = l.mark.as_ref() == Some(&m.id);
                    hover(on || here);
                    let x = if l.find.trim().is_empty() { 46.0 } else { 18.0 };
                    self.draw_icon(&list, im.cats[m.cat].icon.as_ref(), pos2(r.min.x + x * z, y), 13.0 * z);
                    let room = Rect::from_min_max(r.min, pos2(right, r.max.y));
                    draw_text(&list.with_clip_rect(room.intersect(list.clip_rect())), pos2(r.min.x + (x + 11.0) * z, y), z, 11.5, Face::Regular, if on || here { TITLE } else { TEXT }, &m.title);
                }
            }
        }
        if reach > 0.0 {
            let h = g.list.height();
            let len = (h * h / z / (h / z + reach)).max(14.0 * z);
            let y = g.list.min.y + (h - len) * scroll / reach;
            let r = Rect::from_min_size(pos2(g.list.max.x - 7.0 * z, y), vec2(4.0 * z, len));
            p.rect_filled(r, 0.0, if is(Part::Bar) { ACCENT } else { EDGE_HOT });
        }
        let foot = Rect::from_min_max(pos2(g.panel.min.x, g.list.max.y), pos2(g.panel.max.x - 1.0, g.panel.max.y));
        p.rect_filled(foot, 0.0, PANEL);
        p.hline(foot.x_range(), foot.min.y, Stroke::new(1.0, EDGE));
        let on = is(Part::Reset);
        p.rect_stroke(g.reset, 0.0, Stroke::new(1.0, if on { TITLE } else { ACCENT.gamma_multiply(0.8) }), StrokeKind::Inside);
        let ctx = self.ctx.clone();
        let w = self.measure.width(&ctx, Face::Head, 12.0, "Reset view") * z;
        draw_text(p, g.reset.center() - vec2(w * 0.5, 0.0), z, 12.0, Face::Head, if on { TITLE } else { ACCENT }, "Reset view");
    }

    fn draw_card(&mut self, p: &Painter, im: &IMap, c: &Card, hot: Option<&Part>) {
        let m = &im.marks[c.mark];
        p.rect_filled(c.r.translate(vec2(3.0, 4.0)), 0.0, Color32::from_black_alpha(110));
        p.rect(c.r, 0.0, TILE, Stroke::new(1.0, EDGE_HOT), StrokeKind::Inside);
        let head = Rect::from_min_size(c.r.min, vec2(c.r.width(), CARD_HEAD * c.k)).shrink(1.0);
        p.rect_filled(head, 0.0, STRIP);
        self.draw_icon(p, im.cats[m.cat].icon.as_ref(), pos2(head.min.x + 14.0 * c.k, head.center().y), 18.0 * c.k);
        let x = c.close();
        let room = Rect::from_min_max(head.min, pos2(x.min.x, head.max.y));
        draw_text(&p.with_clip_rect(room.intersect(p.clip_rect())), pos2(head.min.x + 28.0 * c.k, head.center().y), c.k, 13.0, Face::Head, TITLE, &m.title);
        let on = hot == Some(&Part::CardClose);
        if on {
            p.rect_filled(x, 0.0, Color32::from_rgb(120, 40, 34));
        }
        icon(p, Rect::from_center_size(x.center(), x.size() * 0.55), Icon::Close, if on { TITLE } else { TEXT });
        let link = match hot {
            Some(Part::CardLink(u)) => Some(u.clone()),
            _ => None,
        };
        let q = p.with_clip_rect(c.r.shrink(1.0).intersect(p.clip_rect()));
        self.draw_prims(&q, &c.laid, c.text(), c.k, link);
    }

    /// Name of the marker under the pointer.
    pub fn live_tip(&self, ui: &egui::Ui, sel: &MapSel, part: &Part) {
        let (Part::Mark(m), Some(im)) = (part, self.live_map(sel)) else { return };
        let Some(m) = im.marks.get(*m).filter(|m| sel.live.as_ref().is_some_and(|l| l.mark.as_ref() != Some(&m.id))) else { return };
        egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), egui::Id::unique("mark"), egui::PopupAnchor::Pointer).gap(14.0).show(|ui| ui.label(&m.title));
    }

    /// Text field over the search of an interactive map. `r` is its place.
    pub fn find_editor(&mut self, ctx: &egui::Context, id: u64, r: Rect, live: &mut Live) {
        let Some(focus) = self.finding.as_mut().filter(|f| f.0 == id).map(|f| std::mem::take(&mut f.1)) else { return };
        let size = (12.5 * r.height() / 25.0).clamp(9.0, 60.0);
        let before = live.find.clone();
        egui::Area::new(egui::Id::unique(("find", id))).order(egui::Order::Middle).fixed_pos(r.min).constrain(false).fade_in(false).show(ctx, |ui| {
            ui.painter().rect(r, 0.0, Color32::from_rgb(12, 13, 14), Stroke::new(1.0, ACCENT), StrokeKind::Inside);
            let edit = egui::TextEdit::singleline(&mut live.find)
                .font(Face::Regular.id(size))
                .hint_text("Search markers")
                .frame(egui::Frame::NONE)
                .margin(egui::Margin::ZERO)
                .align(egui::Align2::LEFT_CENTER)
                .desired_width(r.width() - r.height() * 1.2);
            let resp = ui.put(Rect::from_min_max(pos2(r.min.x + r.height(), r.min.y), pos2(r.max.x - 4.0, r.max.y)), edit);
            if focus {
                resp.request_focus();
            }
        });
        if live.find != before {
            live.scroll = 0.0;
        }
        let gone = ctx.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter) || (!focus && i.pointer.any_pressed() && i.pointer.latest_pos().is_some_and(|p| !r.contains(p))));
        if gone {
            self.finding = None;
            ctx.memory_mut(|m| {
                if let Some(f) = m.focused() {
                    m.surrender_focus(f);
                }
            });
        }
    }
}
